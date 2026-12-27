//! Upgrade templates (`UpgradeCenter`), the per-player upgrade sets and the
//! `UpgradeMux` trigger rule shared by every upgrade module. World effects live in
//! `objects/upgrade.rs`; see docs/UPGRADES.md.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// One `Upgrade` definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub name: String,
    /// `BuildTime` in seconds and `BuildCost`.
    pub seconds: f32,
    pub cost: i32,
    /// `Type = PLAYER` (the default); `OBJECT` upgrades belong to one object.
    pub player: bool,
    /// `AcademyClassify` ACT_UPGRADE_RADAR.
    #[serde(default)]
    pub academy_radar: bool,
}

/// `UpgradeMuxData`: which upgrades trigger a module and which forbid it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    pub triggered_by: Vec<String>,
    pub conflicts_with: Vec<String>,
    pub removes: Vec<String>,
    pub requires_all: bool,
}
impl Trigger {
    /// `UpgradeMux::wouldUpgrade` for the completed names `keys` (names that are not
    /// upgrade templates never match).
    pub fn would_upgrade(&self, keys: &BTreeSet<String>, known: impl Fn(&str) -> bool) -> bool {
        let activation: Vec<&String> = self.triggered_by.iter().filter(|n| known(n)).collect();
        if activation.is_empty() || keys.is_empty() {
            return false;
        }
        if self
            .conflicts_with
            .iter()
            .any(|n| known(n) && keys.contains(n))
        {
            return false;
        }
        if self.requires_all {
            activation.iter().all(|n| keys.contains(*n))
        } else {
            activation.iter().any(|n| keys.contains(*n))
        }
    }
    /// `UpgradeMux::testUpgradeConditions`: no conflicting name completed, and the
    /// TriggeredBy names (any, or all with RequiresAllTriggers) when there are some.
    /// Unlike `would_upgrade`, a module without triggers passes.
    pub fn test_conditions(&self, keys: &BTreeSet<String>, known: impl Fn(&str) -> bool) -> bool {
        if self
            .conflicts_with
            .iter()
            .any(|n| known(n) && keys.contains(n))
        {
            return false;
        }
        let activation: Vec<&String> = self.triggered_by.iter().filter(|n| known(n)).collect();
        if activation.is_empty() {
            true
        } else if self.requires_all {
            activation.iter().all(|n| keys.contains(*n))
        } else {
            activation.iter().any(|n| keys.contains(*n))
        }
    }
}

/// What a module does when it fires.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    /// `MaxHealthUpgrade`: `AddMaxHealth` with `ChangeType` (0 same current health,
    /// 1 preserve ratio, 2 add current health too, 3 fully heal).
    MaxHealth { add: f32, change: u8 },
    /// `ExperienceScalarUpgrade`: `AddXPScalar`.
    ExperienceScalar { add: f32 },
    /// `PowerPlantUpgrade`: the owner's energy production gains the template's
    /// `EnergyBonus` (`Player::addPowerBonus`) until the object is deleted.
    PowerPlant,
    /// `WeaponSetUpgrade`: WEAPONSET_PLAYER_UPGRADE.
    WeaponSet,
    /// `ArmorUpgrade`: ARMORSET_PLAYER_UPGRADE.
    ArmorSet,
    /// `UnpauseSpecialPowerUpgrade`.
    UnpausePower { power: String },
    /// `ObjectCreationUpgrade`: the OCL at the object.
    ObjectCreation { ocl: String },
    /// `CommandSetUpgrade`: `CommandSet`, or `CommandSetAlt` with `TriggerAlt` complete.
    CommandSet {
        set: String,
        trigger_alt: Option<String>,
        set_alt: Option<String>,
    },
    /// `WeaponBonusUpgrade`: WEAPONBONUSCONDITION_PLAYER_UPGRADE.
    WeaponBonus,
    /// `StealthUpgrade`: OBJECT_STATUS_CAN_STEALTH.
    Stealth,
    /// `LocomotorSetUpgrade`: SET_NORMAL_UPGRADED takes over.
    LocomotorSet,
    /// `RadarUpgrade`: `Player::addRadar` while the object lives, and `extendRadar`
    /// on the object's RadarUpdate (its RadarExtendTime in frames).
    Radar {
        disable_proof: bool,
        #[serde(default)]
        extend_time: Option<f32>,
    },
    /// `GrantScienceUpgrade`.
    GrantScience { science: String },
    /// `CostModifierUpgrade`: `Player::addKindOfProductionCostChange` while the object lives.
    CostModifier { kinds: Vec<String>, percent: f32 },
    /// `PassengersFireUpgrade`.
    PassengersFire,
    /// `ReplaceObjectUpgrade`: `ReplaceObject` takes this object's place.
    ReplaceObject { object: String },
    /// `SubObjectsUpgrade`: persistent drawable overrides, shows before hides.
    SubObjects {
        show: Vec<String>,
        hide: Vec<String>,
    },
    /// `ModelConditionUpgrade`: `setModelConditionState(ConditionFlag)`.
    ModelCondition { flag: String },
    /// `StatusBitsUpgrade`: `setStatus(StatusToSet)`, then `clearStatus(StatusToClear)`
    /// (the statuses this port tracks as object state: HIJACKED and REPULSOR).
    StatusBits {
        set: Vec<String>,
        clear: Vec<String>,
    },
    /// `ActiveShroudUpgrade`: `setShroudRange(NewShroudRange)`.
    ActiveShroud { range: f32 },
    /// A module type that is not ported.
    Unported { name: String },
}

/// `Player::m_upgradesCompleted` and `m_upgradesInProgress`.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct PlayerState {
    pub completed: BTreeSet<String>,
    pub in_production: BTreeSet<String>,
}
