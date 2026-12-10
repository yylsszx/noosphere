//! Settlements: villages → towns → cities. Granaries, wealth, buildings,
//! trade links, danger, plague — the material substrate of civilization.

use crate::names::Language;
use nx_core::math::clamp;
use nx_core::rng::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettlementKind {
    Village,
    Town,
    City,
    Capital,
}

#[derive(Clone, Copy, Debug)]
pub struct Buildings {
    pub farms: u32,
    pub granaries: u32,
    pub workshops: u32,
    pub libraries: u32,
    pub temples: u32,
    pub barracks: u32,
}

impl Buildings {
    fn new() -> Self {
        Buildings {
            farms: 0,
            granaries: 0,
            workshops: 0,
            libraries: 0,
            temples: 0,
            barracks: 0,
        }
    }
}

pub struct Settlement {
    pub id: i16,
    pub civ: i16,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub kind: SettlementKind,
    pub pop: f32, // abstract population beyond the simulated individuals
    pub food_store: f32,
    pub wealth: f32,
    pub buildings: Buildings,
    pub founded_tick: u64,
    pub alive: bool,
    /// 0..1 — how connected to trade networks.
    pub trade_degree: f32,
    /// 0..1 — proximity of hostile forces.
    pub danger: f32,
    /// Plague intensity 0..1 (emergent from density + connectivity).
    pub plague: f32,
    /// Unrest 0..1 — famine/war driven; high unrest can spark revolt.
    pub unrest: f32,
}

impl Settlement {
    pub fn new(id: i16, civ: i16, x: f32, y: f32, rng: &mut Rng) -> Self {
        Settlement {
            id,
            civ,
            name: String::new(),
            x,
            y,
            kind: SettlementKind::Village,
            pop: 40.0,
            food_store: 100.0,
            wealth: 5.0,
            buildings: Buildings::new(),
            founded_tick: 0,
            alive: true,
            trade_degree: 0.0,
            danger: 0.0,
            plague: 0.0,
            unrest: 0.0,
        }
        .named(rng)
    }

    fn named(mut self, rng: &mut Rng) -> Self {
        let lang = Language::new(rng);
        self.name = lang.settlement_name(rng);
        self
    }

    pub fn rename(&mut self, lang: &Language, rng: &mut Rng) {
        self.name = lang.settlement_name(rng);
    }

    /// Claim strength multiplier by settlement kind (used for territory).
    pub fn kind_factor(&self) -> f32 {
        match self.kind {
            SettlementKind::Village => 0.0,
            SettlementKind::Town => 0.5,
            SettlementKind::City | SettlementKind::Capital => 1.0,
        }
    }

    /// Food consumption of the whole population per update.
    pub fn food_demand(&self) -> f32 {
        self.pop * 0.005
    }

    /// Granary capacity (granaries multiply).
    pub fn capacity(&self) -> f32 {
        120.0 * (1.0 + self.buildings.granaries as f32 * 0.8)
    }

    /// One economic update step. Returns (births, deaths, starvation).
    pub fn update(
        &mut self,
        rng: &mut Rng,
        tech_agri: f32,
        tech_med: f32,
    ) -> (f32, f32, f32) {
        if !self.alive {
            return (0.0, 0.0, 0.0);
        }
        // population eats
        let demand = self.food_demand();
        let eaten = self.food_store.min(demand);
        self.food_store -= eaten;
        let nutrition = eaten / demand.max(0.001);

        // births & deaths — at full nutrition the birth rate must exceed the
        // baseline mortality or no civilization can ever grow (this is the
        // classic demographic transition model, in three lines).
        let fertility_tech = 1.0 + tech_med * 0.04;
        let births = self.pop * 0.018
            * clamp((nutrition - 0.8) / 0.2, 0.0, 1.0)
            * fertility_tech;
        let mut deaths = self.pop * 0.008; // baseline mortality
        let mut starvation = 0.0;
        if nutrition < 0.6 {
            starvation = self.pop * (0.6 - nutrition) * 0.05;
            deaths += starvation;
            self.unrest += (0.6 - nutrition) * 0.05;
        }
        // plague deaths
        if self.plague > 0.01 {
            deaths += self.pop * self.plague * 0.03;
            self.plague *= 0.985;
        }
        self.pop += births - deaths;
        self.pop = self.pop.clamp(0.0, 6000.0);

        // wealth from trade + production
        self.wealth += self.trade_degree * 0.08 * (1.0 + tech_agri * 0.05);

        // unrest decays slowly; famine/war push it up
        self.unrest = (self.unrest - 0.004).max(0.0).min(1.0);
        self.danger *= 0.97;

        // building investment when wealthy
        if self.wealth > 60.0 && self.buildings.total() < 24 {
            self.wealth -= 45.0;
            let b = rng.below(6);
            match b {
                0 => self.buildings.farms += 1,
                1 => self.buildings.granaries += 1,
                2 => self.buildings.workshops += 1,
                3 => self.buildings.libraries += 1,
                4 => self.buildings.temples += 1,
                _ => self.buildings.barracks += 1,
            }
        }

        // growth of the settlement kind
        self.kind = if self.pop > 900.0 {
            SettlementKind::City
        } else if self.pop > 260.0 {
            SettlementKind::Town
        } else {
            SettlementKind::Village
        };

        if self.pop < 3.0 {
            self.alive = false; // settlement dissolved
        }
        (births, deaths, starvation)
    }

    pub fn write_json(&self, out: &mut nx_core::JsonWriter) {
        out.begin_obj();
        out.key_int("id", self.id as i64);
        out.key_str("name", &self.name);
        out.key_int("civ", self.civ as i64);
        out.key_num("x", self.x as f64);
        out.key_num("y", self.y as f64);
        out.key_num("pop", self.pop as f64);
        out.key_num("food", self.food_store as f64);
        out.key_num("wealth", self.wealth as f64);
        out.key_num("danger", self.danger as f64);
        out.key_num("unrest", self.unrest as f64);
        out.key_num("plague", self.plague as f64);
        out.key_num("trade", self.trade_degree as f64);
        out.key_str(
            "kind",
            match self.kind {
                SettlementKind::Village => "village",
                SettlementKind::Town => "town",
                SettlementKind::City => "city",
                SettlementKind::Capital => "capital",
            },
        );
        let b = &self.buildings;
        out.key_int_arr(
            "buildings",
            &[
                b.farms as i32,
                b.granaries as i32,
                b.workshops as i32,
                b.libraries as i32,
                b.temples as i32,
                b.barracks as i32,
            ],
        );
        out.key_int("founded", self.founded_tick as i64);
        out.key_bool("alive", self.alive);
        out.end_obj();
    }
}

impl Buildings {
    pub fn total(&self) -> u32 {
        self.farms + self.granaries + self.workshops + self.libraries + self.temples + self.barracks
    }
}
