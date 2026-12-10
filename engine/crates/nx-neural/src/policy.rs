//! Per-civilization policy networks trained by REINFORCE-style policy
//! gradient — genuine reinforcement learning on the civilization's own
//! experienced outcomes.
//!
//! Input: 20 normalized macro-state features of the civilization and the
//! world it perceives. Output: softmax over 6 strategic postures. Every
//! `policy period` the sampled posture allocates the civilization's effort,
//! changing the world; the resulting civilization score delta is used as the
//! return signal, z-scored against a running baseline (variance reduction),
//! and the policy is updated with the exact REINFORCE gradient:
//!
//!   ∇ J(θ) = (R - b) · ∇θ log π(strategy | state)
//!
//! which for softmax outputs reduces to
//!   grad_logits = advantage · (onehot(a) − π(a))
//!
//! That vector is fed to the MLP's real backprop. The UI shows the loss,
//! gradient norm and entropy live.

use nx_core::rng::Rng;
use nx_core::RingF32;
use crate::mlp::{Adam, Mlp};

pub const STRATEGY_LABELS: [&str; 6] = [
    "expand",    // 拓殖
    "research",  // 研究
    "military",  // 军事
    "trade",     // 贸易
    "culture",   // 文化
    "welfare",   // 民生
];

/// Number of macro features fed to the policy (documented in docs/ABI.md).
pub const POLICY_INPUT_DIM: usize = 20;

pub struct PolicyNet {
    pub net: Mlp,
    pub opt: Option<Adam>,
    /// Softmax probabilities of the latest decision (telemetry + UI).
    pub last_probs: [f32; 6],
    /// The strategy currently in force (index into STRATEGY_LABELS).
    pub current: usize,
    /// Exponential running baseline of returns (variance reduction).
    baseline: f32,
    baseline_n: u64,
    /// Running scale of return deviations (advantage normalization).
    dev_scale: f32,
    /// Return (score delta) of the current period, set at commit time.
    last_return: f32,
    /// Cached input features of the decision being evaluated.
    pending_input: Vec<f32>,
    pending_action: usize,
    has_pending: bool,
    pub loss_hist: RingF32,
    pub grad_hist: RingF32,
    pub entropy_hist: RingF32,
}

impl PolicyNet {
    pub fn new(rng: &mut Rng, lr: f32) -> Self {
        let net = Mlp::new(rng, &[POLICY_INPUT_DIM, 24, 6]);
        let opt = Adam::new(&net, lr);
        PolicyNet {
            net,
            opt: Some(opt),
            last_probs: [1.0 / 6.0; 6],
            current: 0,
            baseline: 0.0,
            baseline_n: 0,
            dev_scale: 0.1,
            last_return: 0.0,
            pending_input: vec![0.0; POLICY_INPUT_DIM],
            pending_action: 0,
            has_pending: false,
            loss_hist: RingF32::new(256),
            grad_hist: RingF32::new(256),
            entropy_hist: RingF32::new(256),
        }
    }

    /// Decide the next strategic posture from macro features. The decision
    /// is *remembered* so `commit_outcome` can train on it later — that is
    /// the RL loop closing on real consequences.
    pub fn decide(&mut self, features: &[f32], rng: &mut Rng) -> usize {
        let mut feats = vec![0.0f32; POLICY_INPUT_DIM];
        let n = features.len().min(POLICY_INPUT_DIM);
        feats[..n].copy_from_slice(&features[..n]);
        let logits = self.net.forward(&feats);
        let probs = softmax(&logits);
        self.last_probs = probs;
        // Sample from π(a|s)
        let mut r = rng.f01();
        let mut a = 0usize;
        for (i, p) in probs.iter().enumerate() {
            r -= p;
            if r <= 0.0 {
                a = i;
                break;
            }
        }
        self.current = a;
        self.pending_input = feats;
        self.pending_action = a;
        self.has_pending = true;
        let entropy = -probs.iter().map(|p| p * p.ln()).sum::<f32>();
        self.entropy_hist.push(entropy);
        a
    }

