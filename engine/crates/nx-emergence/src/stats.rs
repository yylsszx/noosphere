//! Statistics: the research data substrate. Per-civilization and global
//! histories of every macro metric, sampled every N ticks into fixed ring
//! buffers — this is the data the copilot analyzes and the charts render.

use nx_core::{JsonWriter, RingF32};

pub const METRICS: usize = 8;
pub const METRIC_LABELS: [&str; METRICS] = [
    "population",
    "territory",
    "tech",
    "wealth",
    "war_intensity",
    "trade",
    "integration",
    "pop_civs", // number of living civilizations
];

/// One civilization's metric series (populated by the engine every 20 ticks).
pub struct CivStats {
    pub hist: [RingF32; METRICS], // population, territory, tech, wealth, war, trade, integration, (unused)
    pub latest: [f32; METRICS],
}

impl CivStats {
    pub fn new() -> Self {
        CivStats {
            hist: std::array::from_fn(|_| RingF32::new(512)),
            latest: [0.0; METRICS],
        }
    }

    pub fn record(&mut self, values: [f32; METRICS]) {
        self.latest = values;
        for i in 0..METRICS {
            self.hist[i].push(values[i]);
        }
    }

    pub fn write_json(&self, out: &mut JsonWriter) {
        out.key_num_arr("latest", &self.latest);
        for (i, label) in METRIC_LABELS.iter().enumerate() {
            if i == 7 {
                continue;
            }
            out.key(label);
            self.hist[i].write_json(out); // writes its own [ ]
        }
    }
}

/// Global history.
pub struct Stats {
    pub global: [RingF32; METRICS],
    pub latest: [f32; METRICS],
    pub civs: Vec<CivStats>,
    pub sampled_tick: u64,
    pub samples: u64,
}

impl Stats {
    pub fn new() -> Self {
        Stats {
            global: std::array::from_fn(|_| RingF32::new(2048)),
            latest: [0.0; METRICS],
            civs: Vec::new(),
            sampled_tick: 0,
            samples: 0,
        }
    }

    pub fn ensure_civs(&mut self, n: usize) {
        while self.civs.len() < n {
            self.civs.push(CivStats::new());
        }
    }

    pub fn record_global(&mut self, values: [f32; METRICS]) {
        self.latest = values;
        for i in 0..METRICS {
            self.global[i].push(values[i]);
        }
        self.samples += 1;
    }

    pub fn write_global_json(&self, out: &mut JsonWriter) {
        for (i, label) in METRIC_LABELS.iter().enumerate() {
            out.key_arr(label);
            self.global[i].write_json(out);
            out.end_arr();
        }
    }
}
