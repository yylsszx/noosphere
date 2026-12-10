//! Uniform-grid spatial hash for O(1) neighbor queries over thousands of
//! agents. Rebuilt each tick; cells store agent indices into a parallel
//! positions array so the structure stays cache-friendly and allocation-free
//! (vectors are reused, never re-allocated in steady state).

pub struct SpatialHash {
    cell: f32,
    cols: u32,
    rows: u32,
    heads: Vec<i32>,  // -1 = empty; else agent index
    next: Vec<i32>,   // intrusive linked lists per cell
    len: usize,
}

impl SpatialHash {
    pub fn new(world_size: u32, cell: f32) -> Self {
        let cols = ((world_size as f32) / cell).ceil().max(1.0) as u32 + 1;
        let rows = cols;
        let n = cols as usize * rows as usize;
        SpatialHash {
            cell,
            cols,
            rows,
            heads: vec![-1; n],
            next: Vec::new(),
            len: 0,
        }
    }

    #[inline]
    fn cell_index(&self, x: f32, y: f32) -> usize {
        let cx = ((x / self.cell).floor() as i32).clamp(0, self.cols as i32 - 1);
        let cy = ((y / self.cell).floor() as i32).clamp(0, self.rows as i32 - 1);
        (cy as usize) * self.cols as usize + cx as usize
    }

    /// Rebuild from flat positions (x, y per entity). Capacity is kept.
    pub fn rebuild(&mut self, xs: &[f32], ys: &[f32]) {
        let n = xs.len();
        if self.next.len() < n {
            self.next.resize(n, -1);
        }
        self.next[..n].iter_mut().for_each(|v| *v = -1);
        for h in self.heads.iter_mut() {
            *h = -1;
        }
        self.len = n;
        for i in 0..n {
            let c = self.cell_index(xs[i], ys[i]);
            self.next[i] = self.heads[c];
            self.heads[c] = i as i32;
        }
    }

    /// Visit all neighbors within `radius` of (x, y). The closure receives
    /// candidate indices; distance checking is left to the caller so it can
    /// compare squared distances without sqrt.
    pub fn for_each_near<F: FnMut(usize)>(&self, x: f32, y: f32, radius: f32, mut f: F) {
        let r = radius.max(self.cell);
        let x0 = ((x - r) / self.cell).floor() as i32;
        let x1 = ((x + r) / self.cell).floor() as i32;
        let y0 = ((y - r) / self.cell).floor() as i32;
        let y1 = ((y + r) / self.cell).floor() as i32;
        let x0 = x0.clamp(0, self.cols as i32 - 1);
        let x1 = x1.clamp(0, self.cols as i32 - 1);
        let y0 = y0.clamp(0, self.rows as i32 - 1);
        let y1 = y1.clamp(0, self.rows as i32 - 1);
        for cy in y0..=y1 {
            let row = cy as usize * self.cols as usize;
            for cx in x0..=x1 {
                let mut i = self.heads[row + cx as usize];
                while i >= 0 {
                    f(i as usize);
                    i = self.next[i as usize];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_inserted_points() {
        let mut h = SpatialHash::new(256, 8.0);
        let xs = [10.0, 10.1, 80.0, 200.0];
        let ys = [10.0, 10.2, 80.0, 40.0];
        h.rebuild(&xs, &ys);
        let mut hits = 0;
        h.for_each_near(10.0, 10.0, 5.0, |_| hits += 1);
        assert_eq!(hits, 2, "expected the two clustered points only");
        let mut far = 0;
        h.for_each_near(80.0, 80.0, 3.0, |_| far += 1);
        assert_eq!(far, 1);
    }
}
