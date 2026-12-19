//! The Agent struct: needs, traits, EXP3 bandit, and the action machinery.

use crate::context::SocietyCtx;
use nx_core::math::clamp;
use nx_core::rng::Rng;
use nx_core::spatial::SpatialHash;
use nx_neural::Exp3;
use nx_world::World;

/// f32 fields exported to the renderer per agent (docs/ABI.md).
pub const AGENT_STRIDE: usize = 16;

// Field indices into the exported stride.
pub const A_X: usize = 0;
pub const A_Y: usize = 1;
pub const A_VX: usize = 2;
pub const A_VY: usize = 3;
pub const A_AGE: usize = 4;
pub const A_ENERGY: usize = 5;
pub const A_CIV: usize = 6;
pub const A_ROLE: usize = 7;
pub const A_ACTION: usize = 8;
pub const A_TX: usize = 9;
pub const A_TY: usize = 10;
pub const A_HOME: usize = 11;
pub const A_SEX: usize = 12;
pub const A_SPEED: usize = 13;
pub const A_ENTROPY: usize = 14;
pub const A_HEALTH: usize = 15;

/// Action arms of the individual EXP3 bandit.
pub const ACTIONS: usize = 8;
pub const ACTION_LABELS: [&str; ACTIONS] = [
    "rest", "forage", "farm", "work", "trade", "fight", "study", "migrate",
];

// Role ids (society assigns quotas by strategy).
pub const ROLE_CHILD: u8 = 0;
pub const ROLE_FORAGER: u8 = 1;
pub const ROLE_FARMER: u8 = 2;
pub const ROLE_WORKER: u8 = 3;
pub const ROLE_TRADER: u8 = 4;
pub const ROLE_SOLDIER: u8 = 5;
pub const ROLE_SCHOLAR: u8 = 6;
pub const ROLE_ELDER: u8 = 7;

pub struct Agent {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub age: f32,
    pub energy: f32,
    pub health: f32,
    pub civ: i16,
    pub home: i16, // settlement id
    pub role: u8,
    pub sex: u8,
    pub action: u8,
    pub bandit: Exp3,
    /// traits in [0,1]
    pub speed_trait: f32,
    pub hardiness: f32,
    pub curiosity: f32,
    /// lifespan in ticks
    pub lifespan: f32,
    /// target of current movement
    pub tx: f32,
    pub ty: f32,
    pub has_target: bool,
    /// true when arrived at target and action can execute
    pub on_target: bool,
    /// last gathered/produced amounts (aggregated by society)
    pub food_gain: f32,
    pub goods_gain: f32,
    pub research_gain: f32,
    pub trade_gain: f32,
    pub damage_dealt: f32,
    /// carried action progress
    pub action_progress: f32,
}

impl Agent {
    pub fn new(id: u32, rng: &mut Rng, x: f32, y: f32, civ: i16, home: i16) -> Self {
        Agent {
            id,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            age: rng.range(0.0, 40.0),
            energy: 0.85,
            health: 1.0,
            civ,
            home,
            role: ROLE_CHILD,
            sex: if rng.chance(0.5) { 1 } else { 0 },
            action: 0,
            bandit: Exp3::new(ACTIONS, 0.12),
            speed_trait: 0.5,
            hardiness: 0.5,
            curiosity: 0.5,
            lifespan: 0.0,
            tx: x,
            ty: y,
            has_target: false,
            on_target: false,
            food_gain: 0.0,
            goods_gain: 0.0,
            research_gain: 0.0,
            trade_gain: 0.0,
            damage_dealt: 0.0,
            action_progress: 0.0,
        }
        .init_life(rng)
    }

    fn init_life(mut self, rng: &mut Rng) -> Self {
        self.speed_trait = clamp(0.5 + rng.normal() * 0.16, 0.05, 1.0);
        self.hardiness = clamp(0.5 + rng.normal() * 0.16, 0.05, 1.0);
        self.curiosity = clamp(0.5 + rng.normal() * 0.16, 0.05, 1.0);
        self.lifespan = rng.range(1800.0, 2600.0) * (0.8 + self.hardiness * 0.4);
        self
    }

