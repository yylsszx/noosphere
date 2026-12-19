//! The society update: production, trade network, diplomacy, war, ideas,
//! expansion, revolt and collapse. Called by the engine every 4 ticks.

use crate::civ::{macro_features, Civ, POLICY_PERIOD};
use crate::settlement::SettlementKind;
use crate::tech::BRANCH_LABELS;
use crate::Society;
use nx_core::math::clamp;
use nx_core::rng::Rng;
use nx_core::events::EventKind;

pub struct EconomyEvent {
    pub kind: EventKind,
    pub severity: f32,
    pub x: f32,
    pub y: f32,
    pub text: String,
}

/// One society update step. `war_damage` accumulates into settlements.
#[allow(clippy::too_many_arguments)]
pub fn update(
    soc: &mut Society,
    rng: &mut Rng,
    tick: u64,
    war_fronts: &[(i16, i16, f32, f32)],
    combat_deaths: &[(i16, f32)],   // deaths per civ from agent combat
    events: &mut dyn FnMut(EconomyEvent),
) {
    // ---------- settlements economy ----------
    for s in soc.settlements.iter_mut() {
        if !s.alive {
            continue;
        }
        let civ = &soc.civs[s.civ as usize];
        let (births, deaths, starvation) = s.update(rng, civ.tech.agri(), civ.tech.levels[4]);
        if starvation > s.pop * 0.02 && rng.chance(0.12) {
            events(EconomyEvent {
                kind: EventKind::Famine,
                severity: clamp(starvation / 40.0, 0.2, 1.0),
                x: s.x,
                y: s.y,
                text: format!("{} 遭遇饥荒 ({:.0} 人饿死)", s.name, starvation),
            });
        }
        if s.pop > 900.0 && s.kind == SettlementKind::City && s.buildings.total() > 12 {
            if rng.chance(0.03) {
                events(EconomyEvent {
                    kind: EventKind::GoldenAge,
                    severity: 0.4,
                    x: s.x,
                    y: s.y,
                    text: format!("{} 进入繁荣期", s.name),
                });
            }
        }
        // plague emerges from density + connectivity
        if s.pop > 500.0 && s.trade_degree > 0.4 && s.plague < 0.05 && rng.chance(0.01) {
            s.plague = rng.range(0.3, 0.9);
            events(EconomyEvent {
                kind: EventKind::PlagueOutbreak,
                severity: s.plague,
                x: s.x,
                y: s.y,
                text: format!("瘟疫在 {} 爆发", s.name),
            });
        }
        let _ = births;
        let _ = deaths;
    }

    // plague spreads along active trade links (computed below)
    spread_plague(soc);

    // ---------- trade network ----------
    form_trade_routes(soc, rng, events);

    // ---------- research & breakthroughs ----------
    for c in soc.civs.iter_mut() {
        if !c.alive {
            continue;
        }
        let weights = c.tech_weights();
        if let Some(b) = c.tech.advance(&weights) {
            let zh = BRANCH_LABELS[b];
            let cap = c.capital;
            let (x, y) = cap
                .and_then(|i| soc.settlements.get(i as usize))
                .map(|s| (s.x, s.y))
                .unwrap_or((128.0, 128.0));
            events(EconomyEvent {
                kind: EventKind::TechBreakthrough,
                severity: 0.5,
                x,
                y,
                text: format!("{} 的 {} 达到 {} 级", c.name, zh, c.tech.levels[b]),
            });
        }
    }

    // ---------- diplomacy, war, battles ----------
    diplomacy(soc, rng, tick, war_fronts, combat_deaths, events);

    // ---------- strategy: RL policy + world model + score ----------
    update_policies(soc, rng, tick);

    // ---------- religion ----------
    religion(soc, rng, tick, events);

    // ---------- expansion (found expeditions) ----------
    expansion(soc, rng, events);

    // ---------- revolt & collapse ----------
    collapse(soc, rng, events);
}

