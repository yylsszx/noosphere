//! Culture: the evolving value system of a civilization.
//!
//! Culture is a 6-vector drifting under internal selection (institutions
//! pull it) and external pressure (wars, trade contact, ideas). Religions
//! and ideas spread memetically along trade routes and contact zones.

use nx_core::math::clamp;
use nx_core::rng::Rng;

/// Cultural value axes in [-1, 1].
pub mod axis {
    pub const OPENNESS: usize = 0; // curiosity toward foreign ideas
    pub const AGGRESSION: usize = 1; // propensity to conflict
    pub const PIETY: usize = 2; // religiosity
    pub const INNOVATION: usize = 3; // experimentation
    pub const HIERARCHY: usize = 4; // centralization
    pub const COHESION: usize = 5; // social solidarity ("asabiya")
}

pub const AXES: usize = 6;
pub const AXIS_LABELS: [&str; AXES] = [
    "开放 Openness",
    "尚武 Aggression",
    "虔信 Piety",
    "创新 Innovation",
    "集权 Hierarchy",
    "凝聚 Cohesion",
];

#[derive(Clone)]
pub struct Culture {
    pub v: [f32; AXES],
    /// Founded religion (if any): (name, founder, founding_tick)
    pub religion: Option<(String, String, u64)>,
    /// follower share of religions present in this civ (memetic states)
    pub religion_vigor: f32,
}

impl Culture {
    pub fn new(rng: &mut Rng) -> Self {
        let mut v = [0.0f32; AXES];
        for i in 0..AXES {
            v[i] = clamp(rng.range(-0.5, 0.5), -1.0, 1.0);
        }
        Culture {
            v,
            religion: None,
            religion_vigor: 0.0,
        }
    }

    /// Culture drifts under pressure; institutions pull toward their pole.
    pub fn drift(&mut self, rng: &mut Rng, pull: &[f32; AXES], learning: f32) {
        for i in 0..AXES {
            let noise = rng.normal() * 0.02;
            self.v[i] = clamp(self.v[i] * 0.9995 + pull[i] * 0.0015 * learning + noise, -1.0, 1.0);
        }
    }

    /// Cultural distance to another culture (0 = identical, 2 = opposite).
    pub fn distance(&self, other: &Culture) -> f32 {
        let mut d = 0.0;
        for i in 0..AXES {
            d += (self.v[i] - other.v[i]).abs();
        }
        d / AXES as f32
    }

    /// Memetic convergence when cultures trade / contact each other.
    pub fn blend(&mut self, other: &mut Culture, rate: f32) {
        for i in 0..AXES {
            let avg = (self.v[i] + other.v[i]) * 0.5;
            self.v[i] += (avg - self.v[i]) * rate;
            other.v[i] += (avg - other.v[i]) * rate;
        }
    }

    pub fn write_json(&self, out: &mut nx_core::JsonWriter) {
        out.key_num_arr("values", &self.v);
        if let Some((name, founder, tick)) = &self.religion {
            out.key_str("religion", name);
            out.key_str("prophet", founder);
            out.key_int("religionTick", *tick as i64);
            out.key_num("religionVigor", self.religion_vigor as f64);
        }
    }
}