    /// Child of two parents: traits + bandit weights inherited with mutation.
    pub fn born(
        id: u32,
        rng: &mut Rng,
        x: f32,
        y: f32,
        civ: i16,
        home: i16,
        pa: &Agent,
        pb: &Agent,
    ) -> Self {
        let mut a = Agent::new(id, rng, x, y, civ, home);
        a.age = 0.0;
        a.speed_trait = clamp(pa.speed_trait * 0.5 + pb.speed_trait * 0.5 + rng.normal() * 0.1, 0.05, 1.0);
        a.hardiness = clamp(pa.hardiness * 0.5 + pb.hardiness * 0.5 + rng.normal() * 0.1, 0.05, 1.0);
        a.curiosity = clamp(pa.curiosity * 0.5 + pb.curiosity * 0.5 + rng.normal() * 0.1, 0.05, 1.0);
        a.lifespan = rng.range(1800.0, 2600.0) * (0.8 + a.hardiness * 0.4);
        // Inherit averaged bandit weights (behavioral tradition) + mutation.
        for w in 0..ACTIONS {
            let avg = pa.bandit.probs()[w] + pb.bandit.probs()[w];
            a.bandit.reward(w, clamp(avg * 1.5 + rng.normal() * 0.08, 0.0, 1.0));
        }
        a
    }

    pub fn is_adult(&self) -> bool {
        self.age > 180.0
    }

    /// Advance one tick. Returns false if the agent dies this tick.
    pub fn update(
        &mut self,
        rng: &mut Rng,
        world: &mut World,
        _hash: &SpatialHash,
        ctx: &mut SocietyCtx,
        tick: u32,
    ) -> bool {
        self.age += 1.0;

        // --- life support ---
        let activity = if self.action == 0 { 0.5 } else { 1.0 };
        self.energy -= (0.0008 + 0.0006 * activity) / (0.7 + self.hardiness * 0.6);
        // eat from home settlement stores if hungry (society provides)
        if self.energy < 0.6 {
            let eaten = ctx.consume_food(self.home, 0.03);
            self.energy = (self.energy + eaten * 1.8).min(1.0);
        }
        if self.energy <= 0.0 {
            return false; // starvation
        }
        if self.age > self.lifespan {
            return false; // old age
        }
        if self.health <= 0.0 {
            return false; // wounds / plague
        }
        self.health = (self.health + 0.002).min(1.0);

        // children stay near home and don't act
        if !self.is_adult() {
            self.wander_home(rng, ctx);
            self.move_step(world, 0.7);
            return true;
        }

        // --- choose (or continue) an action ---
        // Reconsider every ~60 ticks, or when the current target is reached,
        // or when starved. This is the bandit's decision point.
        // Survival instinct: a starving person forages by biology, not by
        // learned preference — the bandit still owns all non-starving choice.
        let starving = self.energy < 0.35;
        if !starving
            && (tick % 60 == self.id % 60
                || !self.has_target
                || (self.on_target && self.action_progress >= 1.0))
        {
            let a = self.bandit.choose(rng);
            self.action = a as u8;
            self.action_progress = 0.0;
            self.plan_action(a, rng, world, _hash, ctx);
        } else if starving && (self.action != 1 || !self.has_target) {
            self.action = 1;
            self.action_progress = 0.0;
            self.plan_action(1, rng, world, _hash, ctx);
        }

        // --- execute ---
        if self.has_target {
            self.on_target = self.move_step(world, 1.0) < 1.4;
        } else {
            self.on_target = true;
        }
        if self.on_target && self.action_progress < 1.0 {
            let reward = self.perform_action(rng, world, _hash, ctx);
            if let Some(r) = reward {
                // Real online learning: observed reward updates the strategy.
                self.bandit.reward(self.action as usize, r);
                self.action_progress = 1.0;
            }
        }
        true
    }

