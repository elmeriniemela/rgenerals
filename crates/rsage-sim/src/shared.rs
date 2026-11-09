//! Weapon/body definitions and the host report types shared by scenarios and clients.
//! Timing/damage translations derive from EA's Weapon.cpp, Armor.cpp and ActiveBody.cpp.
//! See docs/LICENSE.md, docs/NOTICE.md and docs/ATTACK.md for scope and attribution.
use crate::geometry;
use serde::{Deserialize, Serialize};

pub const RULES: &str = "zero_hour_1_04_source_subset_v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definitions {
    pub unit: String,
    pub weapon: String,
    pub armor: String,
    pub max_health: f32,
    pub initial_health: f32,
    pub damage: f32,
    pub damage_type: crate::damage_types::DamageType,
    pub armor_table: crate::armor::ArmorTable,
    pub delay_frames: u32,
    pub reload_frames: u32,
    pub clip_size: u32,
    /// `PreAttackDelay` in frames and whether `PreAttackType` is PER_CLIP or
    /// PER_ATTACK (else PER_SHOT).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub pre_attack_delay: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pre_attack_per_clip: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pre_attack_per_attack: bool,
    /// `RequestAssistRange`: on firing, equal objects this close are asked to assist.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub request_assist_range: f32,
    /// `DeathType` dealt by this weapon (TheDeathNames).
    #[serde(default = "normal_death", skip_serializing_if = "is_normal_death")]
    pub death_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_slots: Option<[Option<crate::weapon_set::Candidate>; 3]>,
    /// ProjectileObject weapons: the shell is launched and damages on detonation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projectile: Option<crate::projectile::Weapon>,
    /// `dealDamageInternal` of a weapon without a projectile: radius or suicide data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blast: Option<crate::projectile::Weapon>,
    /// `DamageDealtAtSelfPosition`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blast_at_self: bool,
    /// The top of a `DelayBetweenShots` range, drawn per shot.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub delay_max: u32,
    /// `m_antiMask` of the (primary) weapon; the template default is ANTI_GROUND.
    #[serde(default = "default_anti")]
    pub anti: u32,
    /// The weapon's own `WeaponBonus` lines (`WeaponTemplate::m_extraBonus`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bonus: Option<crate::veterancy::BonusSet>,
    pub excluded_modules: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<geometry::RangeDefinition>,
    /// `AutoReloadWhenIdle` in frames (FiringTracker's forced reload; 0 = never).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub auto_reload_when_idle: u32,
    /// `AcceptableAimDelta` in radians.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub aim_delta: f32,
    /// `AutoReloadsClip = RETURN_TO_BASE`: an empty clip stays OUT_OF_AMMO.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub return_to_base: bool,
    /// `DamageStatusType`: the object status a STATUS hit sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_status: Option<String>,
    /// SECONDARY and TERTIARY weapons in the ported subset (others only take part
    /// in weapon choice).
    #[serde(default, skip_serializing_if = "no_extra_weapons")]
    pub extra_weapons: [Option<SlotWeapon>; 2],
    /// `WeaponLockSharedAcrossSets`: switching to this set keeps the weapon lock.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub weapon_lock_shared: bool,
    /// ShareWeaponReloadTime: firing and clip reload delays apply to every slot.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reload_time_shared: bool,
    /// The primary weapon's `AllowAttackGarrisonedBldgs` (or SURRENDER damage).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub attack_garrisoned: bool,
}
fn no_extra_weapons(v: &[Option<SlotWeapon>; 2]) -> bool {
    v.iter().all(Option::is_none)
}
/// The firing data of one weapon slot (`WeaponTemplate`), as `Definitions` flattens
/// it for the PRIMARY weapon.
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
    pub request_assist_range: f32,
    pub death_type: String,
    pub projectile: Option<crate::projectile::Weapon>,
    pub blast: Option<crate::projectile::Weapon>,
    pub blast_at_self: bool,
    pub delay_max: u32,
    pub anti: u32,
    pub bonus: Option<crate::veterancy::BonusSet>,
    pub range: Option<geometry::RangeDefinition>,
    pub auto_reload_when_idle: u32,
    pub aim_delta: f32,
    pub return_to_base: bool,
    #[serde(default)]
    pub damage_status: Option<String>,
}
impl SlotWeapon {
    /// The flattened weapon part of `d`.
    pub fn of(d: &Definitions) -> Self {
        Self {
            weapon: d.weapon.clone(),
            damage: d.damage,
            damage_type: d.damage_type,
            delay_frames: d.delay_frames,
            reload_frames: d.reload_frames,
            clip_size: d.clip_size,
            pre_attack_delay: d.pre_attack_delay,
            pre_attack_per_clip: d.pre_attack_per_clip,
            pre_attack_per_attack: d.pre_attack_per_attack,
            request_assist_range: d.request_assist_range,
            death_type: d.death_type.clone(),
            projectile: d.projectile.clone(),
            blast: d.blast.clone(),
            blast_at_self: d.blast_at_self,
            delay_max: d.delay_max,
            anti: d.anti,
            bonus: d.bonus.clone(),
            range: d.range.clone(),
            auto_reload_when_idle: d.auto_reload_when_idle,
            aim_delta: d.aim_delta,
            return_to_base: d.return_to_base,
            damage_status: d.damage_status.clone(),
        }
    }
}
impl Definitions {
    /// The firing data of weapon slot `slot` (0 = PRIMARY), if it fires.
    pub fn slot(&self, slot: usize) -> Option<SlotWeapon> {
        if slot == 0 {
            Some(SlotWeapon::of(self))
        } else {
            self.extra_weapons.get(slot - 1)?.clone()
        }
    }
    /// The range of weapon slot `slot`.
    pub fn slot_range(&self, slot: usize) -> Option<&geometry::RangeDefinition> {
        if slot == 0 {
            self.range.as_ref()
        } else {
            self.extra_weapons.get(slot - 1)?.as_ref()?.range.as_ref()
        }
    }
}
fn is_zero_f32(v: &f32) -> bool {
    *v == 0.0
}
fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}
fn normal_death() -> String {
    "NORMAL".into()
}
fn is_normal_death(v: &String) -> bool {
    v == "NORMAL"
}
fn default_anti() -> u32 {
    crate::weapon_set::ANTI_GROUND
}
impl Definitions {
    pub fn validate(&self) -> Result<(), String> {
        if self.range.as_ref().is_some_and(|r| !r.validate())
            || !self.max_health.is_finite()
            || self.max_health <= 0.0
            || !self.initial_health.is_finite()
            || self.initial_health <= 0.0
            || self.initial_health > self.max_health
            || !self.damage.is_finite()
            || self.damage <= 0.0
            || !self.damage_type.supported_health_damage()
            || !self.armor_table.validate()
            || self
                .armor_table
                .0
                .iter()
                .any(|v| !(self.damage * v).is_finite())
            || self.clip_size > i32::MAX as u32
            || self.delay_frames > 1_000_000
            || self.reload_frames > 1_000_000
            || self.weapon_slots.as_ref().is_some_and(|slots| {
                slots[0].as_ref().is_none_or(|primary| {
                    primary.damage != self.damage || primary.damage_type != self.damage_type
                }) || slots
                    .iter()
                    .flatten()
                    // A spray (PrimaryDamage 0, secondary radius damage only) is a weapon too.
                    .any(|candidate| !candidate.damage.is_finite() || candidate.damage < 0.0)
            })
        {
            return Err("unsupported weapon/body numeric domain".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub schema_version: u32,
    pub scope: String,
    pub rules: String,
    pub content_fingerprint: String,
    pub seed: u32,
    pub tick_limit: u32,
    pub actors: Vec<ActorSetup>,
    #[serde(default)]
    pub assertions: Vec<Assertion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub positions: Option<Vec<geometry::Placement>>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActorSetup {
    pub id: u32,
    pub player: u32,
    pub unit: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Assertion {
    Health { actor: u32, value: f32 },
    DeathTick { actor: u32, tick: u32 },
    Shots { actor: u32, count: u32 },
}
#[derive(Debug, Clone, PartialEq, Serialize)]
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
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Event {
    pub tick: u32,
    pub source: u32,
    pub target: u32,
    pub damage: f32,
    pub clipped_damage: f32,
    pub health: f32,
    pub died: bool,
}
