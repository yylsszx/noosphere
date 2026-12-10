//! Super-civilization stages: the research narrative of the engine.
//!
//! A "planetary integration index" tracks how far the warring tribes have
//! come toward ONE emergent planetary civilization — measured from real
//! signals: trade network density, cultural alignment, shared ideas, peace
//! and technology. Crossing thresholds emits era-shift events; reaching the
//! final stage is the emergence of a "super-civilization" — the thing this
//! whole engine exists to study.

use nx_core::JsonWriter;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Stage {
    Tribal = 0,         // 部落时代
    Villages = 1,       // 村落时代
    Chiefdoms = 2,      // 酋邦时代
    Kingdoms = 3,       // 王国时代
    Empires = 4,        // 帝国时代
    NetworkedStates = 5, // 网络国家
    Commonwealth = 6,   // 全球共同体
    SuperCivilization = 7, // 超级文明涌现
}

pub const STAGE_LABELS_ZH: [&str; 8] = [
    "部落时代", "村落时代", "酋邦时代", "王国时代",
    "帝国时代", "网络国家", "全球共同体", "超级文明",
];

pub const STAGE_LABELS_EN: [&str; 8] = [
    "Tribal Dawn", "Age of Villages", "Age of Chiefdoms", "Age of Kingdoms",
    "Age of Empires", "Networked States", "Planetary Commonwealth",
    "Super-Civilization",
];

/// Integration thresholds between stages.
const THRESHOLDS: [f32; 7] = [0.04, 0.12, 0.22, 0.35, 0.48, 0.62, 0.78];

pub struct StageMachine {
    pub stage: Stage,
    pub index: f32,   // 0..1 integration index
    pub history: Vec<(u64, f32)>,
}

impl StageMachine {
    pub fn new() -> Self {
        StageMachine {
            stage: Stage::Tribal,
            index: 0.0,
            history: Vec::with_capacity(2048),
        }
    }

    /// Recompute the integration index from real system signals.
    /// All inputs are [0,1].
    pub fn update(
        &mut self,
        tick: u64,
        trade_density: f32,
        cultural_alignment: f32,
        tech_max: f32,
        peace_index: f32,
        shared_ideas: f32,
    ) -> Option<Stage> {
        self.index = (trade_density * 0.22
            + cultural_alignment * 0.24
            + tech_max * 0.18
            + peace_index * 0.16
            + shared_ideas * 0.20)
            .clamp(0.0, 1.0);
        self.history.push((tick, self.index));
        if self.history.len() > 4096 {
            self.history.remove(0);
        }
        // find the stage for this index
        let mut s = Stage::Tribal;
        for (i, th) in THRESHOLDS.iter().enumerate() {
            if self.index >= *th {
                s = match i {
                    0 => Stage::Villages,
                    1 => Stage::Chiefdoms,
                    2 => Stage::Kingdoms,
                    3 => Stage::Empires,
                    4 => Stage::NetworkedStates,
                    5 => Stage::Commonwealth,
                    _ => Stage::SuperCivilization,
                };
            }
        }
        if s != self.stage {
            let old = self.stage;
            self.stage = s;
            return if s as u8 > old as u8 {
                Some(s) // ascended
            } else {
                None // regression noted but no fanfare
            };
        }
        None
    }

    /// Progress toward the next stage (0..1) for UI bars.
    pub fn progress_next(&self) -> f32 {
        let cur = self.stage as u8;
        if cur >= 7 {
            return 1.0;
        }
        let lo = THRESHOLDS[cur as usize];
        let hi = THRESHOLDS[(cur + 1) as usize];
        ((self.index - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0)
    }

    pub fn write_json(&self, out: &mut JsonWriter) {
        out.key_int("stage", self.stage as u8 as i64);
        out.key_str("stageZh", STAGE_LABELS_ZH[self.stage as usize]);
        out.key_str("stageEn", STAGE_LABELS_EN[self.stage as usize]);
        out.key_num("index", self.index as f64);
        out.key_num("progressNext", self.progress_next() as f64);
        out.key_arr("history");
        let n = self.history.len();
        let step = (n / 128).max(1);
        for (i, (t, v)) in self.history.iter().enumerate() {
            if i % step == 0 {
                out.begin_arr();
                out.num(*t as f64);
                out.num(*v as f64);
                out.end_arr();
            }
        }
        out.end_arr();
    }
}
