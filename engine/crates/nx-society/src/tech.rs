//! Technology: a branching research tree driven by scholar effort.
//!
//! Research points are produced by studying agents (nx-agents action 6) and
//! multiplied by the civilization's innovation culture and wealth. Levels
//! grant concrete stat modifiers — this is the *real* causal chain from
//! learning individuals to societal capability.

use nx_core::rng::Rng;

pub const BRANCHES: usize = 10;
pub const BRANCH_LABELS: [&str; BRANCHES] = [
    "农业 Agriculture",
    "工具 Tools",
    "军事 Military",
    "治理 Governance",
    "医学 Medicine",
    "航海 Navigation",
    "天文 Astronomy",
    "文字 Writing",
    "冶金 Metallurgy",
    "能源 Energy",
];

#[derive(Clone)]
pub struct TechState {
    /// Level per branch, 0..10.
    pub levels: [f32; BRANCHES],
    /// Accumulated research points not yet spent.
    pub points: f32,
    /// Total breakthroughs ever achieved.
    pub breakthroughs: u32,
}

impl TechState {
    pub fn new(rng: &mut Rng) -> Self {
        let mut levels = [0.0f32; BRANCHES];
        // starting cultures know a little farming/fire everywhere
        levels[0] = rng.range(0.4, 1.0);
        levels[1] = rng.range(0.3, 0.9);
        TechState {
            levels,
            points: 0.0,
            breakthroughs: 0,
        }
    }

    pub fn agri(&self) -> f32 {
        self.levels[0]
    }
    pub fn tools(&self) -> f32 {
        self.levels[1]
    }
    pub fn military(&self) -> f32 {
        self.levels[2] + self.levels[8] * 0.4
    }
    pub fn trade_routes(&self) -> f32 {
        self.levels[5] * 0.6 + self.levels[7] * 0.4
    }
    pub fn writing(&self) -> f32 {
        self.levels[7]
    }

    pub fn avg_level(&self) -> f32 {
        self.levels.iter().sum::<f32>() / BRANCHES as f32
    }

    pub fn max_level(&self) -> f32 {
        self.levels.iter().cloned().fold(0.0f32, f32::max)
    }

    /// Cost of the next level on a branch (grows quadratically).
    fn cost(level: f32) -> f32 {
        6.0 + level * level * 3.2
    }

    /// Spend accumulated points. `weights` comes from the policy network's
    /// strategy (research branch preferences) — so the RL learner shapes the
    /// direction of science. Returns Some(branch) on a breakthrough.
    pub fn advance(&mut self, weights: &[f32; BRANCHES]) -> Option<usize> {
        // Cheap deterministic pick: highest weighted affordable branch.
        let mut best: Option<usize> = None;
        let mut best_score = -1.0f32;
        for b in 0..BRANCHES {
            if self.levels[b] >= 10.0 {
                continue;
            }
            let c = Self::cost(self.levels[b]);
            if self.points < c {
                continue;
            }
            let score = weights[b] / (1.0 + self.levels[b] * 0.25);
            if score > best_score {
                best_score = score;
                best = Some(b);
            }
        }
        if let Some(b) = best {
            self.points -= Self::cost(self.levels[b]);
            self.levels[b] = (self.levels[b] + 1.0).min(10.0);
            self.breakthroughs += 1;
            Some(b)
        } else {
            None
        }
    }

    pub fn write_json(&self, out: &mut nx_core::JsonWriter) {
        out.key_num_arr("levels", &self.levels);
        out.key_num("points", self.points as f64);
        out.key_int("breakthroughs", self.breakthroughs as i64);
        out.key_num("avg", self.avg_level() as f64);
    }
}

/// Default branch weights when no policy preference exists.
pub const EVEN_WEIGHTS: [f32; BRANCHES] = [1.0; BRANCHES];

/// Map the 6 strategy postures onto 10 research branch weights.
pub fn strategy_tech_weights(strategy: &[f32; 6]) -> [f32; BRANCHES] {
    // strategy: expand, research, military, trade, culture, welfare
    let (exp, res, mil, trd, cul, wel) = (
        strategy[0].max(0.05),
        strategy[1].max(0.05),
        strategy[2].max(0.05),
        strategy[3].max(0.05),
        strategy[4].max(0.05),
        strategy[5].max(0.05),
    );
    [
        1.0 + exp * 0.8,             // agriculture
        1.0 + res * 0.6 + wel * 0.2, // tools
        1.0 + mil * 1.4,             // military
        1.0 + wel * 0.8 + cul * 0.4, // governance
        1.0 + wel * 1.0,             // medicine
        1.0 + exp * 1.2 + trd * 0.6, // navigation
        1.0 + res * 0.8 + cul * 0.4, // astronomy
        1.0 + res * 1.0 + cul * 0.8, // writing
        1.0 + mil * 0.8 + trd * 0.4, // metallurgy
        1.0 + res * 1.2,             // energy
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breakthroughs_happen_with_points() {
        let mut rng = Rng::new(3);
        let mut t = TechState::new(&mut rng);
        t.points = 500.0;
        let mut got = 0;
        for _ in 0..10 {
            if t.advance(&EVEN_WEIGHTS).is_some() {
                got += 1;
            }
        }
        assert!(got >= 3);
        assert!(t.breakthroughs >= 3);
        assert!(t.avg_level() > 0.0);
    }

    #[test]
    fn levels_cap_at_ten() {
        let mut rng = Rng::new(9);
        let mut t = TechState::new(&mut rng);
        t.points = 1e9;
        for _ in 0..200 {
            t.advance(&EVEN_WEIGHTS);
        }
        assert!(t.max_level() <= 10.0);
    }
}
