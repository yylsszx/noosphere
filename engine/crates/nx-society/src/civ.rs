//! Civilization: a society of settlements + culture + tech + a REAL
//! policy-gradient RL agent deciding its grand strategy + a REAL regression
//! world model predicting its own future macro state.

use crate::culture::Culture;
use crate::names::Language;
use crate::tech::{strategy_tech_weights, TechState, BRANCHES};
use nx_core::rng::Rng;
use nx_neural::{Mlp, PolicyNet};
use nx_neural::mlp::Adam;

/// How often (ticks) the policy network makes a new strategic decision.
pub const POLICY_PERIOD: u32 = 160;

pub struct Civ {
    pub id: i16,
    pub name: String,
    pub color: u32, // 0xRRGGBB
    pub language: Language,
    pub culture: Culture,
    pub tech: TechState,
    pub capital: Option<i16>,
    /// Strategic posture from the policy net: expand/research/military/
    /// trade/culture/welfare, sampled from π(a|s).
    pub strategy: [f32; 6],
    pub strategy_label: usize,
    /// REINFORCE policy network — the civilization's "brain".
    pub policy: PolicyNet,
    /// Online regression world model: macro state -> next macro state.
    pub world_model: Mlp,
    pub world_model_opt: Option<Adam>,
    /// Civ score (used as RL return): population + tech + territory + wealth.
    pub score: f32,
    pub prev_score: f32,
    /// Macro features at the last policy decision (cached for the
    /// world-model training input).
    pub last_features: Vec<f32>,
    pub alive: bool,
    pub founded_tick: u64,
    /// Cumulative counters for the chronicle / research view.
    pub total_wars: u32,
    pub total_battles: u32,
    pub war_deaths: f32,
    /// War weariness 0..1 (suppresses aggression).
    pub war_weary: f32,
}

/// Input features of the civ policy/world nets (20 dims, normalized ~[-1,1]).
pub fn macro_features(
    out: &mut [f32; 20],
    pop_norm: f32,
    territory_norm: f32,
    food_ratio: f32,
    wealth_norm: f32,
    tech_norm: f32,
    threat: f32,
    border_friction: f32,
    trade_norm: f32,
    research_flow: f32,
    unrest: f32,
    plague: f32,
    war_weary: f32,
    strategy: &[f32; 6],
) {
    *out = [
        pop_norm * 2.0 - 1.0,
        territory_norm * 2.0 - 1.0,
        food_ratio * 2.0 - 1.0,
        wealth_norm * 2.0 - 1.0,
        tech_norm * 2.0 - 1.0,
        threat,
        border_friction,
        trade_norm * 2.0 - 1.0,
        research_flow,
        unrest,
        plague,
        war_weary,
        strategy[0] * 2.0 - 1.0,
        strategy[1] * 2.0 - 1.0,
        strategy[2] * 2.0 - 1.0,
        strategy[3] * 2.0 - 1.0,
        strategy[4] * 2.0 - 1.0,
        strategy[5] * 2.0 - 1.0,
        0.0, // reserved
        0.0, // reserved
    ];
}

impl Civ {
    pub fn new(id: i16, rng: &mut Rng, x: f32, y: f32) -> Self {
        let language = Language::new(rng);
        let name = language.civilization_name(rng);
        let culture = Culture::new(rng);
        let tech = TechState::new(rng);
        let hue = (id as f32) * 137.5; // golden-angle hue spread
        let color = hsl_to_rgb(hue, 0.62, 0.55);
        let mut policy = PolicyNet::new(rng, 0.03);
        let a = policy.decide(&[0.0; nx_neural::POLICY_INPUT_DIM], rng);
        let strategy = onehot_fade(a);
        let world_model = Mlp::new(rng, &[20, 20, 8]);
        let world_model_opt = Some(Adam::new(&world_model, 0.01));
        Civ {
            id,
            name,
            color,
            language,
            culture,
            tech,
            capital: None,
            strategy,
            strategy_label: a,
            policy,
            world_model,
            world_model_opt,
            score: 0.0,
            prev_score: 0.0,
            last_features: vec![0.0; 20],
            alive: true,
            founded_tick: 0,
            total_wars: 0,
            total_battles: 0,
            war_deaths: 0.0,
            war_weary: 0.0,
        }
        .at(x, y)
    }

