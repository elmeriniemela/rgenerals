//! WeaponSet::chooseBestWeaponForTarget's default-set damage preference.
//! The current supported target masks are ground and airborne; unsupported
//! projectile slots may be chosen but are never fired by the core.
use crate::armor::ArmorTable;
use crate::damage_types::DamageType;
use serde::{Deserialize, Serialize};

/// `WEAPON_ANTI_*` bits (Weapon.h): what a weapon may target.
pub const ANTI_AIRBORNE_VEHICLE: u32 = 0x01;
pub const ANTI_GROUND: u32 = 0x02;
pub const ANTI_PROJECTILE: u32 = 0x04;
pub const ANTI_SMALL_MISSILE: u32 = 0x08;
pub const ANTI_MINE: u32 = 0x10;
pub const ANTI_AIRBORNE_INFANTRY: u32 = 0x20;
pub const ANTI_BALLISTIC_MISSILE: u32 = 0x40;
pub const ANTI_PARACHUTE: u32 = 0x80;

/// `WeaponSetType` bits (`WeaponSetFlags::s_bitNameList` order).
pub const WEAPONSET_VETERAN: u32 = 0;
pub const WEAPONSET_ELITE: u32 = 1;
pub const WEAPONSET_HERO: u32 = 2;
pub const WEAPONSET_PLAYER_UPGRADE: u32 = 3;
pub const WEAPONSET_CRATEUPGRADE_ONE: u32 = 4;
pub const WEAPONSET_CRATEUPGRADE_TWO: u32 = 5;
pub const WEAPONSET_CARBOMB: u32 = 7;
pub const WEAPONSET_MINE_CLEARING_DETAIL: u32 = 8;
pub const WEAPONSET_RIDER1: u32 = 9;

/// `TheWeaponSetTypeToModelConditionTypeMap`: the model condition each weapon set
/// flag mirrors into the drawable (hijack, car bomb and mine clearing have none).
const MODEL_CONDITIONS: [Option<&str>; 17] = [
    Some("WEAPONSET_VETERAN"),
    Some("WEAPONSET_ELITE"),
    Some("WEAPONSET_HERO"),
    Some("WEAPONSET_PLAYER_UPGRADE"),
    Some("WEAPONSET_CRATEUPGRADE_ONE"),
    Some("WEAPONSET_CRATEUPGRADE_TWO"),
    None,
    None,
    None,
    Some("RIDER1"),
    Some("RIDER2"),
    Some("RIDER3"),
    Some("RIDER4"),
    Some("RIDER5"),
    Some("RIDER6"),
    Some("RIDER7"),
    Some("RIDER8"),
];

/// The model conditions an object's weapon set flags set (`Object::setWeaponSetFlag`).
pub fn model_conditions(flags: u32) -> impl Iterator<Item = &'static str> {
    MODEL_CONDITIONS
        .iter()
        .enumerate()
        .filter(move |&(bit, _)| flags & (1 << bit) != 0)
        .filter_map(|(_, c)| *c)
}

/// One `WeaponTemplateSet` of a template: its Conditions bits and its weapons.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetSpec {
    pub conditions: u32,
    /// None for a set without weapons, or for one outside the ported subset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definitions: Option<crate::Definitions>,
    /// Why a set that names weapons is outside the ported subset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unported: Option<String>,
}

/// `SparseMatchFinder::findBestInfoSlow` over sets' Conditions: the most matching
/// yes bits, then the fewest yes bits the flags lack; the first set wins ties. None
/// only without sets.
pub fn best_match(conditions: impl IntoIterator<Item = u32>, flags: u32) -> Option<usize> {
    let (mut result, mut best_yes, mut best_extraneous) = (None, 0, 999);
    for (index, yes) in conditions.into_iter().enumerate() {
        let matched = (flags & yes).count_ones();
        let extraneous = (!flags & yes).count_ones();
        if matched > best_yes || (matched >= best_yes && extraneous < best_extraneous) {
            (result, best_yes, best_extraneous) = (Some(index), matched, extraneous);
        }
    }
    result
}

