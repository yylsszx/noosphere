//! nx-agents: the individual humans of the emergence engine.
//!
//! Each person is an autonomous decision-maker carrying a REAL online learner
//! (EXP3 bandit, see nx-neural). Nothing about an agent's behavior is scripted:
//! which action to take is sampled from the bandit's mixed strategy, and the
//! reward the world actually returns updates those weights. Traits and bandit
//! priors are inherited from parents with mutation, so populations adapt
//! across generations — evolution *and* learning, both real.
//!
//! The update loop is data-oriented: the engine passes world + a society
//! context each tick; this crate never owns global state.

pub mod agent;
pub mod context;

pub use agent::{Agent, AGENT_STRIDE};
pub use context::SocietyCtx;

use nx_core::rng::Rng;
use nx_core::spatial::SpatialHash;
use nx_world::World;

/// One simulation tick over every living agent.
pub fn update(
    agents: &mut Vec<agent::Agent>,
    rng: &mut Rng,
    world: &mut World,
    hash: &SpatialHash,
    ctx: &mut context::SocietyCtx,
    tick: u32,
) {
    // Draining-then-rebuilding avoids borrow fights; deaths are removed.
    let mut i = 0;
    while i < agents.len() {
        let alive = agents[i].update(rng, world, hash, ctx, tick);
        if !alive {
            let last = agents.len() - 1;
            agents.swap(i, last);
            agents.pop();
        } else {
            i += 1;
        }
    }
}