    /// Close the RL loop: the civilization actually experienced
    /// `score_delta` under the strategy sampled earlier. Train on it.
    pub fn commit_outcome(&mut self, score_delta: f32) {
        if !self.has_pending {
            return;
        }
        self.has_pending = false;
        self.last_return = score_delta;
        // EMA baseline (mean return under the current policy) + running
        // deviation for advantage normalization — the standard variance
        // reduction of policy-gradient methods. A saturating first-sample
        // baseline would kill positive reinforcement of good strategies
        // (the classic REINFORCE pathology), so we track mean and scale.
        self.baseline_n += 1;
        let alpha = if self.baseline_n < 8 { 0.3 } else { 0.12 };
        let dev = score_delta - self.baseline;
        self.baseline += alpha * dev;
        // running |deviation| as a cheap scale estimate
        self.dev_scale = 0.9 * self.dev_scale + 0.1 * dev.abs();
        let scale = (self.dev_scale * 0.3 + 0.05).max(1e-3);
        let advantage = (dev / scale).clamp(-4.0, 4.0);

        // π(a|s) under the *stored* input (weights unchanged since decide()).
        let logits = self.net.forward(&self.pending_input);
        let probs = softmax(&logits);
        // REINFORCE gradient wrt logits: adv * (onehot − π)
        let mut grad = [0.0f32; 6];
        for i in 0..6 {
            let onehot = if i == self.pending_action { 1.0 } else { 0.0 };
            grad[i] = -advantage * (onehot - probs[i]);
        }
        // Loss magnitude for telemetry: −advantage · log π(a|s)
        let logp = probs[self.pending_action].max(1e-7).ln();
        let loss = -advantage * logp;
        self.net.zero_grads();
        self.net.backward(&grad);
        if let Some(opt) = self.opt.as_mut() {
            opt.step(&mut self.net, 1.0);
        }
        self.loss_hist.push(loss);
        self.grad_hist.push(self.net.last_grad_norm);
    }

    /// Latest training telemetry (loss, grad norm, entropy, return).
    pub fn telemetry(&self) -> (f32, f32, f32, f32) {
        (
            self.loss_hist.last(),
            self.grad_hist.last(),
            self.entropy_hist.last(),
            self.last_return,
        )
    }

    /// Mean losses over the whole retained history, for the loss curve.
    pub fn loss_curve(&self, points: usize) -> Vec<f32> {
        let n = self.loss_hist.len();
        if n == 0 {
            return Vec::new();
        }
        let k = points.min(n);
        // Average over equal buckets so the curve stays readable.
        let mut out = Vec::with_capacity(k);
        for b in 0..k {
            let i0 = b * n / k;
            let i1 = ((b + 1) * n / k).max(i0 + 1);
            let mut s = 0.0;
            let mut c = 0;
            for i in i0..i1.min(n) {
                s += self.loss_hist.get(i);
                c += 1;
            }
            out.push(if c > 0 { s / c as f32 } else { 0.0 });
        }
        out
    }
}

pub fn softmax(v: &[f32]) -> [f32; 6] {
    let mut m = f32::MIN;
    for x in v.iter().take(6) {
        m = m.max(*x);
    }
    let mut out = [0.0f32; 6];
    let mut sum = 0.0;
    for i in 0..6 {
        let e = (v[i] - m).exp();
        out[i] = e;
        sum += e;
    }
    for o in out.iter_mut() {
        *o /= sum.max(1e-12);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn softmax_normalizes() {
        let s = softmax(&[1.0, 2.0, 3.0, -1.0, 0.0, 0.5]);
        let sum: f32 = s.iter().sum();
        assert!((sum - 1.0).abs() < 1e-5);
        assert!(s.iter().all(|p| *p >= 0.0));
    }

    #[test]
    fn policy_learns_consistent_rewards() {
        // Give the policy a synthetic-but-consistent reward stream: strategy 2
        // always scores +1, others 0. Over time π(2) should rise — real RL.
        let mut rng = Rng::new(77);
        let mut p = PolicyNet::new(&mut rng, 0.03);
        for i in 0..1200 {
            let feats = [0.1 * ((i % 7) as f32) - 0.3; POLICY_INPUT_DIM];
            let a = p.decide(&feats, &mut rng);
            let reward = if a == 2 { 1.0 } else { 0.0 };
            p.commit_outcome(reward);
        }
        let probs = p.last_probs;
        // After training, strategy 2 must hold the largest share of π.
        let max_other = probs
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != 2)
            .map(|(_, v)| *v)
            .fold(f32::MIN, |a, b| a.max(b));
        assert!(
            probs[2] > max_other,
            "policy did not learn: {:?}",
            probs
        );
    }
}
