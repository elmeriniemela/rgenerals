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

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub damage: f32,
    pub damage_type: DamageType,
    pub anti_ground: bool,
    pub anti_air: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum Target {
    Ground,
    Air,
}

/// Backwards slot iteration and `>=` ties prefer PRIMARY. A ready weapon
/// outranks every unready candidate; a valid backup is selected if none is ready.
pub fn choose(
    slots: &[Option<Candidate>; 3],
    target: Target,
    armor: &ArmorTable,
    ready: [bool; 3],
) -> Option<usize> {
    let mut best_ready = None;
    let mut best_backup = None;
    let mut ready_damage = 0.0;
    let mut backup_damage = 0.0;
    for slot in (0..3).rev() {
        let Some(weapon) = slots[slot] else { continue };
        if !match target {
            Target::Ground => weapon.anti_ground,
            Target::Air => weapon.anti_air,
        } {
            continue;
        }
        let damage = armor.adjust_damage(weapon.damage_type, weapon.damage);
        if damage <= 0.0 && weapon.damage_type != DamageType::Unresistable {
            continue;
        }
        if ready[slot] {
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
    fn ready_weapon_wins_then_primary_breaks_equal_damage_ties() {
        let gun = Candidate {
            damage: 10.0,
            damage_type: DamageType::ComancheVulcan,
            anti_ground: true,
            anti_air: false,
        };
        let slots = [Some(gun), Some(gun), None];
        let armor = ArmorTable(vec![1.0; DamageType::ALL.len()]);
        assert_eq!(
            choose(&slots, Target::Ground, &armor, [false, true, false]),
            Some(1)
        );
        assert_eq!(
            choose(&slots, Target::Ground, &armor, [true, true, false]),
            Some(0)
        );
        assert_eq!(
            choose(&slots, Target::Ground, &armor, [false, false, false]),
            Some(0)
        );
    }
}
