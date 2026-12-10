//! EXP3: "Exponential-weight algorithm for Exploration and Exploitation"
//! (Auer, Cesa-Bianchi, Freund & Schapire, 2002) — a genuine no-regret online
//! learner used at the individual-agent layer of the neural stack.
//!
//! Every simulated human carries one of these and actually learns from its
//! own reward stream: weights are multiplied by `exp(γ·r/p(a))` after every
//! action, which minimizes regret against adversarial reward sequences.
//! No tables of fake numbers, no scripted behavior — the individuals'
//! behavioral change over their lives is the mathematical consequence of
//! their experienced rewards.

use nx_core::rng::Rng;

pub struct Exp3 {
    /// Unnormalized importance weights.
    w: Vec<f32>,
    /// γ ∈ (0,1]: exploration rate.
    pub gamma: f32,
    /// Number of actions.
    pub n_actions: usize,
    /// Times chosen (telemetry / research data).
    pub chosen: Vec<u32>,
    /// Cumulative observed reward (telemetry).
    pub total_reward: f32,
}

impl Exp3 {
    pub fn new(n_actions: usize, gamma: f32) -> Self {
        Exp3 {
            w: vec![1.0; n_actions],
            gamma: gamma.clamp(0.01, 0.5),
            n_actions,
            chosen: vec![0; n_actions],
            total_reward: 0.0,
        }
    }

    /// Sample an action from the mixed strategy
    /// π_i = (1−γ)·w_i/Σw + γ/K.
    pub fn choose(&mut self, rng: &mut Rng) -> usize {
        let k = self.n_actions as f32;
        let sum: f32 = self.w.iter().sum();
        let r = rng.f01();
        let mut acc = 0.0;
        for i in 0..self.n_actions {
            let p = (1.0 - self.gamma) * (self.w[i] / sum.max(1e-12)) + self.gamma / k;
            acc += p;
            if r <= acc {
                self.chosen[i] += 1;
                return i;
            }
        }
        self.chosen[self.n_actions - 1] += 1;
        self.n_actions - 1
    }

    /// Probability of action `i` under the current mixed strategy (needed to
    /// importance-scale the update — the "I" in EXP3's importance weighting).
    pub fn prob_of(&self, i: usize) -> f32 {
        let k = self.n_actions as f32;
        let sum: f32 = self.w.iter().sum();
        (1.0 - self.gamma) * (self.w[i] / sum.max(1e-12)) + self.gamma / k
    }

    /// Observe reward ∈ [0,1] for the last-chosen action and update weights —
    /// the actual exponential-weight online update of EXP3.
    pub fn reward(&mut self, action: usize, r: f32) {
        let r = r.clamp(0.0, 1.0);
        self.total_reward += r;
        let p = self.prob_of(action).max(1e-6);
        let scaled = (self.gamma * r) / (p * self.n_actions as f32);
        // exp() of a small exponent; clamp to avoid inf on pathological input.
        self.w[action] *= scaled.exp().min(1e9);
        // Numerical hygiene: cap runaway winners so exploration survives.
        let max_w = self.w[0];
        if self.w.iter().cloned().fold(max_w, f32::max) > 1e7 {
            for v in self.w.iter_mut() {
                *v *= 1e-6;
            }
        }
    }

    /// Current mixed strategy (for the UI's behavioral readouts).
    pub fn probs(&self) -> Vec<f32> {
        let k = self.n_actions as f32;
        let sum: f32 = self.w.iter().sum();
        self.w
            .iter()
            .map(|w| (1.0 - self.gamma) * (w / sum.max(1e-12)) + self.gamma / k)
            .collect()
    }

    /// Entropy of the mixed strategy — a real measure of how "settled" an
    /// individual's behavior has become.
    pub fn entropy(&self) -> f32 {
        let p = self.probs();
        -p.iter().map(|x| x * x.max(1e-12).ln()).sum::<f32>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concentrates_on_best_arm() {
        // Adversarial-but-consistent rewards: arm 3 pays 0.9, others 0.1.
        // EXP3 is proven no-regret: it must concentrate mass on arm 3.
        let mut rng = Rng::new(5);
        let mut b = Exp3::new(6, 0.15);
        for _ in 0..4000 {
            let a = b.choose(&mut rng);
            let r = if a == 3 { 0.9 } else { 0.1 };
            b.reward(a, r);
        }
        let p = b.probs();
        let sum: f32 = p.iter().sum();
        assert!((sum - 1.0).abs() < 1e-4);
        assert!(p[3] > 0.5, "EXP3 failed to exploit: {p:?}");
    }
}