    /// Set the movement target for the chosen action.
    fn plan_action(
        &mut self,
        a: usize,
        rng: &mut Rng,
        world: &World,
        _hash: &SpatialHash,
        ctx: &mut SocietyCtx,
    ) {
        self.has_target = false;
        self.action_progress = 0.0;
        match a {
            0 => {} // rest in place
            1 => {
                // forage: nearest remembered fertile patch — sample gradient
                let dir = self.survey_fertility_dir(rng, world);
                let dist = rng.range(4.0, 12.0);
                self.set_target(self.x + dir.0 * dist, self.y + dir.1 * dist, world);
            }
            2 => {
                // farm: settlement fields
                if let Some((sx, sy)) = ctx.settlement_pos(self.home) {
                    self.set_target(
                        sx + rng.range(-3.0, 3.0),
                        sy + rng.range(-3.0, 3.0),
                        world,
                    );
                }
            }
            3 => {
                // work: at settlement
                if let Some((sx, sy)) = ctx.settlement_pos(self.home) {
                    self.set_target(
                        sx + rng.range(-2.0, 2.0),
                        sy + rng.range(-2.0, 2.0),
                        world,
                    );
                }
            }
            4 => {
                // trade: toward linked partner settlement
                if let Some((tx, ty)) = ctx.trade_target(self.home) {
                    self.set_target(tx, ty, world);
                } else if let Some((sx, sy)) = ctx.settlement_pos(self.home) {
                    self.set_target(sx, sy, world);
                }
            }
            5 => {
                // fight: toward the civ's war front
                if let Some((fx, fy)) = ctx.war_front(self.civ, self.id) {
                    self.set_target(
                        fx + rng.range(-4.0, 4.0),
                        fy + rng.range(-4.0, 4.0),
                        world,
                    );
                }
            }
            6 => {
                // study: at home settlement (libraries etc.)
                if let Some((sx, sy)) = ctx.settlement_pos(self.home) {
                    self.set_target(sx, sy, world);
                }
            }
            7 => {
                // migrate: frontier direction provided by society expansion
                if let Some((mx, my)) = ctx.migration_target(self.civ) {
                    let d = rng.range(6.0, 14.0);
                    let len = ((mx - self.x).powi(2) + (my - self.y).powi(2)).sqrt().max(1.0);
                    self.set_target(
                        self.x + (mx - self.x) / len * d,
                        self.y + (my - self.y) / len * d,
                        world,
                    );
                }
            }
            _ => {}
        }
        
    }

    /// Execute the arrived action; returns Some(reward) when complete.
    fn perform_action(
        &mut self,
        rng: &mut Rng,
        world: &mut World,
        _hash: &SpatialHash,
        ctx: &mut SocietyCtx,
    ) -> Option<f32> {
        let tech = ctx.tech_of(self.civ);
        let _progress = 0.34; // base work rate per tick
        match self.action {
            0 => {
                // rest: recover
                self.energy = (self.energy + 0.03).min(1.0);
                self.health = (self.health + 0.004).min(1.0);
                Some(0.4 + self.energy * 0.2)
            }
            1 => {
                // forage: deplete the tile, gain food
                let yield_mult = 0.5 + tech.agri * 0.1;
                let got = world.forage_at(self.x, self.y, 0.14 * yield_mult);
                let delivered = ctx.deposit_food(self.home, got);
                self.food_gain += delivered;
                // wandering further if tile is depleted keeps foragers moving
                if got < 0.01 {
                    let dir = self.survey_fertility_dir(rng, world);
                    self.set_target(
                        self.x + dir.0 * 8.0,
                        self.y + dir.1 * 8.0,
                        world,
                    );
                }
                Some(clamp(0.2 + delivered * 8.0, 0.0, 1.0))
            }
            2 => {
                // farm: yields scale with tech + fertility
                let f = world.fertility_at(self.x, self.y);
                let produced = 0.028 * f * (0.55 + tech.agri * 0.13);
                let delivered = ctx.deposit_food(self.home, produced);
                self.food_gain += delivered;
                self.action_progress += 0.5;
                Some(clamp(0.25 + delivered * 9.0, 0.0, 1.0))
            }
            3 => {
                // work: goods production (needs tool tech for efficiency)
                let produced = 0.02 * (0.5 + tech.tools * 0.12);
                let g = ctx.deposit_goods(self.home, produced);
                self.goods_gain += g;
                Some(clamp(0.2 + g * 9.0, 0.0, 1.0))
            }
            4 => {
                // trade: wealth by arriving at partner market
                let gained = 0.02 + tech.trade_routes * 0.006;
                let g = ctx.deposit_trade(self.home, gained);
                self.trade_gain += g;
                Some(clamp(0.25 + g * 7.0, 0.0, 1.0))
            }
            5 => {
                // fight: seek nearest enemy in view; queue combat damage
                let enemy = ctx.nearest_enemy(self.x, self.y, self.civ, 12.0);
                if let Some(enemy_id) = enemy {
                    let mine = 0.05 + tech.military * 0.012 * self.health;
                    let took = ctx.deal_combat(enemy_id, self.id, mine);
                    self.damage_dealt += took;
                    Some(clamp(0.35 + took * 8.0 - 0.1, 0.0, 1.0))
                } else {
                    Some(0.15) // nothing to fight here
                }
            }
            6 => {
                // study: research points for the civ
                let r = 0.008 * (1.0 + tech.writing * 0.15);
                let g = ctx.deposit_research(self.civ, r);
                self.research_gain += g;
                Some(clamp(0.25 + g * 30.0, 0.0, 1.0))
            }
            7 => {
                // migrate: progress toward frontier (founding handled by society)
                let fertility_there = world.fertility_at(self.tx, self.ty);
                if world.land(self.tx as i32, self.ty as i32) {
                    Some(clamp(0.25 + fertility_there * 0.6, 0.0, 1.0))
                } else {
                    Some(0.1)
                }
            }
            _ => Some(0.3),
        }
    }

