//! Weapon-set definitions and the host report types shared by scenarios and clients.
//! Timing/damage translations derive from EA's Weapon.cpp, Armor.cpp and ActiveBody.cpp.
//! See docs/LICENSE.md, docs/NOTICE.md and docs/ATTACK.md for scope and attribution.
use crate::geometry;
use serde::{Deserialize, Serialize};

pub const RULES: &str = "zero_hour_1_04_source_subset_v1";

/// One `WeaponTemplateSet` the object world can fire: its PRIMARY, SECONDARY and
/// TERTIARY weapons (`m_template`), the weapon-choice data and the set's own fields.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definitions {
    pub unit: String,
    /// The slots that fire; the lead slot (PRIMARY, else the first named slot) always
    /// does. A named slot outside the ported subset only takes part in weapon choice.
    pub slots: [Option<SlotWeapon>; 3],
    /// Weapon choice over every named slot, when the set names more than one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_slots: Option<[Option<crate::weapon_set::Candidate>; 3]>,
    pub excluded_modules: Vec<String>,
    /// `WeaponLockSharedAcrossSets`: switching to this set keeps the weapon lock.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub weapon_lock_shared: bool,
    /// ShareWeaponReloadTime: firing and clip reload delays apply to every slot.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reload_time_shared: bool,
}
/// The firing data of one weapon slot (`WeaponTemplate`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotWeapon {
    pub weapon: String,
    pub damage: f32,
    pub damage_type: crate::damage_types::DamageType,
    pub delay_frames: u32,
    pub reload_frames: u32,
    pub clip_size: u32,
    pub pre_attack_delay: u32,
    pub pre_attack_per_clip: bool,
    pub pre_attack_per_attack: bool,
    #[serde(default)]
    pub leech_range: bool,
    #[serde(default)]
    pub scatter_targets: Vec<[f32; 2]>,
    pub request_assist_range: f32,
    /// `ContinueAttackRange`: a disarming weapon moves on to the next mine within
    /// this distance of the first.
    #[serde(default)]
    pub continue_attack_range: f32,
    pub death_type: String,
    pub projectile: Option<crate::projectile::Weapon>,
    pub blast: Option<crate::projectile::Weapon>,
    pub blast_at_self: bool,
    pub delay_max: u32,
    pub anti: u32,
    pub bonus: Option<crate::veterancy::BonusSet>,
    pub range: Option<geometry::RangeDefinition>,
    pub auto_reload_when_idle: u32,
    /// CapableOfFollowingWaypoints (findWaypointFollowingCapableWeapon).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follows_waypoints: bool,
    /// `ContinuousFireOne` / `ContinuousFireTwo`: consecutive shots that reach
    /// CONTINUOUS_FIRE_MEAN / FAST (INT_MAX when unset).
    #[serde(default = "no_continuous_fire")]
    pub continuous_fire: [i32; 2],
    /// `ContinuousFireCoast` in frames: how long past the next possible shot the
    /// spin-up holds without firing.
    #[serde(default)]
    pub continuous_fire_coast: u32,
    pub aim_delta: f32,
    pub return_to_base: bool,
    #[serde(default)]
    pub shows_ammo_pips: bool,
    #[serde(default)]
    pub damage_status: Option<String>,
    /// `WeaponSpeed` (per frame) of a weapon without a projectile or laser: its damage
    /// lands once the shot has crossed the distance (`WeaponStore::setDelayedDamage`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_speed: Option<f32>,
    /// A laser's `ScatterRadius` and `ScatterRadiusVsInfantry`: a draw past its damage
    /// radius misses the victim and burns the ground instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laser_scatter: Option<[f32; 2]>,
    /// `FireOCL` / `VeterancyFireOCL` by the shooter's veterancy level: created at the
    /// shooter with every shot (`Weapon::privateFireWeapon`).
    #[serde(default, skip_serializing_if = "no_fire_ocl")]
    pub fire_ocl: [Option<String>; 4],
    /// `AllowAttackGarrisonedBldgs` (or SURRENDER damage).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub attack_garrisoned: bool,
}
fn no_continuous_fire() -> [i32; 2] {
    [i32::MAX; 2]
}
impl Definitions {
    /// Whether slot `slot` holds a weapon (`m_weapons[slot]`), firing or not: a
    /// non-damaging one such as the demo trap's DummyWeapon modes counts.
    pub fn has_slot(&self, slot: usize) -> bool {
        self.slots.get(slot).is_some_and(Option::is_some)
            || self
                .weapon_slots
                .as_ref()
                .and_then(|s| s.get(slot))
                .is_some_and(Option::is_some)
    }
    /// The firing data of weapon slot `slot` (0 = PRIMARY), if it fires.
    pub fn slot(&self, slot: usize) -> Option<SlotWeapon> {
        self.slots.get(slot)?.clone()
    }
    /// The weapon of slot `slot`, if it fires.
    pub fn weapon(&self, slot: usize) -> Option<&SlotWeapon> {
        self.slots.get(slot)?.as_ref()
    }
    /// The lead slot: PRIMARY, else the first slot that fires.
    pub fn lead_slot(&self) -> usize {
        self.slots.iter().position(Option::is_some).unwrap_or(0)
    }
    /// The lead slot's weapon (every loaded set has one).
    pub fn lead(&self) -> &SlotWeapon {
        self.slots
            .iter()
            .flatten()
            .next()
            .expect("a weapon set fires at least one slot")
    }
    /// The range of weapon slot `slot`.
    pub fn slot_range(&self, slot: usize) -> Option<&geometry::RangeDefinition> {
        self.weapon(slot)?.range.as_ref()
    }
}
fn no_fire_ocl(ocl: &[Option<String>; 4]) -> bool {
    ocl.iter().all(Option::is_none)
}
impl SlotWeapon {
    /// The numeric domain the object world supports (`WeaponTemplate` allows zero
    /// damage: a projectile or a suicide does the harm).
    pub fn validate(&self) -> Result<(), String> {
        if self.range.as_ref().is_some_and(|r| !r.validate())
            || !self.damage.is_finite()
            || self.damage < 0.0
            || !self.damage_type.supported_health_damage()
            || self.clip_size > i32::MAX as u32
            || self.delay_frames >= 1 << 30
            || self.reload_frames >= 1 << 30
        {
            return Err("unsupported weapon numeric domain".into());
        }
        Ok(())
    }
}
impl Definitions {
    pub fn validate(&self) -> Result<(), String> {
        if self.slots.iter().all(Option::is_none) {
            return Err("a weapon set fires at least one slot".into());
        }
        for w in self.slots.iter().flatten() {
            w.validate()?;
        }
        // A spray (PrimaryDamage 0, secondary radius damage only) is a weapon too.
        if self.weapon_slots.as_ref().is_some_and(|slots| {
            slots
                .iter()
                .flatten()
                .any(|candidate| !candidate.damage.is_finite() || candidate.damage < 0.0)
        }) {
            return Err("unsupported weapon numeric domain".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Actor {
    pub id: u32,
    pub player: u32,
    pub health: f32,
    pub ammo: u32,
    pub ready_at: u32,
    pub target: Option<u32>,
    pub shots: u32,
    pub death_tick: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Event {
    pub tick: u32,
    pub source: u32,
    pub target: u32,
    pub damage: f32,
    pub clipped_damage: f32,
    pub health: f32,
    pub died: bool,
}
