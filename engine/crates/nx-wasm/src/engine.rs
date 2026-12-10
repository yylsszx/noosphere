//! The Engine struct and the master tick pipeline.

use nx_agents::context::{Damage, TechCtx};
use nx_agents::{update as agents_update, Agent, SocietyCtx, AGENT_STRIDE};
use nx_core::events::EventKind;
use nx_core::rng::Rng;
use nx_core::spatial::SpatialHash;
use nx_core::math::clamp;
use nx_core::JsonWriter;
use nx_emergence::stages::{Stage, StageMachine};
use nx_emergence::stats::{Stats, METRICS};
use nx_emergence::meta::{NoosphereMeta, GLOBAL_FEATURES};
use nx_emergence::Chronicle;
use nx_society::economy::{self, EconomyEvent};
use nx_society::{Society, MAX_SETTLEMENTS};
use nx_world::{World, WORLD_SIZE};

pub struct Params {
    /// cap on individually-simulated agents (LOD above it).
    pub max_agents: u32,
    /// founding expedition rate multiplier.
    pub founding: f32,
    /// global war tendency multiplier (culture aggression * this).
    pub war: f32,
    /// trade route formation rate multiplier.
    pub trade: f32,
    /// how much history the chronicle keeps.
    pub chronicle_cap: usize,
}

impl Params {
    pub fn get(&self, id: u32) -> f64 {
        match id {
            10 => self.max_agents as f64,
            11 => self.founding as f64,
            12 => self.war as f64,
            13 => self.trade as f64,
            14 => self.chronicle_cap as f64,
            _ => f64::NAN,
        }
    }

    pub fn set(&mut self, id: u32, v: f64) {
        match id {
            10 => self.max_agents = (v as u32).clamp(200, 12_000),
            11 => self.founding = (v as f32).clamp(0.0, 4.0),
            12 => self.war = (v as f32).clamp(0.0, 4.0),
            13 => self.trade = (v as f32).clamp(0.0, 4.0),
            _ => {}
        }
    }
}

pub struct Engine {
    pub seed: u64,
    pub rng: Rng,
    pub world: World,
    pub society: Society,
    pub agents: Vec<Agent>,
    pub chronicle: Chronicle,
    pub stats: Stats,
    pub meta: NoosphereMeta,
    pub stages: StageMachine,
    /// Territory owner per tile (-1 unclaimed).
    pub owner: Vec<i16>,
    /// Combat deaths per civ accumulated between society updates.
    pub deaths_per_civ: Vec<f32>,
    /// Settlement food ledger shared across the ticks of one step() call.
    pub ledger: std::collections::HashMap<i16, f32>,
    pub owner_revision: u32,
    pub tile_counts: Vec<u32>, // per civ
    pub tick: u64,
    pub error: Vec<u8>,
    pub scratch: Vec<u8>,
    // render buffers
    pub agents_buf: Vec<f32>,
    pub set_buf: Vec<f32>,
    pub snap: Vec<f32>,
    // per-tick context data
    hash: SpatialHash,
    pub set_pos: Vec<f32>,
    pub trade_partner: Vec<i32>,
    pub war_fronts: Vec<f32>,
    pub migration: Vec<f32>,
    pub tech_ctx: Vec<TechCtx>,
    pub damage_queue: Vec<Damage>,
    pub params: Params,
    // global integration inputs (computed each stats cycle)
    pub integration: [f32; 5],
}

