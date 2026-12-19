//! nx-society: the layer where individuals become a civilization.
//!
//! Settlements hold granaries and grow from villages to cities; civilizations
//! emerge from settlement clusters, develop culture, research technology
//! along a branching tree, trade, found religions, wage wars, sign treaties
//! — and *decide* their grand strategy through a real policy-gradient
//! reinforcement learner (nx-neural). Collapse and splintering are real
//! failure modes: famine plus war exhaustion plus low cohesion can end a
//! civilization, or a distant colony can break away into a new one.

pub mod culture;
pub mod civ;
pub mod economy;
pub mod names;
pub mod settlement;
pub mod tech;

pub use civ::Civ;
pub use settlement::Settlement;

use nx_core::rng::Rng;
use nx_core::JsonWriter;
use nx_world::World;
use crate::settlement::SettlementKind;

/// Total settlements across the world (hard cap for stability).
pub const MAX_SETTLEMENTS: usize = 160;

/// The whole society system. `update` runs every 4 ticks.
pub struct Society {
    pub civs: Vec<Civ>,
    pub settlements: Vec<Settlement>,
    /// Diplomacy matrix index: a->b, row major by civ ids.
    pub relations: Vec<Relation>,
    pub next_agent_id: u32,
    /// Founding intents queued by expansion, resolved by the engine with
    /// world data: (civ_id, parent_settlement_id).
    pub pending_foundings: Vec<(i16, i16)>,
}

/// Pairwise relation state between civilizations.
#[derive(Clone, Copy, Debug)]
pub struct Relation {
    /// 0 = war, 1 = hostile peace, 2 = neutral, 3 = friendly, 4 = allied.
    pub state: u8,
    /// Trust in [-1, 1]; decays with friction, grows with trade.
    pub trust: f32,
    pub war_exhaustion: f32,
    pub advance: f32,
    pub war_started: u64,
}

impl Relation {
    pub fn new() -> Self {
        Relation {
            state: 2,
            trust: 0.0,
            war_exhaustion: 0.0,
            advance: 0.0,
            war_started: 0,
        }
    }
}

impl Society {
    pub fn new() -> Self {
        Society {
            civs: Vec::new(),
            settlements: Vec::new(),
            relations: Vec::new(),
            next_agent_id: 0,
            pending_foundings: Vec::new(),
        }
    }

    pub fn alloc_agent_id(&mut self) -> u32 {
        let id = self.next_agent_id;
        self.next_agent_id += 1;
        id
    }

    /// Diplomacy lookup (symmetric).
    pub fn relation(&self, a: i16, b: i16) -> &Relation {
        let n = self.civs.len();
        let (a, b) = (a as usize, b as usize);
        let i = if a < b { a * n + b } else { b * n + a };
        &self.relations[i.min(self.relations.len() - 1)]
    }

    pub fn relation_mut(&mut self, a: i16, b: i16) -> &mut Relation {
        let n = self.civs.len();
        let (a, b) = (a as usize, b as usize);
        let i = if a < b { a * n + b } else { b * n + a };
        let len = self.relations.len();
        &mut self.relations[i.min(len - 1)]
    }

    /// Add a relation row for a new civ.
    pub fn expand_relations(&mut self) {
        let n = self.civs.len();
        let previous = std::mem::take(&mut self.relations);
        let width = previous.len().isqrt();
        self.relations.resize(n * n, Relation {
            state: 2, trust: 0.0, war_exhaustion: 0.0, advance: 0.0, war_started: 0,
        });
        for row in 0..width {
            self.relations[row * n..row * n + width]
                .copy_from_slice(&previous[row * width..(row + 1) * width]);
        }
    }

    /// Seed the world with founding civilizations: bands settling at fertile
    /// sites, each with a distinct initial culture.
    pub fn seed_civilizations(
        &mut self,
        world: &World,
        rng: &mut Rng,
        count: usize,
        tick: u64,
    ) -> Vec<(f32, f32, i16)> {
        let mut founders: Vec<(f32, f32, i16)> = Vec::new();
        let mut sites: Vec<(f32, f32)> = Vec::new();
        for _c in 0..count {
            let Some((x, y)) = world.find_fertile_site(&sites, 34.0, rng) else {
                continue;
            };
            sites.push((x, y));
            let civ_id = self.civs.len() as i16;
            let mut civ = Civ::new(civ_id, rng, x, y);
            civ.founded_tick = tick;
            self.civs.push(civ);
            self.expand_relations();
            let set_id = self.settlements.len() as i16;
            self.settlements.push(Settlement::new(
                set_id, civ_id, x, y, rng,
            ));
            self.civs[civ_id as usize].capital = Some(set_id);
            founders.push((x, y, civ_id));
        }
        founders
    }

    /// Write the settlement flat buffer for the renderer (10 floats each):
    /// x, y, pop, food, wealth, tech, capital, civ, trade, danger
    pub fn write_settlements(&self, out: &mut Vec<f32>) {
        out.clear();
        for s in &self.settlements {
            if !s.alive {
                continue;
            }
            let civ = &self.civs[s.civ as usize];
            out.extend_from_slice(&[
                s.x,
                s.y,
                s.pop,
                s.food_store,
                s.wealth,
                civ.tech.avg_level(),
                if s.kind == SettlementKind::Capital { 1.0 } else { 0.0 },
                s.civ as f32,
                s.trade_degree,
                s.danger,
            ]);
        }
    }

    pub fn write_relations_json(&self, out: &mut JsonWriter) {
        out.begin_arr();
        let n = self.civs.len();
        for a in 0..n {
            for b in (a + 1)..n {
                let r = self.relation(a as i16, b as i16);
                out.begin_obj();
                out.key_int("a", a as i64);
                out.key_int("b", b as i64);
                out.key_int("state", r.state as i64);
                out.key_num("trust", r.trust as f64);
                out.key_num("warExhaustion", r.war_exhaustion as f64);
                out.end_obj();
            }
        }
        out.end_arr();
    }
}