/// Compute the civilization score (RL return) and drive policy learning.
fn update_policies(soc: &mut Society, rng: &mut Rng, tick: u64) {
    let period = POLICY_PERIOD as u64 / 4; // society updates every 4 ticks
    for ci in 0..soc.civs.len() {
        if !soc.civs[ci].alive {
            continue;
        }
        // --- score ---
        let mut pop = 0.0f32;
        let mut wealth = 0.0f32;
        let mut food = 0.0f32;
        for s in &soc.settlements {
            if s.alive && s.civ == ci as i16 {
                pop += s.pop;
                wealth += s.wealth;
                food += s.food_store;
            }
        }
        let territory = 0.0; // filled by the engine (it owns the map)
        let score = pop * 0.01 + soc.civs[ci].tech.avg_level() * 8.0 + territory * 0.05 + wealth * 0.02;
        let civ = &mut soc.civs[ci];
        let prev_strategy = civ.strategy;

        // Decide whether this is a policy-period boundary.
        let commit = tick > 0 && (tick / 4) % period == (ci as u64) % period.max(1);
        if commit {
            civ.commit_score(score); // trains the policy net (real RL)
            let mut feats = [0.0f32; 20];
            macro_features(
                &mut feats,
                (pop / 3000.0).min(1.0),
                (territory / 1200.0).min(1.0),
                clamp(food / (pop * 0.05 + 1.0), 0.0, 1.0),
                (wealth / 800.0).min(1.0),
                (civ.tech.avg_level() / 10.0).min(1.0),
                civ.war_weary,
                0.0,
                0.0,
                civ.tech.points / 20.0,
                0.0,
                0.0,
                civ.war_weary,
                &prev_strategy,
            );
            civ.decide_strategy(&feats, rng);
        }
    }
}

fn spread_plague(soc: &mut Society) {
    let n = soc.settlements.len();
    let mut deltas = vec![0.0f32; n];
    for i in 0..n {
        let s = &soc.settlements[i];
        if !s.alive || s.plague < 0.1 {
            continue;
        }
        for j in 0..n {
            if i == j {
                continue;
            }
            let o = &soc.settlements[j];
            if !o.alive || o.plague > 0.05 {
                continue;
            }
            let d2 = (s.x - o.x).powi(2) + (s.y - o.y).powi(2);
            let linked = s.trade_degree > 0.35 && o.trade_degree > 0.35 && d2 < 90.0 * 90.0;
            if linked {
                deltas[j] += 0.06;
            }
        }
    }
    for (i, d) in deltas.into_iter().enumerate() {
        if d > 0.0 {
            soc.settlements[i].plague = (soc.settlements[i].plague + d).min(1.0);
        }
    }
}

fn form_trade_routes(soc: &mut Society, rng: &mut Rng, events: &mut dyn FnMut(EconomyEvent)) {
    let n = soc.settlements.len();
    if n < 2 {
        return;
    }
    // occasionally create a route between close, wealthy, at-peace settlements
    if !rng.chance(0.35) {
        return;
    }
    let i = rng.below(n as u32) as usize;
    let j = rng.below(n as u32) as usize;
    if i == j || !soc.settlements[i].alive || !soc.settlements[j].alive {
        return;
    }
    let (xi, yi, wi, ci) = (
        soc.settlements[i].x,
        soc.settlements[i].y,
        soc.settlements[i].wealth,
        soc.settlements[i].civ,
    );
    let (xj, yj, cj) = (soc.settlements[j].x, soc.settlements[j].y, soc.settlements[j].civ);
    let d2 = (xi - xj).powi(2) + (yi - yj).powi(2);
    if d2 > 80.0 * 80.0 || wi < 8.0 {
        return;
    }
    if ci != cj {
        let rel = soc.relation(ci, cj);
        if rel.state == 0 || rel.state == 1 {
            return; // no trade with enemies
        }
    }
    let boost = 0.12;
    soc.settlements[i].trade_degree = (soc.settlements[i].trade_degree + boost).min(1.0);
    soc.settlements[j].trade_degree = (soc.settlements[j].trade_degree + boost).min(1.0);
    soc.settlements[i].wealth += 1.5;
    soc.settlements[j].wealth += 1.5;
    if ci != cj {
        let r = soc.relation_mut(ci, cj);
        r.trust = (r.trust + 0.05).min(1.0);
        // trade blends cultures
        let (mut ca, mut cb) = {
            let a = soc.civs[ci as usize].culture.clone();
            let b = soc.civs[cj as usize].culture.clone();
            (a, b)
        };
        ca.blend(&mut cb, 0.02);
        soc.civs[ci as usize].culture = ca;
        soc.civs[cj as usize].culture = cb;
    }
    if soc.settlements[i].trade_degree > 0.5 && soc.settlements[i].trade_degree - boost <= 0.5 && ci != cj {
        let (ni, nj) = (
            soc.settlements[i].name.clone(),
            soc.settlements[j].name.clone(),
        );
        events(EconomyEvent {
            kind: EventKind::TradeRoute,
            severity: 0.25,
            x: (xi + xj) * 0.5,
            y: (yi + yj) * 0.5,
            text: format!("{} 与 {} 建立贸易路线", ni, nj),
        });
    }
}

