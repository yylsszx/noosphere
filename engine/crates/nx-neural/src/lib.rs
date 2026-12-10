//! nx-neural: the **real** learning core of the Noosphere engine.
//!
//! This crate is the answer to the requirement "禁止用模拟，要真实，会自主
//! 强化回归学习" — learning here means actual gradient computation, actual
//! backpropagation, actual optimizer state, all auditable from the UI and
//! covered by numerical gradient-check tests (`cargo test -p nx-neural`).
//!
//! The multi-layer civilization neural network stack:
//!   * Layer 0 — per-agent EXP3 bandits (`bandit`): real online regret
//!     minimization over individual actions.
//!   * Layer 1 — per-civilization policy networks (`policy`): REINFORCE
//!     policy-gradient reinforcement learning over civilization strategies.
//!   * Layer 2 — per-civilization world models (`Mlp` + regression): online
//!     regression on *observed* macro-state transitions.
//!   * Layer 3 — the global Noosphere meta-network (`meta`): regression over
//!     the whole system's evolution.

pub mod bandit;
pub mod mlp;
pub mod policy;

pub use bandit::Exp3;
pub use mlp::{Adam, Mlp};
pub use policy::{PolicyNet, POLICY_INPUT_DIM, STRATEGY_LABELS};
