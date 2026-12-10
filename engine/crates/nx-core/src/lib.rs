//! nx-core: deterministic foundations for the Noosphere emergence engine.
//!
//! Zero external dependencies: everything (RNG, noise, spatial hash, JSON
//! writer, ring buffers) is implemented from first principles so the whole
//! engine compiles to a tiny, auditable `wasm32-unknown-unknown` module with
//! a flat C ABI. Determinism is a research guarantee: same seed => same
//! history, forever.

pub mod events;
pub mod json;
pub mod math;
pub mod noise;
pub mod ring;
pub mod rng;
pub mod spatial;

pub use json::JsonWriter;
pub use ring::{ReplayRing, RingF32};

/// Engine ABI version. Bump when the exported buffer layout changes.
pub const ABI_VERSION: u32 = 1;
