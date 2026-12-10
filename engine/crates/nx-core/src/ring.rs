//! Fixed-capacity ring buffers for history series (metrics, losses).
//!
//! History is the substrate of the *real* learning systems: regression
//! targets come from recorded transitions, and UI sparklines read directly
//! from these buffers.

/// Plain f32 ring with total-inserted counter for absolute indexing.
pub struct RingF32 {
    data: Vec<f32>,
    cap: usize,
    head: usize, // next write slot
    total: u64,
}

impl RingF32 {
    pub fn new(cap: usize) -> Self {
        RingF32 {
            data: vec![0.0; cap],
            cap,
            head: 0,
            total: 0,
        }
    }

    pub fn push(&mut self, v: f32) {
        self.data[self.head] = v;
        self.head = (self.head + 1) % self.cap;
        self.total += 1;
    }

    pub fn len(&self) -> usize {
        self.total.min(self.cap as u64) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// i-th oldest retained sample.
    pub fn get(&self, i: usize) -> f32 {
        let n = self.len();
        debug_assert!(i < n);
        let start = (self.head + self.cap - n) % self.cap;
        self.data[(start + i) % self.cap]
    }

    /// i-th most recent (0 = latest).
    pub fn get_recent(&self, i: usize) -> f32 {
        let n = self.len();
        debug_assert!(i < n);
        self.data[(self.head + self.cap - 1 - i) % self.cap]
    }

    pub fn last(&self) -> f32 {
        if self.len() == 0 {
            0.0
        } else {
            self.get_recent(0)
        }
    }

    /// Mean over the last `k` samples (or all if fewer).
    pub fn mean_last(&self, k: usize) -> f32 {
        let n = self.len().min(k);
        if n == 0 {
            return 0.0;
        }
        let mut s = 0.0;
        for i in 0..n {
            s += self.get_recent(i);
        }
        s / n as f32
    }

    /// Write the whole retained history (oldest first) into a JsonWriter array.
    pub fn write_json(&self, out: &mut crate::json::JsonWriter) {
        out.begin_arr();
        let n = self.len();
        for i in 0..n {
            out.num(self.get(i) as f64);
        }
        out.end_arr();
    }

    pub fn capacity(&self) -> usize {
        self.cap
    }

    pub fn total_pushed(&self) -> u64 {
        self.total
    }
}

/// Generic transition record ring (feature vector -> target vector) used as
/// the online replay memory of the civilization neural networks. This is the
/// *data of real experience* the networks regress on.
pub struct ReplayRing {
    feats: Vec<Vec<f32>>,
    targets: Vec<Vec<f32>>,
    head: usize,
    pub total: u64,
}

impl ReplayRing {
    pub fn new(cap: usize, feat_dim: usize, target_dim: usize) -> Self {
        ReplayRing {
            feats: vec![vec![0.0; feat_dim]; cap],
            targets: vec![vec![0.0; target_dim]; cap],
            head: 0,
            total: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        self.feats.len()
    }

    pub fn len(&self) -> usize {
        self.total.min(self.feats.len() as u64) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Record one observed transition.
    pub fn push(&mut self, feat: &[f32], target: &[f32]) {
        let slot = self.head;
        let fl = feat.len().min(self.feats[slot].len());
        let tl = target.len().min(self.targets[slot].len());
        self.feats[slot][..fl].copy_from_slice(&feat[..fl]);
        self.targets[slot][..tl].copy_from_slice(&target[..tl]);
        self.head = (slot + 1) % self.feats.len();
        self.total += 1;
    }

    /// Fetch a copy of the i-th retained record (oldest-first indexing).
    pub fn get(&self, i: usize) -> (&[f32], &[f32]) {
        let n = self.len();
        debug_assert!(i < n);
        let start = (self.head + self.feats.len() - n) % self.feats.len();
        let s = (start + i) % self.feats.len();
        (&self.feats[s], &self.targets[s])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_wraps() {
        let mut r = RingF32::new(4);
        for i in 0..6 {
            r.push(i as f32);
        }
        assert_eq!(r.len(), 4);
        assert_eq!(r.get(0), 2.0); // oldest retained
        assert_eq!(r.last(), 5.0);
        assert_eq!(r.get_recent(1), 4.0);
        assert_eq!(r.total_pushed(), 6);
        assert_eq!(r.mean_last(2), 4.5);
    }

    #[test]
    fn replay_keeps_latest() {
        let mut r = ReplayRing::new(3, 2, 1);
        r.push(&[1.0, 1.0], &[0.0]);
        r.push(&[2.0, 2.0], &[0.0]);
        r.push(&[3.0, 3.0], &[0.0]);
        r.push(&[4.0, 4.0], &[1.0]);
        assert_eq!(r.len(), 3);
        let (f, t) = r.get(0);
        assert_eq!(f, &[2.0, 2.0]); // oldest retained
        let (f2, t2) = r.get(2);
        assert_eq!(f2, &[4.0, 4.0]);
        assert_eq!(*t2.first().unwrap(), 1.0);
        assert_eq!(t, &[0.0]);
    }
}