fn diplomacy(
    soc: &mut Society,
    rng: &mut Rng,
    tick: u64,
    war_fronts: &[(i16, i16, f32, f32)],
    combat_deaths: &[(i16, f32)],
    events: &mut dyn FnMut(EconomyEvent),
) {
    let n = soc.civs.len();
    if n < 2 {
        return;
    }
    // Apply combat deaths to war exhaustion + weary.
    for (civ, deaths) in combat_deaths {
        if let Some(c) = soc.civs.get_mut(*civ as usize) {
            if c.alive {
                c.war_weary = (c.war_weary + deaths * 0.004).min(1.0);
                c.war_deaths += *deaths;
            }
        }
    }

    for a in 0..n {
        for b in (a + 1)..n {
            if !soc.civs[a].alive || !soc.civs[b].alive {
                continue;
            }
            // Work on a copy of the relation (Relation: Copy) and write it
            // back at the end — avoids overlapping mutable borrows.
            let mut rel = *soc.relation(a as i16, b as i16);
            let (aggr_a, aggr_b) = (
                soc.civs[a].culture.v[1],
                soc.civs[b].culture.v[1],
            );
            let (power_a, power_b) = (
                soc.civs[a].tech.military(),
                soc.civs[b].tech.military(),
            );
            let (na, nb) = (soc.civs[a].name.clone(), soc.civs[b].name.clone());

            if rel.state == 0 {
                // ----- war: battles + exhaustion + peace evaluation -----
                rel.war_exhaustion = (rel.war_exhaustion + 0.01).min(2.0);
                let battle_chance = 0.16 + (aggr_a + aggr_b) * 0.08;
                if rng.chance(battle_chance) {
                    let front = war_fronts
                        .iter()
                        .find(|front| front.0 == a as i16 && front.1 == b as i16)
                        .map(|front| (front.2, front.3))
                        .unwrap_or((128.0, 128.0));
                    let luck = rng.f01();
                    let power_ratio = (power_a + 1.0) / (power_a + power_b + 2.0);
                    let a_wins = luck < power_ratio;
                    let deaths = 12.0 + rng.range(0.0, 30.0);
                    soc.civs[a].total_battles += 1;
                    soc.civs[b].total_battles += 1;
                    let loser = if a_wins { b } else { a };
                    let barracks = soc.civs[loser].capital
                        .and_then(|id| soc.settlements.get(id as usize))
                        .filter(|city| city.alive)
                        .map_or(0, |city| city.buildings.barracks);
                    let stride = 0.04 / (1.0 + barracks as f32 * 0.25);
                    rel.advance = (rel.advance + if a_wins { stride } else { -stride }).clamp(-0.5, 0.5);
                    soc.civs[loser].war_deaths += deaths;
                    soc.civs[loser].war_weary = (soc.civs[loser].war_weary + 0.05).min(1.0);
                    events(EconomyEvent {
                        kind: EventKind::BattleFought,
                        severity: clamp(deaths / 40.0, 0.2, 1.0),
                        x: front.0,
                        y: front.1,
                        text: format!("{} 与 {} 交战，约 {:.0} 人阵亡", na, nb, deaths),
                    });
                    for s in soc.settlements.iter_mut() {
                        if !s.alive {
                            continue;
                        }
                        let d2 = (s.x - front.0).powi(2) + (s.y - front.1).powi(2);
                        if d2 < 30.0 * 30.0 {
                            s.danger = (s.danger + 0.3).min(1.0);
                        }
                    }
                }
                // peace when exhausted
                let exhausted = rel.war_exhaustion > 1.1
                    || soc.civs[a].war_weary > 0.75
                    || soc.civs[b].war_weary > 0.75;
                if exhausted && rng.chance(0.25) {
                    rel.state = 1;
                    rel.war_exhaustion = 0.0;
                    rel.advance = 0.0;
                    soc.civs[a].war_weary *= 0.4;
                    soc.civs[b].war_weary *= 0.4;
                    events(EconomyEvent {
                        kind: EventKind::PeaceTreaty,
                        severity: 0.4,
                        x: 128.0,
                        y: 128.0,
                        text: format!("{} 与 {} 缔结和约", na, nb),
                    });
                }
            } else {
                // ----- peace: friction can spark war; trade can alliance -----
                let friction = (aggr_a + aggr_b) * 0.5
                    + (1.0 - rel.trust) * 0.3
                    - soc.civs[a].tech.avg_level() * 0.02
                    - soc.civs[b].tech.avg_level() * 0.02;
                let scarcity_bias = 0.08 * (soc.civs[a].strategy[2] + soc.civs[b].strategy[2]);
                if rng.chance((friction * 0.06 + scarcity_bias * 0.5).clamp(0.0, 0.2)) {
                    rel.state = 0;
                    rel.war_started = tick;
                    rel.trust = (rel.trust - 0.3).max(-1.0);
                    events(EconomyEvent {
                        kind: EventKind::WarBegan,
                        severity: 0.7,
                        x: 128.0,
                        y: 128.0,
                        text: format!("{} 对 {} 宣战！", na, nb),
                    });
                } else if rel.trust > 0.75 && rel.state == 3 && rng.chance(0.08) {
                    rel.state = 4;
                    events(EconomyEvent {
                        kind: EventKind::AllianceFormed,
                        severity: 0.5,
                        x: 128.0,
                        y: 128.0,
                        text: format!("{} 与 {} 结为同盟", na, nb),
                    });
                } else if rel.trust > 0.4 && rel.state == 2 && rng.chance(0.1) {
                    rel.state = 3; // friendly
                } else if rel.trust < -0.4 && rel.state == 2 && rng.chance(0.1) {
                    rel.state = 1; // hostile peace
                }
            }
            *soc.relation_mut(a as i16, b as i16) = rel;
        }
    }
    // war weariness decays in peace
    for c in soc.civs.iter_mut() {
        c.war_weary *= 0.995;
    }
}

