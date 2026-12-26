//! Veterancy: `ExperienceTracker` thresholds, the global `WeaponBonusSet` and
//! `HealthBonus_*` data, and `Weapon::computeBonus`'s accumulation. World effects
//! (kill credit, level changes, weapon timers) live in `objects/veterancy.rs`.
use serde::{Deserialize, Serialize};

pub const LEVEL_COUNT: usize = 4;
pub const REGULAR: u8 = 0;

/// `WeaponBonus::Field`.
pub const DAMAGE: usize = 0;
pub const RADIUS: usize = 1;
pub const RANGE: usize = 2;
pub const RATE_OF_FIRE: usize = 3;
pub const PRE_ATTACK: usize = 4;
pub const FIELDS: usize = 5;

/// One `WeaponBonus`: multipliers that start at 1.0.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Bonus(pub [f32; FIELDS]);
impl Default for Bonus {
    fn default() -> Self {
        Self([1.0; FIELDS])
    }
}
impl Bonus {
    pub fn field(&self, field: usize) -> f32 {
        self.0[field]
    }
    /// `WeaponBonus::appendBonuses`: bonuses add, relative to 1.0.
    pub fn append_to(&self, bonus: &mut Bonus) {
        for (b, this) in bonus.0.iter_mut().zip(self.0) {
            *b += this - 1.0;
        }
    }
}

/// A `WeaponBonusSet`: one `Bonus` per condition, indexed like `TheWeaponBonusNames`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BonusSet(pub Vec<Bonus>);
impl BonusSet {
    /// `WeaponBonusSet::appendBonuses` for the condition bits in `flags`.
    pub fn append_bonuses(&self, flags: u32, bonus: &mut Bonus) {
        if flags == 0 {
            return;
        }
        for (i, b) in self.0.iter().enumerate() {
            if flags & (1 << i) != 0 {
                b.append_to(bonus);
            }
        }
    }
}

/// Global veterancy data (GameData `WeaponBonus` lines and `HealthBonus_*`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rules {
    pub weapon_bonus: BonusSet,
    /// Bit positions of the VETERAN, ELITE and HERO conditions.
    pub condition_bits: [u32; 3],
    /// `m_healthBonus` by level (regular is 1.0).
    pub health: [f32; LEVEL_COUNT],
    /// `m_soloPlayerHealthBonusForDifficulty` ([human, computer][easy, normal, hard]):
    /// GameData `HumanSoloPlayerHealthBonus_*` and `AISoloPlayerHealthBonus_*`.
    pub solo_health: [[f32; 3]; 2],
    /// Bit positions of the SOLO_HUMAN_* and SOLO_AI_* conditions, in that order.
    pub solo_bits: [[u32; 3]; 2],
}
impl Rules {
    /// Weapon bonus condition flags an object of `level` holds.
    pub fn flags(&self, level: u8) -> u32 {
        match level {
            1..=3 => 1 << self.condition_bits[usize::from(level) - 1],
            _ => 0,
        }
    }
    /// `Weapon::computeBonus` without containers: global set then the weapon's own.
    pub fn compute(&self, flags: u32, extra: Option<&BonusSet>) -> Bonus {
        let mut bonus = Bonus::default();
        self.weapon_bonus.append_bonuses(flags, &mut bonus);
        if let Some(extra) = extra {
            extra.append_bonuses(flags, &mut bonus);
        }
        bonus
    }
}

/// The experience fields of a `ThingTemplate`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Experience {
    pub required: [i32; LEVEL_COUNT],
    pub value: [i32; LEVEL_COUNT],
    /// `SkillPointValue`; None uses `value` (USE_EXP_VALUE_FOR_SKILL_VALUE).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_points: Option<[i32; LEVEL_COUNT]>,
    /// `IsTrainable`: only trainable objects gain levels.
    pub trainable: bool,
}

impl Experience {
    /// `ThingTemplate::getSkillPointValue`.
    pub fn skill(&self, level: usize) -> i32 {
        self.skill_points.map_or(self.value[level], |s| s[level])
    }
}

/// Level for `experience` points (the `ExperienceTracker::addExperiencePoints` loop).
pub fn level_for(required: &[i32; LEVEL_COUNT], experience: i32) -> u8 {
    let mut index = 0;
    while index + 1 < LEVEL_COUNT && experience >= required[index + 1] {
        index += 1;
    }
    index as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bonuses_add_relative_to_one_and_levels_follow_thresholds() {
        let mut veteran = Bonus::default();
        veteran.0[RATE_OF_FIRE] = 1.2;
        veteran.0[DAMAGE] = 1.1;
        let rules = Rules {
            weapon_bonus: BonusSet(vec![Bonus::default(), veteran]),
            condition_bits: [1, 1, 1],
            health: [1.0, 1.2, 1.3, 1.5],
            solo_health: [[1.0; 3]; 2],
            solo_bits: [[0; 3]; 2],
        };
        let bonus = rules.compute(rules.flags(1), None);
        assert_eq!(bonus.field(RATE_OF_FIRE), 1.0 + (1.2 - 1.0));
        assert_eq!(rules.compute(0, None), Bonus::default());
        assert_eq!(level_for(&[0, 40, 60, 120], 39), 0);
        assert_eq!(level_for(&[0, 40, 60, 120], 60), 2);
        assert_eq!(level_for(&[0, 40, 60, 120], 9999), 3);
    }
}
