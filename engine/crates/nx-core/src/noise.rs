//! Hash-based value noise + fractal Brownian motion (fBm).
//!
//! Terrain, moisture, ore veins and cultural noise fields are all derived
//! from these two primitives. Integer hashing keeps generation fully
//! deterministic across platforms (no libm float quirks in hash space).

use crate::math::{fade, lerp};

/// 2D integer hash to [0,1). Uses splitmix-style avalanche on mixed lanes.
#[inline]
pub fn hash01(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32 as u64).wrapping_mul(0x8529_7A4D)
        ^ (y as u32 as u64).wrapping_mul(0x68E3_1DA4)
        ^ ((seed as u64) << 32).wrapping_mul(0xC2B2_9B3D);
    h = h.wrapping_add(0x9E37_79B9_7F4A_7C15);
    // finalize (murmur3 tail mix)
    h ^= h >> 33;
    h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    h ^= h >> 33;
    h = h.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    h ^= h >> 33;
    (h >> 40) as f32 * (1.0 / (1u32 << 24) as f32)
}

/// Smoothed 2D value noise in [0,1].
pub fn value_noise2d(x: f32, y: f32, seed: u32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let tx = fade(x - xi as f32);
    let ty = fade(y - yi as f32);
    let a = hash01(xi, yi, seed);
    let b = hash01(xi + 1, yi, seed);
    let c = hash01(xi, yi + 1, seed);
    let d = hash01(xi + 1, yi + 1, seed);
    lerp(lerp(a, b, tx), lerp(c, d, tx), ty)
}

/// Fractal Brownian motion over value noise; result in roughly [0,1].
pub fn fbm(x: f32, y: f32, seed: u32, octaves: u32, lacunarity: f32, gain: f32) -> f32 {
    let mut freq = 1.0f32;
    let mut amp = 1.0f32;
    let mut sum = 0.0f32;
    let mut norm = 0.0f32;
    for o in 0..octaves {
        // Decorrelate octave lattices by offsetting coordinates + seed.
        let s = seed.wrapping_add(o.wrapping_mul(1013_904_223));
        sum += amp * value_noise2d(x * freq + 31.41 * o as f32, y * freq - 17.7 * o as f32, s);
        norm += amp;
        freq *= lacunarity;
        amp *= gain;
    }
    if norm > 0.0 {
        sum / norm
    } else {
        0.0
    }
}

/// Ridged fBm — sharp mountain ridges for ore veins / ruggedness.
pub fn ridged(x: f32, y: f32, seed: u32, octaves: u32) -> f32 {
    let v = fbm(x, y, seed, octaves, 2.1, 0.5);
    1.0 - (v * 2.0 - 1.0).abs() // peaks where fbm crosses 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_bounded_and_deterministic() {
        let a = fbm(3.7, -2.1, 99, 5, 2.0, 0.5);
        let b = fbm(3.7, -2.1, 99, 5, 2.0, 0.5);
        assert_eq!(a, b);
        assert!((0.0..=1.0).contains(&a));
    }

    #[test]
    fn hash_is_uniform_ish() {
        let mut max = 0.0f32;
        let mut min = 1.0f32;
        for i in 0..1000 {
            let v = hash01(i, i * 7, 5);
            max = max.max(v);
            min = min.min(v);
        }
        assert!(min < 0.01 && max > 0.99, "hash range too narrow: {min}..{max}");
    }
}