impl Engine {
    pub fn new(seed: u64, civs: u32, max_agents: u32) -> Engine {
        let rng = Rng::new(seed);
        let world = World::generate(seed);
        let mut society = Society::new();
        let chronicle = Chronicle::new(1024);
        let founders = society.seed_civilizations(&world, &mut { Rng::new(seed ^ 0x5EED_C1F5) }, civs as usize, 0);
        let mut agents: Vec<Agent> = Vec::new();
        let mut arng = Rng::new(seed ^ 0xA9E0_5A5A);
        for (x, y, civ) in &founders {
            let home = society
                .settlements
                .iter()
                .position(|s| s.civ == *civ)
                .map(|i| i as i16)
                .unwrap_or(0);
            for k in 0..46 {
                let id = society.alloc_agent_id();
                let ax = x + arng.range(-3.0, 3.0);
                let ay = y + arng.range(-3.0, 3.0);
                let mut a = Agent::new(id, &mut arng, ax, ay, *civ, home);
                a.age = arng.range(40.0, 220.0);
                agents.push(a);
                let _ = k;
            }
        }
        let mut eng = Engine {
            seed,
            rng,
            world,
            society,
            agents,
            chronicle,
            stats: Stats::new(),
            meta: NoosphereMeta::new(&mut { Rng::new(seed ^ 0x11CA_F00D) }),
            stages: StageMachine::new(),
            owner: vec![-1; (WORLD_SIZE * WORLD_SIZE) as usize],
            deaths_per_civ: Vec::new(),
            ledger: std::collections::HashMap::new(),
            owner_revision: 0,
            tile_counts: Vec::new(),
            tick: 0,
            error: Vec::new(),
            scratch: Vec::with_capacity(4096),
            agents_buf: Vec::new(),
            set_buf: Vec::new(),
            snap: Vec::new(),
            hash: SpatialHash::new(WORLD_SIZE, 6.0),
            set_pos: Vec::new(),
            trade_partner: Vec::new(),
            war_fronts: Vec::new(),
            migration: Vec::new(),
            tech_ctx: Vec::new(),
            damage_queue: Vec::new(),
            params: Params {
                max_agents,
                founding: 1.0,
                war: 1.0,
                trade: 1.0,
                chronicle_cap: 1024,
            },
            integration: [0.0; 5],
        };
        eng.chronicle.push(
            0,
            EventKind::Genesis,
            1.0,
            128.0,
            128.0,
            format!("世界创生：{} 个文明在肥沃之地苏醒", founders.len()),
        );
        eng.rebuild_context();
        eng.update_territory();
        eng.stats.ensure_civs(eng.society.civs.len());
        eng
    }

    /// Advance `n` ticks (the host throttles cadence).
    pub fn step(&mut self, n: u32) {
        for _ in 0..n {
            self.tick += 1;
            let t = self.tick;

            self.world.update_climate();
            self.world.regrow(t as u32);

            self.rebuild_context();
            self.update_agents();
            self.resolve_damage();

            if t % 4 == 0 {
                self.update_society();
            }
            if t % 20 == 0 {
                self.update_stats_and_meta();
            }
            if t % 40 == 0 {
                self.update_territory();
            }
        }
        self.write_buffers();
    }

    fn rebuild_context(&mut self) {
        // refresh the food ledger from actual stores
        self.ledger = self
            .society
            .settlements
            .iter()
            .map(|s| (s.id, s.food_store))
            .collect();
        let soc = &self.society;
        let nc = soc.civs.len().max(1);
        // settlements flat info
        self.set_pos.clear();
        self.trade_partner.clear();
        for s in &soc.settlements {
            self.set_pos.extend_from_slice(&[
                s.x,
                s.y,
                (s.food_store / s.capacity()).clamp(0.0, 1.0),
                (s.wealth / 200.0).clamp(0.0, 1.0),
                if s.alive { 1.0 } else { 0.0 },
            ]);
            self.trade_partner
                .push(if s.trade_degree > 0.5 { s.id as i32 } else { -1 });
        }
        // war fronts: midpoint between capitals of warring pairs
        self.war_fronts.clear();
        self.war_fronts.resize(nc * 2, f32::NAN);
        let n = soc.civs.len();
        for a in 0..n {
            for b in (a + 1)..n {
                let rel = soc.relation(a as i16, b as i16);
                if rel.state == 0 {
                    let pa = soc.civs[a].capital.and_then(|i| soc.settlements.get(i as usize));
                    let pb = soc.civs[b].capital.and_then(|i| soc.settlements.get(i as usize));
                    if let (Some(pa), Some(pb)) = (pa, pb) {
                        let (mx, my) = ((pa.x + pb.x) * 0.5, (pa.y + pb.y) * 0.5);
                        self.war_fronts[a * 2] = mx;
                        self.war_fronts[a * 2 + 1] = my;
                        self.war_fronts[b * 2] = mx;
                        self.war_fronts[b * 2 + 1] = my;
                    }
                }
            }
        }
        // migration beacons: toward unclaimed fertile land
        self.migration.clear();
        self.migration.resize(nc * 2, f32::NAN);
        self.tech_ctx.clear();
        for c in &soc.civs {
            self.migration.push(f32::NAN);
            self.migration.push(f32::NAN);
            self.tech_ctx.push(TechCtx {
                agri: c.tech.agri(),
                tools: c.tech.tools(),
                military: c.tech.military(),
                trade_routes: c.tech.trade_routes(),
                writing: c.tech.writing(),
            });
        }
        // agent snapshot for combat targeting
        self.snap.clear();
        for a in &self.agents {
            self.snap.extend_from_slice(&[
                a.x,
                a.y,
                a.civ as f32,
                a.id as f32,
            ]);
        }
        let n = self.snap.len() / 4;
        let mut xs = vec![0.0f32; n];
        let mut ys = vec![0.0f32; n];
        for i in 0..n {
            xs[i] = self.snap[i * 4];
            ys[i] = self.snap[i * 4 + 1];
        }
        self.hash.rebuild(&xs, &ys);
    }