    /// Sample the local fertility gradient (agents "know" nearby terrain).
    fn survey_fertility_dir(&self, rng: &mut Rng, world: &World) -> (f32, f32) {
        let angles = [0.0f32, 0.785, 1.571, 2.356, 3.142, 3.927, 4.712, 5.498];
        let mut best_v = world.fertility_at(self.x, self.y);
        let mut best_a = angles[rng.below(angles.len() as u32) as usize];
        for &a in angles.iter() {
            let px = (self.x + a.cos() * 7.0).clamp(0.0, world.size as f32 - 1.0);
            let py = (self.y + a.sin() * 7.0).clamp(0.0, world.size as f32 - 1.0);
            let v = world.fertility_at(px, py);
            if v > best_v {
                best_v = v;
                best_a = a;
            }
        }
        (best_a.cos(), best_a.sin())
    }

    fn set_target(&mut self, x: f32, y: f32, world: &World) {
        let s = world.size as f32 - 1.5;
        self.tx = x.clamp(1.5, s);
        self.ty = y.clamp(1.5, s);
        self.has_target = true;
        self.on_target = false;
    }

    /// Move toward target honoring terrain cost. Returns remaining distance.
    fn move_step(&mut self, world: &World, effort: f32) -> f32 {
        let dx = self.tx - self.x;
        let dy = self.ty - self.y;
        let d = (dx * dx + dy * dy).sqrt();
        if d < 0.8 {
            return d;
        }
        let tile = world.move_cost(
            self.x.clamp(0.0, world.size as f32 - 1.0) as u32,
            self.y.clamp(0.0, world.size as f32 - 1.0) as u32,
        );
        let step = (0.22 + self.speed_trait * 0.3) * effort / tile;
        let step = step.min(d);
        let nx = self.x + dx / d * step;
        let ny = self.y + dy / d * step;
        // stay on land
        if world.land(nx as i32, ny as i32) {
            self.vx = (nx - self.x) / 0.016;
            self.vy = (ny - self.y) / 0.016;
            self.x = nx;
            self.y = ny;
        } else {
            // slide along the coast
            if world.land(nx as i32, self.y as i32) {
                self.x = nx;
            } else if world.land(self.x as i32, ny as i32) {
                self.y = ny;
            } else {
                self.has_target = false;
            }
        }
        d
    }

    fn wander_home(&mut self, rng: &mut Rng, ctx: &SocietyCtx) {
        if let Some((sx, sy)) = ctx.settlement_pos(self.home) {
            if (self.x - sx).abs() + (self.y - sy).abs() > 6.0 {
                self.tx = sx;
                self.ty = sy;
                self.has_target = true;
            } else if rng.chance(0.3) {
                let a = rng.range(0.0, 6.2832);
                self.tx = (sx + a.cos() * 3.0).max(1.0);
                self.ty = (sy + a.sin() * 3.0).max(1.0);
                self.has_target = true;
            }
        }
    }

    /// Write into the f32 render buffer.
    pub fn write(&self, out: &mut [f32], base: usize) {
        out[base + A_X] = self.x;
        out[base + A_Y] = self.y;
        out[base + A_VX] = self.vx;
        out[base + A_VY] = self.vy;
        out[base + A_AGE] = self.age;
        out[base + A_ENERGY] = self.energy;
        out[base + A_CIV] = self.civ as f32;
        out[base + A_ROLE] = self.role as f32;
        out[base + A_ACTION] = self.action as f32;
        out[base + A_TX] = self.tx;
        out[base + A_TY] = self.ty;
        out[base + A_HOME] = self.home as f32;
        out[base + A_SEX] = self.sex as f32;
        out[base + A_SPEED] = self.speed_trait;
        out[base + A_ENTROPY] = self.bandit.entropy();
        out[base + A_HEALTH] = self.health;
    }
}
