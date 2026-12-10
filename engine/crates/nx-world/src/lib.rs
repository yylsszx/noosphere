//! nx-world: procedural terrain, biomes, climate and resources.
//!
//! The physical stage on which civilization emerges. Deterministic from a
//! seed; the biome palette and layering philosophy follow The Human Box's
//! earthy pixel-map aesthetic.

pub mod world;

pub use world::{Biome, World, WORLD_SIZE};