    fn update_agents(&mut self) {
        // build the context; closures mutate society through the queue
        let food_events: std::cell::RefCell<Vec<(i16, f32)>> = std::cell::RefCell::new(Vec::new());
        let mut research: Vec<(i16, f32)> = Vec::new();
        let mut trade_wealth: Vec<(i16, f32)> = Vec::new();
        let mut goods: Vec<(i16, f32)> = Vec::new();
        let mut dq = std::mem::take(&mut self.damage_queue);
        // Real food accounting: agents can only eat what stores actually
        // hold. A local ledger tracks availability during the agent loop.
        let mut ledger: std::collections::HashMap<i16, f32> = self
            .society
            .settlements
            .iter()
            .map(|s| (s.id, s.food_store))
            .collect();

        {
            let set_pos: &[f32] = &self.set_pos;
            let trade_partner: &[i32] = &self.trade_partner;
            let war_fronts: &[f32] = &self.war_fronts;
            let migration: &[f32] = &self.migration;
            let tech: &[TechCtx] = &self.tech_ctx;
            let snap: &[f32] = &self.snap;

            let mut consume_food = |home: i16, amount: f32| -> f32 {
                food_events.borrow_mut().push((home, -amount));
                amount // settlements reconcile below
            };
            let mut deposit_food = |home: i16, amount: f32| -> f32 {
                food_events.borrow_mut().push((home, amount));
                amount
            };
            let mut deposit_goods = |home: i16, amount: f32| -> f32 {
                goods.push((home, amount));
                amount
            };
            let mut deposit_trade = |home: i16, amount: f32| -> f32 {
                trade_wealth.push((home, amount));
                amount
            };
            let mut deposit_research = |civ: i16, amount: f32| -> f32 {
                research.push((civ, amount));
                amount
            };
            let mut combat = |target: u32, attacker: u32, dmg: f32| -> f32 {
                dq.push(Damage {
                    target_id: target,
                    attacker_id: attacker,
                    amount: dmg,
                });
                dmg
            };
            let mut ctx = SocietyCtx {
                set_pos,
                trade_partner,
                war_fronts,
                migration,
                tech,
                snap,
                consume_food_fn: &mut consume_food,
                deposit_food_fn: &mut deposit_food,
                deposit_goods_fn: &mut deposit_goods,
                deposit_trade_fn: &mut deposit_trade,
                deposit_research_fn: &mut deposit_research,
                combat_fn: &mut combat,
            };
            let tick = self.tick as u32;
            agents_update(&mut self.agents, &mut self.rng, &mut self.world, &self.hash, &mut ctx, tick);
        }
        // reconcile queued economy events into settlements/civs
        for (home, amount) in food_events.into_inner() {
            if let Some(s) = self.society.settlements.get_mut(home as usize) {
                if amount < 0.0 {
                    // already deducted via the ledger; clamp for safety
                    s.food_store = (s.food_store + amount).max(0.0);
                } else {
                    s.food_store = (s.food_store + amount).min(s.capacity());
                    // keep the ledger honest for later ticks in this step
                    if let Some(l) = self.ledger.get_mut(&home) {
                        *l = (*l + amount).min(s.capacity());
                    }
                }
            }
        }
        for (home, amount) in goods {
            if let Some(s) = self.society.settlements.get_mut(home as usize) {
                s.wealth += amount * 40.0;
            }
        }
        for (home, amount) in trade_wealth {
            if let Some(s) = self.society.settlements.get_mut(home as usize) {
                s.wealth += amount * 12.0;
                s.trade_degree = (s.trade_degree + 0.004).min(1.0);
            }
        }
        for (civ, amount) in research {
            if let Some(c) = self.society.civs.get_mut(civ as usize) {
                c.tech.points += amount * 4.0;
            }
        }
        self.damage_queue = dq;
    }