/// `findBestInfoSlow` over a model draw's named condition states that follow its
/// (empty) default state: the index of the state with the most held conditions, then
/// the fewest unheld ones (the earlier wins ties); None keeps the default state.
pub fn best_state<'a>(
    states: impl IntoIterator<Item = &'a [String]>,
    held: &[&str],
) -> Option<usize> {
    let (mut result, mut best_yes, mut best_extraneous) = (None, 0, 0);
    for (index, conditions) in states.into_iter().enumerate() {
        let matched = conditions
            .iter()
            .filter(|c| held.contains(&c.as_str()))
            .count();
        let extraneous = conditions.len() - matched;
        if matched > best_yes || (matched >= best_yes && extraneous < best_extraneous) {
            (result, best_yes, best_extraneous) = (Some(index), matched, extraneous);
        }
    }
    result
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub damage: f32,
    pub damage_type: DamageType,
    /// The weapon's `WeaponAntiMaskType` bits (AntiGround, AntiAirborneVehicle, ...).
    pub anti: u32,
    /// `AutoChooseSources` bits by CommandSourceType (default: every source).
    #[serde(default = "every_source", skip_serializing_if = "is_every_source")]
    pub auto_choose: u32,
    /// `PreferredAgainst` kinds: such victims always prefer this slot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preferred: Vec<String>,
    /// `AllowAttackGarrisonedBldgs` or SURRENDER damage.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub attack_garrisoned: bool,
}
fn every_source() -> u32 {
    u32::MAX
}
fn is_every_source(v: &u32) -> bool {
    *v == u32::MAX
}
/// CommandSourceType values.
pub const FROM_PLAYER: u32 = 0;
pub const FROM_SCRIPT: u32 = 1;
pub const FROM_AI: u32 = 2;
pub const FROM_DOZER: u32 = 3;
/// `CMD_DEFAULT_SWITCH_WEAPON` (4) is tested as a mask, which is the FROM_AI bit.
const DEFAULT_SWITCH_AS_MASK: u32 = 4;

/// The victim's side of `ActiveBody::estimateDamage`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Victim<'a> {
    pub armor: Option<&'a ArmorTable>,
    /// `canBeSubdued`: a SubdualDamageCap.
    pub subduable: bool,
    /// An occupied garrison clear-building attacks reach.
    pub clearable_garrison: bool,
    /// A KINDOF_STRUCTURE under construction, which sniper damage never reaches.
    pub structure_under_construction: bool,
}
impl Victim<'_> {
    /// `WeaponTemplate::estimateWeaponTemplateDamage`'s garrison case (a weapon that
    /// may attack garrisons estimates a nominal 1 against an occupied one), then
    /// `ActiveBody::estimateDamage`: subdual needs a cap, KILL_GARRISONED an occupied
    /// garrison (a nominal 1), everything else the armor's adjustment.
    pub fn estimate(&self, damage_type: DamageType, amount: f32, attack_garrisoned: bool) -> f32 {
        if (attack_garrisoned || damage_type == DamageType::Surrender) && self.clearable_garrison {
            return 1.0;
        }
        if damage_type.is_subdual() && !self.subduable {
            return 0.0;
        }
        if damage_type == DamageType::KillGarrisoned {
            return if self.clearable_garrison { 1.0 } else { 0.0 };
        }
        if damage_type == DamageType::Sniper && self.structure_under_construction {
            return 0.0;
        }
        self.armor
            .map_or(amount, |armor| armor.adjust_damage(damage_type, amount))
    }
}

