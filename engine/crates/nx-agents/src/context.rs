//! SocietyCtx: the interface between agents and the society layer.
//!
//! Agents need to eat from granaries, deposit production, trade, fight and
//! migrate. All of those touch settlements/civilizations, which live in a
//! crate that depends on this one — so the engine fills a `SocietyCtx` with
//! slices and callbacks each tick and hands it to the agent update. This
//! keeps layering clean (nx-agents stays independent of nx-society) while
//! every interaction is explicit and auditable.
//!
//! Combat goes through a damage QUEUE, not direct mutation: agents target
//! enemies via a read-only snapshot (x, y, civ per agent), and the engine
//! resolves queued damage after the agent loop — no aliasing, deterministic
//! order.

/// Tech-derived modifiers a civilization grants its people.
#[derive(Clone, Copy, Debug, Default)]
pub struct TechCtx {
    pub agri: f32,
    pub tools: f32,
    pub military: f32,
    pub trade_routes: f32,
    pub writing: f32,
}

/// Queued combat event (resolved by the engine after the agent loop).
#[derive(Clone, Copy)]
pub struct Damage {
    pub target_id: u32,
    pub attacker_id: u32,
    pub amount: f32,
}

pub struct SocietyCtx<'a> {
    /// Flat settlement data, 5 floats each: [x, y, food_norm, wealth_norm, alive]
    pub set_pos: &'a [f32],
    /// Trade partner settlement index per settlement (-1 = none)
    pub trade_partner: &'a [i32],
    /// War front position per civ, 2 floats (NaN = no front)
    pub war_fronts: &'a [f32],
    /// Migration beacon per civ, 2 floats (NaN = none)
    pub migration: &'a [f32],
    /// Tech modifiers per civ
    pub tech: &'a [TechCtx],
    /// Read-only position snapshot: [x, y, civ, is_adult] per agent.
    pub snap: &'a [f32],
    // --- engine callbacks over mutable society state ---
    pub consume_food_fn: &'a mut dyn FnMut(i16, f32) -> f32,
    pub deposit_food_fn: &'a mut dyn FnMut(i16, f32) -> f32,
    pub deposit_goods_fn: &'a mut dyn FnMut(i16, f32) -> f32,
    pub deposit_trade_fn: &'a mut dyn FnMut(i16, f32) -> f32,
    pub deposit_research_fn: &'a mut dyn FnMut(i16, f32) -> f32,
    /// Queue damage against an enemy agent; returns the amount applied.
    pub combat_fn: &'a mut dyn FnMut(u32, u32, f32) -> f32,
}

impl<'a> SocietyCtx<'a> {
    pub fn settlement_pos(&self, id: i16) -> Option<(f32, f32)> {
        let i = id as usize;
        if id < 0 || i * 5 + 4 >= self.set_pos.len() {
            return None;
        }
        if self.set_pos[i * 5 + 4] < 0.5 {
            return None;
        }
        Some((self.set_pos[i * 5], self.set_pos[i * 5 + 1]))
    }

    pub fn trade_target(&self, id: i16) -> Option<(f32, f32)> {
        let i = id as usize;
        if id < 0 || i >= self.trade_partner.len() {
            return None;
        }
        let p = self.trade_partner[i];
        if p < 0 {
            return None;
        }
        self.settlement_pos(p as i16)
    }

    pub fn war_front(&self, civ: i16) -> Option<(f32, f32)> {
        let i = civ as usize;
        if civ < 0 || i * 2 + 1 >= self.war_fronts.len() {
            return None;
        }
        let (x, y) = (self.war_fronts[i * 2], self.war_fronts[i * 2 + 1]);
        if x.is_finite() {
            Some((x, y))
        } else {
            None
        }
    }

    pub fn migration_target(&self, civ: i16) -> Option<(f32, f32)> {
        let i = civ as usize;
        if civ < 0 || i * 2 + 1 >= self.migration.len() {
            return None;
        }
        let (x, y) = (self.migration[i * 2], self.migration[i * 2 + 1]);
        if x.is_finite() {
            Some((x, y))
        } else {
            None
        }
    }

    pub fn tech_of(&self, civ: i16) -> TechCtx {
        let i = civ as usize;
        if civ >= 0 && i < self.tech.len() {
            self.tech[i]
        } else {
            TechCtx::default()
        }
    }

    pub fn consume_food(&mut self, home: i16, amount: f32) -> f32 {
        (self.consume_food_fn)(home, amount)
    }

    pub fn deposit_food(&mut self, home: i16, amount: f32) -> f32 {
        (self.deposit_food_fn)(home, amount)
    }

    pub fn deposit_goods(&mut self, home: i16, amount: f32) -> f32 {
        (self.deposit_goods_fn)(home, amount)
    }

    pub fn deposit_trade(&mut self, home: i16, amount: f32) -> f32 {
        (self.deposit_trade_fn)(home, amount)
    }

    pub fn deposit_research(&mut self, civ: i16, amount: f32) -> f32 {
        (self.deposit_research_fn)(civ, amount)
    }

    /// Queue damage against an enemy agent.
    pub fn deal_combat(&mut self, enemy_id: u32, self_id: u32, damage: f32) -> f32 {
        (self.combat_fn)(enemy_id, self_id, damage)
    }

    /// Nearest enemy agent within `radius` from the position snapshot.
    /// Returns its agent id, or None.
    pub fn nearest_enemy(&self, x: f32, y: f32, civ: i16, radius: f32) -> Option<u32> {
        let r2 = radius * radius;
        let mut best = r2;
        let mut found: Option<u32> = None;
        for j in 0..self.snap.len() / 4 {
            let base = j * 4;
            let other_civ = self.snap[base + 2];
            if other_civ < 0.0 || other_civ as i16 == civ {
                continue;
            }
            let dx = self.snap[base] - x;
            let dy = self.snap[base + 1] - y;
            let d2 = dx * dx + dy * dy;
            if d2 < best {
                best = d2;
                // The snapshot holds per-agent id in slot 3.
                found = Some(self.snap[base + 3] as u32);
            }
        }
        found
    }
}