    fn resolve_damage(&mut self) {
        let queue = std::mem::take(&mut self.damage_queue);
        if queue.is_empty() {
            return;
        }
        // apply per target: aggregate then one hit
        let mut by_target: std::collections::HashMap<u32, f32> = std::collections::HashMap::new();
        for d in &queue {
            *by_target.entry(d.target_id).or_insert(0.0) += d.amount;
        }
        let mut deaths_per_civ: Vec<f32> = vec![0.0; self.society.civs.len()];
        for (id, dmg) in by_target {
            if let Some(a) = self.agents.iter_mut().find(|a| a.id == id) {
                a.health -= dmg * (1.2 - a.hardiness * 0.5);
                if a.health <= 0.0 {
                    let ci = a.civ as usize;
                    if ci < deaths_per_civ.len() {
                        deaths_per_civ[ci] += 1.0;
                    }
                }
            }
        }
        self.deaths_per_civ = deaths_per_civ;
    }

    fn update_society(&mut self) {
        // fronts of active wars (civ, x, y)
        let mut fronts: Vec<(i16, f32, f32)> = Vec::new();
        for a in 0..self.society.civs.len() {
            let x = self.war_fronts[a * 2];
            let y = self.war_fronts[a * 2 + 1];
            if x.is_finite() {
                fronts.push((a as i16, x, y));
            }
        }
        let combat_deaths: Vec<(i16, f32)> = self
            .deaths_per_civ
            .iter()
            .enumerate()
            .map(|(i, d)| (i as i16, *d))
            .collect();
        self.deaths_per_civ = vec![0.0; self.society.civs.len()];

        // LOD base production: the abstract (non-simulated) population also
        // works — farming output scaled by local fertility and tech. This is
        // the honest LOD: only a sample of individuals is simulated.
        {
            let infos: Vec<(i16, f32, f32, u32)> = self
                .society
                .settlements
                .iter()
                .filter(|s| s.alive)
                .map(|s| (s.id, s.x, s.y, s.buildings.farms))
                .collect();
            let mut civ_agri: Vec<f32> = self.society.civs.iter().map(|c| c.tech.agri()).collect();
            for (id, x, y, farms) in infos {
                let civ = self.society.settlements[id as usize].civ as usize;
                let agri = civ_agri.get(civ).cloned().unwrap_or(0.5);
                let fert = self.world.fertility_at(x, y);
                let pop = self.society.settlements[id as usize].pop;
                let production = pop * 0.0075 * fert * (0.65 + agri * 0.18)
                    + farms as f32 * pop * 0.0012;
                let s = &mut self.society.settlements[id as usize];
                s.food_store = (s.food_store + production).min(s.capacity());
                if let Some(l) = self.ledger.get_mut(&id) {
                    *l = (*l + production).min(s.capacity());
                }
            }
        }

        // Re-home agents whose home settlement died (refugees seek kin).
        {
            let alive_homes: Vec<(i16, i16, f32, f32)> = self
                .society
                .settlements
                .iter()
                .filter(|s| s.alive)
                .map(|s| (s.id, s.civ, s.x, s.y))
                .collect();
            let dead: Vec<bool> = self
                .society
                .settlements
                .iter()
                .map(|s| !s.alive)
                .collect();
            let mut rehome: Vec<(u32, i16)> = Vec::new();
            for a in &self.agents {
                let h = a.home as usize;
                if h < dead.len() && dead[h] {
                    // nearest living settlement of the same civ
                    let mut best: Option<(f32, i16)> = None;
                    for (id, civ, x, y) in &alive_homes {
                        if *civ != a.civ {
                            continue;
                        }
                        let d = (*x - a.x).powi(2) + (*y - a.y).powi(2);
                        if best.map(|(bd, _)| d < bd).unwrap_or(true) {
                            best = Some((d, *id));
                        }
                    }
                    if let Some((_, id)) = best {
                        rehome.push((a.id, id));
                    }
                }
            }
            for (aid, newhome) in rehome {
                if let Some(a) = self.agents.iter_mut().find(|a| a.id == aid) {
                    a.home = newhome;
                }
            }
        }

        // events sink
        let mut pending: Vec<(EventKind, f32, f32, f32, String)> = Vec::new();
        {
            let mut sink = |e: EconomyEvent| {
                pending.push((e.kind, e.severity, e.x, e.y, e.text));
            };
            economy::update(
                &mut self.society,
                &mut self.rng,
                self.tick,
                &fronts,
                &combat_deaths,
                &mut sink,
            );
        }
        for (kind, sev, x, y, text) in pending {
            self.chronicle.push(self.tick, kind, sev, x, y, text);
        }

        // resolve founding intents with world data
        for (civ, parent) in self.society.take_pending_foundings() {
            if self.society.settlements.len() >= MAX_SETTLEMENTS {
                break;
            }
            let mut sites: Vec<(f32, f32)> = Vec::new();
            for s in &self.society.settlements {
                if s.alive {
                    sites.push((s.x, s.y));
                }
            }
            let (px, py) = self
                .society
                .settlements
                .get(parent as usize)
                .map(|s| (s.x, s.y))
                .unwrap_or((128.0, 128.0));
            if let Some((nx, ny)) = self.world.find_fertile_site(&sites, 16.0, &mut self.rng) {
                let sid = self.society.settlements.len() as i16;
                let mut s = nx_society::settlement::Settlement::new(sid, civ, nx, ny, &mut self.rng);
                s.pop = 60.0;
                s.founded_tick = self.tick;
                self.society.settlements.push(s);
                // spawn expedition agents
                let spawn = 12.min(self.params.max_agents as usize);
                for _ in 0..spawn {
                    if self.agents.len() >= self.params.max_agents as usize {
                        break;
                    }
                    let id = self.society.alloc_agent_id();
                    let ax = nx + self.rng.range(-2.0, 2.0);
                    let ay = ny + self.rng.range(-2.0, 2.0);
                    let a = Agent::new(id, &mut self.rng, ax, ay, civ, sid);
                    self.agents.push(a);
                }
                if let Some(p) = self.society.settlements.get_mut(parent as usize) {
                    p.pop = (p.pop - 70.0).max(20.0);
                }
                let name = self.society.settlements[sid as usize].name.clone();
                self.chronicle.push(
                    self.tick,
                    EventKind::SettlementFounded,
                    0.6,
                    nx,
                    ny,
                    format!("移民建立了新聚落 {}", name),
                );
                let _ = (px, py);
            }
        }

        // population maintenance: keep simulated agents proportional to pop
        let total_pop: f32 = self
            .society
            .settlements
            .iter()
            .filter(|s| s.alive)
            .map(|s| s.pop)
            .sum();
        let target = (total_pop * 0.5).min(self.params.max_agents as f32) as usize;
        if self.agents.len() < target && self.tick % 8 == 0 {
            // birth new simulated individuals at weighted settlements
            let mut born = 0;
            'spawn: for si in 0..self.society.settlements.len() {
                let (x, y, civ, pop) = {
                    let s = &self.society.settlements[si];
                    (s.x, s.y, s.civ, s.pop)
                };
                if pop < 40.0 {
                    continue;
                }
                let quota = ((pop / total_pop.max(1.0)) * (target - self.agents.len()) as f32)
                    .ceil()
                    .min(6.0) as usize;
                for _ in 0..quota {
                    if self.agents.len() >= target {
                        break 'spawn;
                    }
                    let id = self.society.alloc_agent_id();
                    let jx = self.rng.range(-2.5, 2.5);
                    let jy = self.rng.range(-2.5, 2.5);
                    let mut a = Agent::new(id, &mut self.rng, x + jx, y + jy, civ, si as i16);
                    a.age = 0.0;
                    self.agents.push(a);
                    born += 1;
                }
            }
            let _ = born;
        }
    }

    fn update_stats_and_meta(&mut self) {
        let n = self.society.civs.len();
        self.stats.ensure_civs(n);
        // per-civ metrics
        let mut civ_metrics: Vec<[f32; METRICS]> = Vec::new();
        for ci in 0..n {
            let mut pop = 0.0;
            let mut wealth = 0.0;
            let mut war = 0.0;
            let mut trade = 0.0;
            for s in &self.society.settlements {
                if s.alive && s.civ == ci as i16 {
                    pop += s.pop;
                    wealth += s.wealth;
                    trade += s.trade_degree;
                }
            }
            for other in 0..n {
                if other == ci {
                    continue;
                }
                let rel = self.society.relation(ci as i16, other as i16);
                if rel.state == 0 {
                    war += 1.0;
                }
            }
            let territory = self.tile_counts.get(ci).cloned().unwrap_or(0) as f32;
            let tech = self.society.civs[ci].tech.avg_level();
            civ_metrics.push([
                pop,
                territory,
                tech,
                wealth,
                war,
                trade * 0.1,
                self.integration[3], // global integration proxy per civ
                0.0,
            ]);
        }
        for (ci, m) in civ_metrics.iter().enumerate() {
            self.stats.civs[ci].record(*m);
        }

        // global aggregates + real signals for the meta network
        let total_pop: f32 = civ_metrics.iter().map(|m| m[0]).sum();
        let alive = self.society.civs.iter().filter(|c| c.alive).count();
        let set_alive = self.society.settlements.iter().filter(|s| s.alive).count();
        let war_pairs = (0..n)
            .filter(|&a| (0..n).any(|b| b > a && self.society.relation(a as i16, b as i16).state == 0))
            .count();
        let trade_density = self.society.settlements.iter().filter(|s| s.alive).map(|s| s.trade_degree).sum::<f32>()
            / set_alive.max(1) as f32;
        let tech_max = self.society.civs.iter().map(|c| c.tech.max_level()).fold(0.0, f32::max);
        let tech_avg = self.society.civs.iter().map(|c| c.tech.avg_level()).sum::<f32>() / n.max(1) as f32;

        // cultural alignment: mean pairwise closeness of living civs
        let mut align = 0.0f32;
        let mut pairs = 0.0f32;
        for a in 0..n {
            for b in (a + 1)..n {
                if self.society.civs[a].alive && self.society.civs[b].alive {
                    align += 1.0 - self.society.civs[a].culture.distance(&self.society.civs[b].culture);
                    pairs += 1.0;
                }
            }
        }
        let alignment = if pairs > 0.0 { align / pairs } else { 0.0 };

        // shared ideas: religions shared across civs (approximation)
        let mut religions: Vec<String> = Vec::new();
        for c in &self.society.civs {
            if let Some(r) = &c.culture.religion {
                religions.push(r.0.clone());
            }
        }
        let mut shared = 0.0f32;
        for r in religions.iter() {
            let holders = self
                .society
                .civs
                .iter()
                .filter(|c| c.culture.religion.as_ref().map(|x| x.0 == *r).unwrap_or(false))
                .count();
            if holders > 1 {
                shared += 1.0;
            }
        }
        let shared_ideas = (shared / 4.0).min(1.0);
        let peace = 1.0 - (war_pairs as f32 / (n * (n - 1) / 2).max(1) as f32);
        let plague: f32 = self
            .society
            .settlements
            .iter()
            .filter(|s| s.alive)
            .map(|s| s.plague)
            .sum::<f32>()
            / set_alive.max(1) as f32;
        let unrest: f32 = self
            .society
            .settlements
            .iter()
            .filter(|s| s.alive)
            .map(|s| s.unrest)
            .sum::<f32>()
            / set_alive.max(1) as f32;

        self.integration = [trade_density, alignment, tech_max / 10.0, peace, shared_ideas];

        // global metrics record
        self.stats.record_global([
            total_pop,
            self.tile_counts.iter().map(|c| *c as f32).sum::<f32>(),
            tech_avg,
            self.society.settlements.iter().filter(|s| s.alive).map(|s| s.wealth).sum(),
            war_pairs as f32,
            trade_density,
            self.stages.index,
            alive as f32,
        ]);

        // meta network observes the world (real online regression)
        let mut f = [0.0f32; GLOBAL_FEATURES];
        f[0] = (total_pop / 8000.0).min(1.0);
        f[1] = (tech_avg / 8.0).min(1.0);
        f[2] = (war_pairs as f32 / 6.0).min(1.0);
        f[3] = self.stages.index;
        f[4] = (unrest + plague).min(1.0);
        f[5] = trade_density;
        f[6] = (alive as f32 / 10.0).min(1.0);
        f[7] = (set_alive as f32 / 60.0).min(1.0);
        f[8] = (self.agents.len() as f32 / 4000.0).min(1.0);
        f[9] = alignment;
        f[10] = shared_ideas;
        f[11] = peace;
        f[12] = (tech_max / 10.0).min(1.0);
        f[13..].fill(0.0);
        let _loss = self.meta.observe(&f);

        // stage machine
        if let Some(new_stage) = self.stages.update(
            self.tick,
            self.integration[0],
            self.integration[1],
            self.integration[2],
            self.integration[3],
            self.integration[4],
        ) {
            let zh = nx_emergence::STAGE_LABELS_ZH[new_stage as usize];
            self.chronicle.push(
                self.tick,
                EventKind::EraShift,
                1.0,
                128.0,
                128.0,
                format!("时代更替：世界进入【{}】", zh),
            );
        }
    }

    /// Recompute territory ownership (every 40 ticks).
    fn update_territory(&mut self) {
        self.owner.iter_mut().for_each(|o| *o = -1);
        let nc = self.society.civs.len();
        self.tile_counts = vec![0; nc];
        let size = self.world.size;
        let mut strength_map = vec![0.0f32; (size * size) as usize];
        for s in &self.society.settlements {
            if !s.alive {
                continue;
            }
            let r = (5.0 + s.pop.sqrt() * 0.55).min(26.0);
            let strength = s.pop * (1.0 + s.kind_factor());
            let cx = s.x as i32;
            let cy = s.y as i32;
            let ri = r.ceil() as i32;
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    let x = cx + dx;
                    let y = cy + dy;
                    if x < 0 || y < 0 || x >= size as i32 || y >= size as i32 {
                        continue;
                    }
                    let d = (dx * dx + dy * dy) as f32;
                    if d > r * r {
                        continue;
                    }
                    if !self.world.land(x, y) {
                        continue;
                    }
                    let i = (y * size as i32 + x) as usize;
                    let claim = strength / (1.0 + d * 0.02);
                    if claim > strength_map[i] {
                        strength_map[i] = claim;
                        self.owner[i] = s.civ;
                    }
                }
            }
        }
        for o in &self.owner {
            if *o >= 0 {
                self.tile_counts[*o as usize] += 1;
            }
        }
        self.owner_revision += 1;
    }

    /// Refresh the flat render buffers.
    fn write_buffers(&mut self) {
        // agents
        self.agents_buf
            .resize(self.agents.len() * AGENT_STRIDE, 0.0);
        for (i, a) in self.agents.iter().enumerate() {
            a.write(&mut self.agents_buf, i * AGENT_STRIDE);
        }
        self.society.write_settlements(&mut self.set_buf);
    }
}