fn religion(soc: &mut Society, rng: &mut Rng, tick: u64, events: &mut dyn FnMut(EconomyEvent)) {
    for c in soc.civs.iter_mut() {
        if !c.alive || c.culture.religion.is_some() {
            continue;
        }
        let piety = c.culture.v[2];
        let pop_ok = c.score > 8.0;
        if piety > 0.55 && pop_ok && rng.chance(0.02) {
            let prophet = c.language.prophet_name(rng);
            let name = format!("{}之道", prophet.split(' ').next().unwrap_or("先知"));
            c.culture.religion = Some((name.clone(), prophet.clone(), tick));
            c.culture.religion_vigor = 0.6;
            c.culture.v[5] = (c.culture.v[5] + 0.2).clamp(-1.0, 1.0); // cohesion boost
            let (x, y) = c
                .capital
                .and_then(|i| soc.settlements.get(i as usize))
                .map(|s| (s.x, s.y))
                .unwrap_or((128.0, 128.0));
            let civ_name = c.name.clone();
            events(EconomyEvent {
                kind: EventKind::ReligionFounded,
                severity: 0.6,
                x,
                y,
                text: format!("先知 {} 在 {} 创立 {}", prophet, civ_name, name),
            });
        }
        // religion vigor decays slowly (secularization)
        c.culture.religion_vigor *= 0.999;
    }
}

