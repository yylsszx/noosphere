//! nx-emergence: the macro layer — where history becomes data and the
//! system learns about itself.
//!
//! * `chronicle`: every emergent event, serialized with sequence numbers so
//!   the UI/copilot can fetch incrementally.
//! * `stats`: per-civilization and global metric histories (population,
//!   territory, tech, integration) — the research data substrate.
//! * `meta`: the Noosphere meta-network — a real online regression network
//!   over the WHOLE system's state, forecasting global outcomes.
//! * `stages`: the super-civilization stage machine (planetary integration
//!   index), the project's research narrative: when does a set of warring
//!   tribes become one emergent planetary mind?

pub mod chronicle;
pub mod meta;
pub mod stages;
pub mod stats;

pub use chronicle::Chronicle;
pub use meta::NoosphereMeta;
pub use stages::{Stage, STAGE_LABELS_EN, STAGE_LABELS_ZH};
pub use stats::Stats;
