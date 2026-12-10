//! nx-world: procedural terrain, biomes, climate and resources.
//!
//! Generates one big continent with coastal shelves, mountain ridges, rivers
//! that flow downhill to the sea, and a latitude-based climate — then lets
//! climate drift slowly across eras. The biome palette mirrors The Human
//! Box's earthy aesthetic: grassland, forest, jungle, savanna, wetland,
//! desert, badlands, taiga, tundra, volcanic.

use nx_core::math::{clamp, lerp};
use nx_core::noise::{fbm, ridged};
use nx_core::rng::Rng;

pub const WORLD_SIZE: u32 = 256; // tiles per axis (256×256)

/// Biome ids — the renderer maps these to colors (earth-tone palette).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Biome {
    DeepOcean = 0,
    Ocean = 1,
    Beach = 2,
    Grassland = 3,
    Forest = 4,
    Jungle = 5,
    Savanna = 6,
    Wetland = 7,
    Desert = 8,
    Badlands = 9,
    Taiga = 10,
    Tundra = 11,
    Mountain = 12,
    SnowPeak = 13,
    Volcanic = 14,
}

pub const BIOME_COUNT: usize = 15;

pub struct World {
    pub size: u32,
    /// Elevation in [0,1]; sea level ~ 0.42.
    pub height: Vec<f32>,
    /// Moisture noise field [0,1].
    pub moisture: Vec<f32>,
    /// Temperature [0,1] (latitude + altitude).
    pub temperature: Vec<f32>,
    /// Fertility [0,1] — how much food foraging/farming yields.
    pub fertility: Vec<f32>,
    /// Ore richness [0,1] (drives tools/military tech).
    pub ore: Vec<f32>,
    /// River mask.
    pub river: Vec<bool>,
    /// Remaining forage stock per tile [0,1] (depleted by gathering,
    /// regrown each season).
    pub forage: Vec<f32>,
    /// Classify each tile.
    pub biome: Vec<u8>,
    /// Slow global climate drift: temperature multiplier.
    pub climate_shift: f32,
    pub climate_trend: f32, // + warming / − cooling
    rng: Rng,
}

fn idx(x: u32, y: u32, size: u32) -> usize {
    (y * size + x) as usize
}

impl World {
    pub fn generate(seed: u64) -> Self {
        let size = WORLD_SIZE;
        let n = (size * size) as usize;
        let rng = Rng::new(seed ^ 0x5750_524C_4431_2024);
        let mut height = vec![0.0f32; n];
        let mut moisture = vec![0.0f32; n];
        let mut temperature = vec![0.0f32; n];
        let mut ore = vec![0.0f32; n];

        // --- elevation: fBm continent with radial falloff (one landmass) ---
        let s = seed as u32;
        let c = size as f32;
        let half = c * 0.5;
        for y in 0..size {
            for x in 0..size {
                let fx = x as f32 / c;
                let fy = y as f32 / c;
                let mut h = fbm(fx * 4.0, fy * 4.0, s, 6, 2.02, 0.52);
                // ridged component carves mountain spines
                let spine = ridged(fx * 3.1, fy * 3.1, s.wrapping_mul(31), 4);
                h = h * 0.72 + spine * 0.28;
                // radial falloff to ocean at map edges
                let dx = (x as f32 - half) / half;
                let dy = (y as f32 - half) / half;
                let d = (dx * dx + dy * dy).sqrt();
                let falloff = clamp(1.18 - d * 1.12, 0.0, 1.0);
                let h = clamp(h * falloff, 0.0, 1.0);
                height[idx(x, y, size)] = h;
                moisture[idx(x, y, size)] = fbm(fx * 5.0 + 7.3, fy * 5.0 - 2.1, s.wrapping_mul(77), 5, 2.0, 0.55);
                ore[idx(x, y, size)] = clamp(ridged(fx * 7.0, fy * 7.0, s.wrapping_mul(191), 4) * 1.15 * (h - 0.35).max(0.0), 0.0, 1.0);
                // base temperature by latitude, altitude cooling applied later
                let lat = (fy - 0.5).abs() * 2.0; // 0 equator .. 1 pole
                temperature[idx(x, y, size)] = clamp(1.0 - lat * 1.05, 0.0, 1.0);
            }
        }

        let mut world = World {
            size,
            height,
            moisture,
            temperature,
            fertility: vec![0.0; n],
            ore,
            river: vec![false; n],
            forage: vec![0.0; n],
            biome: vec![Biome::Ocean as u8; n],
            climate_shift: 0.0,
            climate_trend: 0.0,
            rng,
        };
        world.carve_rivers();
        world.classify_biomes();
        world.compute_fertility();
        world
    }

