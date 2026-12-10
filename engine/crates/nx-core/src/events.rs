//! Event kinds shared by the engine layers and the chronicle.

/// Emergent event kinds — the chronicle's vocabulary. Values are stable ABI.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum EventKind {
    Genesis = 0,
    SettlementFounded = 1,
    SettlementBecameTown = 2,
    SettlementBecameCity = 3,
    TechBreakthrough = 4,
    ReligionFounded = 5,
    WarBegan = 6,
    BattleFought = 7,
    PeaceTreaty = 8,
    AllianceFormed = 9,
    PlagueOutbreak = 10,
    Famine = 11,
    Migration = 12,
    Collapse = 13,
    Revolt = 14,
    GoldenAge = 15,
    EraShift = 16,
    SuperCivProgress = 17,
    Noosphere = 18,
    CivExtinct = 19,
    TradeRoute = 20,
}

impl EventKind {
    pub fn id(self) -> u16 {
        self as u16
    }

    pub fn label(self) -> &'static str {
        match self {
            EventKind::Genesis => "genesis",
            EventKind::SettlementFounded => "settlement",
            EventKind::SettlementBecameTown => "town",
            EventKind::SettlementBecameCity => "city",
            EventKind::TechBreakthrough => "tech",
            EventKind::ReligionFounded => "religion",
            EventKind::WarBegan => "war",
            EventKind::BattleFought => "battle",
            EventKind::PeaceTreaty => "peace",
            EventKind::AllianceFormed => "alliance",
            EventKind::PlagueOutbreak => "plague",
            EventKind::Famine => "famine",
            EventKind::Migration => "migration",
            EventKind::Collapse => "collapse",
            EventKind::Revolt => "revolt",
            EventKind::GoldenAge => "golden age",
            EventKind::EraShift => "era",
            EventKind::SuperCivProgress => "ascension",
            EventKind::Noosphere => "noosphere",
            EventKind::CivExtinct => "extinct",
            EventKind::TradeRoute => "trade route",
        }
    }
}

/// One chronicle entry.
pub struct Event {
    pub seq: u64,
    pub tick: u64,
    pub kind: u16,
    pub severity: f32, // 0..1
    pub x: f32,
    pub y: f32,
    pub text: String,
}