    fn at(self, _x: f32, _y: f32) -> Self {
        self
    }

    /// Current strategy weights mapped to research preferences.
    pub fn tech_weights(&self) -> [f32; BRANCHES] {
        strategy_tech_weights(&self.strategy)
    }

    /// The policy network samples a new strategy from its learned π(a|s).
    pub fn decide_strategy(&mut self, features: &[f32], rng: &mut Rng) {
        self.last_features = features.to_vec();
        let a = self.policy.decide(features, rng);
        self.strategy_label = a;
        self.strategy = onehot_fade(a);
        // war weariness suppresses the military arm
        if self.war_weary > 0.5 {
            self.strategy[2] *= (1.0 - self.war_weary).max(0.2);
        }
    }

    /// RL reward = civilization score delta between policy periods.
    pub fn commit_score(&mut self, score: f32) {
        let delta = score - self.prev_score;
        self.prev_score = score;
        self.score = score;
        self.policy.commit_outcome(delta);
    }

    /// Train the world model on an observed macro transition
    /// (features_prev -> observed next deltas). Real online regression.
    pub fn train_world_model(&mut self, observed_next: &[f32; 8]) -> f32 {
        if self.last_features.len() != 20 {
            return 0.0;
        }
        let pred = self.world_model.forward(&self.last_features);
        // MSE gradient: (pred - target)
        let mut grad = [0.0f32; 8];
        let mut loss = 0.0f32;
        for i in 0..8 {
            let d = pred[i] - observed_next[i];
            grad[i] = d;
            loss += d * d;
        }
        self.world_model.zero_grads();
        self.world_model.backward(&grad);
        if let Some(opt) = self.world_model_opt.as_mut() {
            opt.step(&mut self.world_model, 1.0);
        }
        loss * 0.5
    }

    pub fn write_json(&self, out: &mut nx_core::JsonWriter) {
        out.begin_obj();
        self.write_fields(out);
        out.end_obj();
    }

    /// Fields only — for callers composing a larger object.
    pub fn write_fields(&self, out: &mut nx_core::JsonWriter) {
        out.key_int("id", self.id as i64);
        out.key_str("name", &self.name);
        out.key_int("color", self.color as i64);
        out.key_bool("alive", self.alive);
        out.key_int("founded", self.founded_tick as i64);
        if let Some(c) = self.capital {
            out.key_int("capital", c as i64);
        }
        out.key_num("score", self.score as f64);
        out.key_str("strategy", nx_neural::STRATEGY_LABELS[self.strategy_label]);
        out.key_num_arr("strategyVec", &self.strategy);
        out.key_str("strategyZh", crate::civ::STRATEGY_ZH[self.strategy_label]);
        let (loss, grad, ent, ret) = self.policy.telemetry();
        out.key_num("policyLoss", loss as f64);
        out.key_num("policyGradNorm", grad as f64);
        out.key_num("policyEntropy", ent as f64);
        out.key_num("lastReturn", ret as f64);
        out.key_obj("tech");
        self.tech.write_json(out);
        out.end_obj();
        out.key_obj("culture");
        self.culture.write_json(out);
        out.end_obj();
    }
}

pub const STRATEGY_ZH: [&str; 6] = ["拓殖", "研究", "军事", "贸易", "文化", "民生"];

fn onehot_fade(a: usize) -> [f32; 6] {
    // Soft one-hot: primary 0.9, secondary bleed 0.08 — keeps allocations
    // from being razor-switchy between periods.
    let mut s = [0.08f32; 6];
    s[a] = 0.9;
    s
}

fn hsl_to_rgb(h_deg: f32, s: f32, l: f32) -> u32 {
    let h = (h_deg % 360.0) / 60.0;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let m = l - c * 0.5;
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to8 = |v: f32| ((v + m) * 255.0).clamp(0.0, 255.0) as u32;
    (to8(r) << 16) | (to8(g) << 8) | to8(b)
}
