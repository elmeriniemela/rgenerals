// @generated from the original Damage.h / Damage.cpp (generator not kept; edit by hand
// only to follow the source).
// Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(usize)]
pub enum DamageType {
    #[serde(rename = "EXPLOSION")]
    Explosion = 0,
    #[serde(rename = "CRUSH")]
    Crush = 1,
    #[serde(rename = "ARMOR_PIERCING")]
    ArmorPiercing = 2,
    #[serde(rename = "SMALL_ARMS")]
    SmallArms = 3,
    #[serde(rename = "GATTLING")]
    Gattling = 4,
    #[serde(rename = "RADIATION")]
    Radiation = 5,
    #[serde(rename = "FLAME")]
    Flame = 6,
    #[serde(rename = "LASER")]
    Laser = 7,
    #[serde(rename = "SNIPER")]
    Sniper = 8,
    #[serde(rename = "POISON")]
    Poison = 9,
    #[serde(rename = "HEALING")]
    Healing = 10,
    #[serde(rename = "UNRESISTABLE")]
    Unresistable = 11,
    #[serde(rename = "WATER")]
    Water = 12,
    #[serde(rename = "DEPLOY")]
    Deploy = 13,
    #[serde(rename = "SURRENDER")]
    Surrender = 14,
    #[serde(rename = "HACK")]
    Hack = 15,
    #[serde(rename = "KILL_PILOT")]
    KillPilot = 16,
    #[serde(rename = "PENALTY")]
    Penalty = 17,
    #[serde(rename = "FALLING")]
    Falling = 18,
    #[serde(rename = "MELEE")]
    Melee = 19,
    #[serde(rename = "DISARM")]
    Disarm = 20,
    #[serde(rename = "HAZARD_CLEANUP")]
    HazardCleanup = 21,
    #[serde(rename = "PARTICLE_BEAM")]
    ParticleBeam = 22,
    #[serde(rename = "TOPPLING")]
    Toppling = 23,
    #[serde(rename = "INFANTRY_MISSILE")]
    InfantryMissile = 24,
    #[serde(rename = "AURORA_BOMB")]
    AuroraBomb = 25,
    #[serde(rename = "LAND_MINE")]
    LandMine = 26,
    #[serde(rename = "JET_MISSILES")]
    JetMissiles = 27,
    #[serde(rename = "STEALTHJET_MISSILES")]
    StealthjetMissiles = 28,
    #[serde(rename = "MOLOTOV_COCKTAIL")]
    MolotovCocktail = 29,
    #[serde(rename = "COMANCHE_VULCAN")]
    ComancheVulcan = 30,
    #[serde(rename = "SUBDUAL_MISSILE")]
    SubdualMissile = 31,
    #[serde(rename = "SUBDUAL_VEHICLE")]
    SubdualVehicle = 32,
    #[serde(rename = "SUBDUAL_BUILDING")]
    SubdualBuilding = 33,
    #[serde(rename = "SUBDUAL_UNRESISTABLE")]
    SubdualUnresistable = 34,
    #[serde(rename = "MICROWAVE")]
    Microwave = 35,
    #[serde(rename = "KILL_GARRISONED")]
    KillGarrisoned = 36,
    #[serde(rename = "STATUS")]
    Status = 37,
}
impl DamageType {
    pub const ALL: [Self; 38] = [
        Self::Explosion,
        Self::Crush,
        Self::ArmorPiercing,
        Self::SmallArms,
        Self::Gattling,
        Self::Radiation,
        Self::Flame,
        Self::Laser,
        Self::Sniper,
        Self::Poison,
        Self::Healing,
        Self::Unresistable,
        Self::Water,
        Self::Deploy,
        Self::Surrender,
        Self::Hack,
        Self::KillPilot,
        Self::Penalty,
        Self::Falling,
        Self::Melee,
        Self::Disarm,
        Self::HazardCleanup,
        Self::ParticleBeam,
        Self::Toppling,
        Self::InfantryMissile,
        Self::AuroraBomb,
        Self::LandMine,
        Self::JetMissiles,
        Self::StealthjetMissiles,
        Self::MolotovCocktail,
        Self::ComancheVulcan,
        Self::SubdualMissile,
        Self::SubdualVehicle,
        Self::SubdualBuilding,
        Self::SubdualUnresistable,
        Self::Microwave,
        Self::KillGarrisoned,
        Self::Status,
    ];
    pub const NAMES: [&'static str; 38] = [
        "EXPLOSION",
        "CRUSH",
        "ARMOR_PIERCING",
        "SMALL_ARMS",
        "GATTLING",
        "RADIATION",
        "FLAME",
        "LASER",
        "SNIPER",
        "POISON",
        "HEALING",
        "UNRESISTABLE",
        "WATER",
        "DEPLOY",
        "SURRENDER",
        "HACK",
        "KILL_PILOT",
        "PENALTY",
        "FALLING",
        "MELEE",
        "DISARM",
        "HAZARD_CLEANUP",
        "PARTICLE_BEAM",
        "TOPPLING",
        "INFANTRY_MISSILE",
        "AURORA_BOMB",
        "LAND_MINE",
        "JET_MISSILES",
        "STEALTHJET_MISSILES",
        "MOLOTOV_COCKTAIL",
        "COMANCHE_VULCAN",
        "SUBDUAL_MISSILE",
        "SUBDUAL_VEHICLE",
        "SUBDUAL_BUILDING",
        "SUBDUAL_UNRESISTABLE",
        "MICROWAVE",
        "KILL_GARRISONED",
        "STATUS",
    ];
    pub fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .position(|n| n.eq_ignore_ascii_case(name))
            .map(|i| Self::ALL[i])
    }
}