/// Backwards slot iteration and `>=` ties prefer PRIMARY. A ready weapon
/// outranks every unready candidate; a valid backup is selected if none is ready.
/// Slots whose AutoChooseSources exclude `source` are skipped (unless the
/// DEFAULT_SWITCH_WEAPON test, really the FROM_AI bit, passes); PreferredAgainst
/// victims magnify the damage and count the weapon ready. `isKindOfMulti` needs every
/// listed kind, so the Comanche missiles' `VEHICLE STRUCTURE` prefers nothing.
pub fn choose(
    slots: &[Option<Candidate>; 3],
    target: u32,
    victim: Victim,
    ready: [bool; 3],
    source: u32,
    victim_kinds: &[String],
) -> Option<usize> {
    let mut best_ready = None;
    let mut best_backup = None;
    let mut ready_damage = 0.0;
    let mut backup_damage = 0.0;
    for slot in (0..3).rev() {
        let Some(weapon) = &slots[slot] else { continue };
        if weapon.auto_choose & (1 << source) == 0
            && weapon.auto_choose & DEFAULT_SWITCH_AS_MASK == 0
        {
            continue;
        }
        if weapon.anti & target == 0 {
            continue;
        }
        let mut damage =
            victim.estimate(weapon.damage_type, weapon.damage, weapon.attack_garrisoned);
        if damage <= 0.0 && weapon.damage_type != DamageType::Unresistable {
            continue;
        }
        let mut is_ready = ready[slot];
        if !weapon.preferred.is_empty() && weapon.preferred.iter().all(|k| victim_kinds.contains(k))
        {
            // HUGE_DAMAGE; auto-reloading weapons are never OUT_OF_AMMO here.
            damage = 1e10;
            is_ready = true;
        }
        if is_ready {
            if damage >= ready_damage {
                ready_damage = damage;
                best_ready = Some(slot);
            }
        } else if damage >= backup_damage {
            backup_damage = damage;
            best_backup = Some(slot);
        }
    }
    best_ready.or(best_backup)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn best_match_prefers_most_yes_bits_then_fewest_missing_then_first() {
        let (vet, upgrade) = (1 << WEAPONSET_VETERAN, 1 << WEAPONSET_PLAYER_UPGRADE);
        let sets = [0, upgrade, vet, vet | upgrade];
        assert_eq!(best_match(sets, 0), Some(0));
        assert_eq!(best_match(sets, upgrade), Some(1));
        assert_eq!(best_match(sets, vet), Some(2));
        assert_eq!(best_match(sets, vet | upgrade), Some(3));
        // An unmatched flag keeps the closest set; equal sets resolve to the first.
        assert_eq!(best_match([0, upgrade], vet), Some(0));
        assert_eq!(best_match([upgrade, upgrade], upgrade), Some(0));
        // Only conditioned sets: the one missing the fewest bits.
        assert_eq!(best_match([vet | upgrade, upgrade], 0), Some(1));
        assert_eq!(best_match([], 0), None);
    }
    #[test]
    fn ready_weapon_wins_then_primary_breaks_equal_damage_ties() {
        let gun = Candidate {
            damage: 10.0,
            damage_type: DamageType::ComancheVulcan,
            anti: ANTI_GROUND,
            auto_choose: u32::MAX,
            preferred: vec![],
            attack_garrisoned: false,
        };
        let slots = [Some(gun.clone()), Some(gun.clone()), None];
        let armor = ArmorTable(vec![1.0; DamageType::ALL.len()]);
        assert_eq!(
            choose(
                &slots,
                ANTI_GROUND,
                Victim {
                    armor: Some(&armor),
                    ..Default::default()
                },
                [false, true, false],
                FROM_AI,
                &[]
            ),
            Some(1)
        );
        assert_eq!(
            choose(
                &slots,
                ANTI_GROUND,
                Victim {
                    armor: Some(&armor),
                    ..Default::default()
                },
                [true, true, false],
                FROM_AI,
                &[]
            ),
            Some(0)
        );
        assert_eq!(
            choose(
                &slots,
                ANTI_GROUND,
                Victim {
                    armor: Some(&armor),
                    ..Default::default()
                },
                [false, false, false],
                FROM_AI,
                &[]
            ),
            Some(0)
        );
        // AutoChooseSources NONE keeps a slot out; PreferredAgainst wins outright.
        let assist = Candidate {
            auto_choose: 0,
            ..gun.clone()
        };
        let preferred = Candidate {
            preferred: vec!["VEHICLE".into()],
            ..gun.clone()
        };
        let slots = [Some(gun), Some(assist), Some(preferred)];
        let kinds = ["VEHICLE".to_string()];
        assert_eq!(
            choose(
                &slots,
                ANTI_GROUND,
                Victim {
                    armor: Some(&armor),
                    ..Default::default()
                },
                [true, true, false],
                FROM_PLAYER,
                &kinds
            ),
            Some(2)
        );
        assert_eq!(
            choose(
                &slots,
                ANTI_GROUND,
                Victim {
                    armor: Some(&armor),
                    ..Default::default()
                },
                [true, true, true],
                FROM_PLAYER,
                &[]
            ),
            Some(0)
        );
        // Every PreferredAgainst kind must match: a structure is not VEHICLE STRUCTURE,
        // so the ready gun beats the reloading missiles.
        let missiles = Candidate {
            preferred: vec!["VEHICLE".into(), "STRUCTURE".into()],
            ..slots[0].clone().unwrap()
        };
        let slots = [slots[0].clone(), Some(missiles), None];
        assert_eq!(
            choose(
                &slots,
                ANTI_GROUND,
                Victim {
                    armor: Some(&armor),
                    ..Default::default()
                },
                [true, false, false],
                FROM_PLAYER,
                &["STRUCTURE".to_string()]
            ),
            Some(0)
        );
    }
}