    /// Walk downhill from wet highlands; carve rivers until reaching the sea.
    fn carve_rivers(&mut self) {
        let size = self.size;
        let mut sources: Vec<(u32, u32)> = Vec::new();
        for _ in 0..26 {
            // candidate spring: high + wet tile
            let mut best = (0u32, 0u32);
            let mut best_score = -1.0f32;
            for _try in 0..40 {
                let x = self.rng.below(size);
                let y = self.rng.below(size);
                let i = idx(x, y, size);
                let h = self.height[i];
                if h < 0.6 {
                    continue;
                }
                let score = h * 0.6 + self.moisture[i] * 0.4 + self.rng.f01() * 0.15;
                if score > best_score {
                    best_score = score;
                    best = (x, y);
                }
            }
            if best_score > 0.0 {
                sources.push(best);
            }
        }
        for (mut x, mut y) in sources {
            for _step in 0..200 {
                let i = idx(x, y, size);
                if self.height[i] < 0.42 {
                    break; // reached the sea
                }
                self.river[i] = true;
                self.moisture[i] = (self.moisture[i] + 0.35).min(1.0);
                // move to lowest neighbor
                let mut nx = x;
                let mut ny = y;
                let mut nh = self.height[i];
                for (dx, dy) in [(-1i32, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
                    let cx = x as i32 + dx;
                    let cy = y as i32 + dy;
                    if cx < 0 || cy < 0 || cx >= size as i32 || cy >= size as i32 {
                        continue;
                    }
                    let j = idx(cx as u32, cy as u32, size);
                    // slight randomness breaks ties and bends rivers
                    let h = self.height[j] + self.rng.f01() * 0.004;
                    if h < nh {
                        nh = h;
                        nx = cx as u32;
                        ny = cy as u32;
                    }
                }
                if nx == x && ny == y {
                    break; // trapped in a pit -> lake-ish, stop
                }
                x = nx;
                y = ny;
            }
        }
    }

    fn classify_biomes(&mut self) {
        let size = self.size;
        for y in 0..size {
            for x in 0..size {
                let i = idx(x, y, size);
                let h = self.height[i];
                let mut t = self.temperature[i] - (h - 0.42).max(0.0) * 0.55; // altitude cooling
                t = clamp(t + self.climate_shift, 0.0, 1.0);
                let m = clamp(self.moisture[i] + if self.river[i] { 0.2 } else { 0.0 }, 0.0, 1.0);
                let b = if h < 0.30 {
                    Biome::DeepOcean
                } else if h < 0.42 {
                    Biome::Ocean
                } else if h < 0.45 {
                    Biome::Beach
                } else if h > 0.82 {
                    if t < 0.35 {
                        Biome::SnowPeak
                    } else {
                        Biome::Mountain
                    }
                } else if h > 0.72 {
                    Biome::Mountain
                } else if t < 0.18 {
                    Biome::Tundra
                } else if t < 0.32 {
                    if m > 0.45 {
                        Biome::Taiga
                    } else {
                        Biome::Tundra
                    }
                } else if t > 0.78 && m > 0.68 {
                    Biome::Jungle
                } else if t > 0.72 && m < 0.3 {
                    Biome::Desert
                } else if m < 0.22 && t > 0.45 {
                    Biome::Badlands
                } else if m > 0.74 {
                    if h < 0.48 {
                        Biome::Wetland
                    } else {
                        Biome::Jungle
                    }
                } else if m > 0.48 {
                    if t > 0.6 {
                        Biome::Savanna
                    } else {
                        Biome::Forest
                    }
                } else {
                    Biome::Grassland
                };
                self.biome[i] = b as u8;
            }
        }
        // sprinkle a couple of volcanic rifts for flavor + ore hotspots
        let n_vol = 2 + self.rng.below(3);
        for _ in 0..n_vol {
            let cx = 20 + self.rng.below(size - 40);
            let cy = 20 + self.rng.below(size - 40);
            let r = 3 + self.rng.below(4);
            for dy in -(r as i32)..=(r as i32) {
                for dx in -(r as i32)..=(r as i32) {
                    let x = cx as i32 + dx;
                    let y = cy as i32 + dy;
                    if x < 0 || y < 0 || x >= size as i32 || y >= size as i32 {
                        continue;
                    }
                    if dx * dx + dy * dy > r as i32 * r as i32 {
                        continue;
                    }
                    let i = idx(x as u32, y as u32, size);
                    if self.height[i] > 0.45 {
                        self.biome[i] = Biome::Volcanic as u8;
                        self.ore[i] = (self.ore[i] + 0.5).min(1.0);
                    }
                }
            }
        }
    }

    /// Fertility: how well food grows — the economic foundation.
    fn compute_fertility(&mut self) {
        let _size = self.size;
        for i in 0..self.biome.len() {
            let f = match self.biome[i] {
                b if b == Biome::Grassland as u8 => 0.75,
                b if b == Biome::Forest as u8 => 0.65,
                b if b == Biome::Jungle as u8 => 0.55,
                b if b == Biome::Savanna as u8 => 0.5,
                b if b == Biome::Wetland as u8 => 0.85,
                b if b == Biome::Beach as u8 => 0.35,
                b if b == Biome::Taiga as u8 => 0.3,
                b if b == Biome::Tundra as u8 => 0.12,
                b if b == Biome::Desert as u8 => 0.08,
                b if b == Biome::Badlands as u8 => 0.15,
                b if b == Biome::Mountain as u8 => 0.1,
                b if b == Biome::SnowPeak as u8 => 0.02,
                b if b == Biome::Volcanic as u8 => 0.3,
                _ => 0.0, // water
            };
            let bonus = if self.river[i] { 0.15 } else { 0.0 };
            self.fertility[i] = clamp(f + bonus, 0.0, 1.0);
            self.forage[i] = self.fertility[i] * 0.9;
        }
    }

    /// Passable land for walking agents (boats come with Navigation tech).
    #[inline]
    pub fn land(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.size as i32 || y >= self.size as i32 {
            return false;
        }
        let h = self.height[idx(x as u32, y as u32, self.size)];
        h >= 0.42
    }

    /// Movement cost multiplier: high mountains are slow, rivers slow a bit.
    #[inline]
    pub fn move_cost(&self, x: u32, y: u32) -> f32 {
        let i = idx(x, y, self.size);
        match self.biome[i] {
            b if b == Biome::SnowPeak as u8 => 3.5,
            b if b == Biome::Mountain as u8 => 2.6,
            b if b == Biome::Jungle as u8 => 1.8,
            b if b == Biome::Wetland as u8 => 1.7,
            b if b == Biome::Taiga as u8 => 1.5,
            b if b == Biome::Forest as u8 => 1.3,
            _ => 1.0,
        }
    }

    /// Slow climate drift — eras of warming/cooling change biome fertility.
    pub fn update_climate(&mut self) {
        // random-walk trend with occasional flips (volcanic winters etc.)
        if self.rng.chance(0.004) {
            self.climate_trend = self.rng.range(-0.00003, 0.00003);
        }
        self.climate_shift = clamp(self.climate_shift + self.climate_trend, -0.12, 0.12);
    }

    /// Seasonal regrowth of forage.
    pub fn regrow(&mut self, tick: u32) {
        if tick % 16 != 0 {
            return;
        }
        let shift = self.climate_shift;
        for i in 0..self.forage.len() {
            let f = (self.fertility[i] + shift * 0.5).clamp(0.0, 1.0);
            self.forage[i] = (self.forage[i] + f * 0.12).min(f);
        }
    }

    /// Sample fertility with bilinear smoothing at agent positions.
    pub fn fertility_at(&self, x: f32, y: f32) -> f32 {
        let s = self.size as f32;
        let x = clamp(x, 0.0, s - 1.001);
        let y = clamp(y, 0.0, s - 1.001);
        let x0 = x.floor() as u32;
        let y0 = y.floor() as u32;
        let tx = x - x0 as f32;
        let ty = y - y0 as f32;
        let i00 = idx(x0, y0, self.size);
        let i10 = idx((x0 + 1).min(self.size - 1), y0, self.size);
        let i01 = idx(x0, (y0 + 1).min(self.size - 1), self.size);
        let i11 = idx((x0 + 1).min(self.size - 1), (y0 + 1).min(self.size - 1), self.size);
        lerp(
            lerp(self.fertility[i00], self.fertility[i10], tx),
            lerp(self.fertility[i01], self.fertility[i11], tx),
            ty,
        )
    }

    pub fn forage_at(&mut self, x: f32, y: f32, amount: f32) -> f32 {
        let xi = clamp(x, 0.0, self.size as f32 - 1.0) as u32;
        let yi = clamp(y, 0.0, self.size as f32 - 1.0) as u32;
        let i = idx(xi, yi, self.size);
        let got = self.forage[i].min(amount);
        self.forage[i] -= got;
        got
    }

    /// Find a good settlement site: fertile, near water, not too high,
    /// at least `min_dist` away from existing points.
    pub fn find_fertile_site(
        &self,
        occupied: &[(f32, f32)],
        min_dist: f32,
        rng: &mut Rng,
    ) -> Option<(f32, f32)> {
        let mut best: Option<(f32, f32)> = None;
        let mut best_score = -1.0f32;
        for _ in 0..400 {
            let x = rng.range(6.0, self.size as f32 - 6.0);
            let y = rng.range(6.0, self.size as f32 - 6.0);
            let xi = x as u32;
            let yi = y as u32;
            let i = idx(xi, yi, self.size);
            if self.height[i] < 0.44 || self.height[i] > 0.78 {
                continue;
            }
            let b = self.biome[i];
            if b == Biome::Volcanic as u8 {
                continue;
            }
            // near water bonus (river or coast)
            let near_water = self.river[i]
                || (xi > 0 && self.height[i - 1] < 0.42)
                || (yi > 0 && self.height[i - self.size as usize] < 0.42)
                || (xi + 1 < self.size && self.height[i + 1] < 0.42)
                || (yi + 1 < self.size && self.height[i + self.size as usize] < 0.42);
            let mut score = self.fertility[i] * 1.2 + if near_water { 0.25 } else { -0.3 };
            if self.ore[i] > 0.5 {
                score += 0.1;
            }
            // distance to existing settlements
            let mut dmin = f32::MAX;
            for (ox, oy) in occupied {
                let d = (*ox - x) * (*ox - x) + (*oy - y) * (*oy - y);
                if d < dmin {
                    dmin = d;
                }
            }
            if dmin < min_dist * min_dist {
                continue;
            }
            score += rng.f01() * 0.3;
            if score > best_score {
                best_score = score;
                best = Some((x, y));
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_land_and_water() {
        let w = World::generate(42);
        assert_eq!(w.height.len(), (WORLD_SIZE * WORLD_SIZE) as usize);
        let land = w.height.iter().filter(|h| **h >= 0.42).count();
        let water = w.height.len() - land;
        assert!(land > 1000, "too little land: {land}");
        assert!(water > 1000, "too little water: {water}");
        // fertility only on land
        for i in 0..w.height.len() {
            if w.height[i] < 0.42 {
                assert_eq!(w.fertility[i], 0.0);
            } else {
                assert!(w.fertility[i] > 0.0);
            }
        }
    }

    #[test]
    fn finds_settlement_sites() {
        let w = World::generate(7);
        let mut rng = Rng::new(3);
        let mut pts = Vec::new();
        for _ in 0..30 {
            if let Some(p) = w.find_fertile_site(&pts, 12.0, &mut rng) {
                pts.push(p);
            }
        }
        assert!(pts.len() >= 15, "only {} sites", pts.len());
    }

    #[test]
    fn deterministic() {
        let a = World::generate(99);
        let b = World::generate(99);
        assert_eq!(a.height, b.height);
        assert_eq!(a.biome, b.biome);
        assert_eq!(a.river, b.river);
    }
}