/// Crowded + expansionist civs send settlers to found new settlements.
fn expansion(soc: &mut Society, rng: &mut Rng, events: &mut dyn FnMut(EconomyEvent)) {
    if soc.settlements.len() >= crate::MAX_SETTLEMENTS {
        return;
    }
    let mut foundings: Vec<(i16, f32, f32, i16)> = Vec::new(); // civ, x, y, parent
    for (si, s) in soc.settlements.iter().enumerate() {
        if !s.alive || s.pop < 160.0 {
            continue;
        }
        let c = &soc.civs[s.civ as usize];
        let pressure = s.pop / 400.0; // crowding
        let want = pressure * (0.3 + c.strategy[0] * 0.8);
        if want > 0.6 && rng.chance(0.09) {
            // pick a site far from other settlements
            let mut sites: Vec<(f32, f32)> = Vec::new();
            for o in &soc.settlements {
                if o.alive {
                    sites.push((o.x, o.y));
                }
            }
            // NOTE: world fertility is checked by the engine; here we just
            // queue the intent and let the engine place it (needs &World).
            let _ = sites;
            foundings.push((s.civ, -1.0, -1.0, si as i16));
        }
    }
    // engine resolves (x,y) = (-1) intents with world data
    for (civ, x, y, parent) in foundings {
        events(EconomyEvent {
            kind: EventKind::Migration,
            severity: 0.3,
            x,
            y,
            text: format!(
                "{} 的移民队出发 (from {})",
                soc.civs[civ as usize].name,
                soc.settlements.get(parent as usize).map(|s| s.name.as_str()).unwrap_or("?")
            ),
        });
        // store the founding intent for the engine
        soc.pending_foundings.push((civ, parent));
    }
}

/// Famine + war + low cohesion can end a civilization or splinter it.
fn collapse(soc: &mut Society, rng: &mut Rng, events: &mut dyn FnMut(EconomyEvent)) {
    for ci in 0..soc.civs.len() {
        if !soc.civs[ci].alive {
            continue;
        }
        let mut pop = 0.0;
        let mut settlements_alive = 0;
        let mut worst_unrest = 0.0f32;
        for s in &soc.settlements {
            if s.alive && s.civ == ci as i16 {
                pop += s.pop;
                settlements_alive += 1;
                worst_unrest = worst_unrest.max(s.unrest);
            }
        }
        let cohesion = soc.civs[ci].culture.v[5];
        // extinction: no people left
        if pop < 5.0 || settlements_alive == 0 {
            soc.civs[ci].alive = false;
            let name = soc.civs[ci].name.clone();
            events(EconomyEvent {
                kind: EventKind::CivExtinct,
                severity: 0.9,
                x: 128.0,
                y: 128.0,
                text: format!("{} 的历史走向终结", name),
            });
            continue;
        }
        // revolt: extreme unrest + low cohesion splinters a settlement away
        if worst_unrest > 0.8 && cohesion < -0.2 && settlements_alive > 2 && soc.civs.len() < 12 {
            if let Some(idx) = soc
                .settlements
                .iter()
                .position(|s| s.alive && s.civ == ci as i16 && s.unrest > 0.8)
            {
                // splinter: new civilization!
                let new_id = soc.civs.len() as i16;
                let (x, y) = (soc.settlements[idx].x, soc.settlements[idx].y);
                let mut newciv = Civ::new(new_id, rng, x, y);
                newciv.culture = soc.civs[ci].culture.clone();
                newciv.culture.v[5] -= 0.2; // fractious
                newciv.culture.drift(rng, &[0.3, 0.3, 0.0, 0.0, -0.3, 0.0], 1.5);
                newciv.tech = soc.civs[ci].tech.clone();
                newciv.tech.points *= 0.3;
                newciv.tech.levels = newciv.tech.levels.map(|l| (l * 0.75).max(0.0));
                let mut old_name = soc.civs[ci].name.clone();
                let new_name = soc.civs[ci].language.civilization_name(rng);
                soc.settlements[idx].civ = new_id;
                soc.settlements[idx].unrest = 0.2;
                soc.settlements[idx].kind = SettlementKind::Village;
                newciv.capital = Some(idx as i16);
                soc.civs.push(newciv);
                soc.expand_relations();
                old_name.push_str(&format!("：{} 脱离独立", soc.settlements[idx].name.clone()));
                let _ = &new_name;
                events(EconomyEvent {
                    kind: EventKind::Revolt,
                    severity: 0.8,
                    x,
                    y,
                    text: old_name,
                });
            }
        }
    }
}

impl Society {
    /// Founding intents queued by `expansion` (engine resolves with world).
    pub fn take_pending_foundings(&mut self) -> Vec<(i16, i16)> {
        std::mem::take(&mut self.pending_foundings)
    }
}
