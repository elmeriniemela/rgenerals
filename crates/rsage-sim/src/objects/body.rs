//! `BodyDamageType`: an ActiveBody's damage state follows its health ratio
//! (`calcDamageState`); the locomotor's damaged values apply from the GameData
//! `MovementPenaltyDamageState`. See docs/OBJECTS.md#damage-states.
use super::*;

/// `BodyDamageType`, ordered from better to worse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BodyDamage {
    Pristine,
    Damaged,
    ReallyDamaged,
    Rubble,
}
/// GameData `UnitDamagedThreshold`, `UnitReallyDamagedThreshold` and
/// `MovementPenaltyDamageState`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyRules {
    pub damaged: f32,
    pub really_damaged: f32,
    pub movement_penalty: BodyDamage,
}
impl Default for BodyRules {
    /// GlobalData's defaults.
    fn default() -> Self {
        Self {
            damaged: 0.5,
            really_damaged: 0.1,
            movement_penalty: BodyDamage::ReallyDamaged,
        }
    }
}

impl World {
    pub fn set_body_rules(&mut self, rules: BodyRules) -> Result<(), String> {
        if self.tick != 0 || !(0.0..=1.0).contains(&rules.damaged) {
            return Err("body rules are set before the first frame".into());
        }
        self.body_rules = rules;
        Ok(())
    }
    /// `ActiveBody::setInitialHealth` (a map object's `objectInitialHealth`): the
    /// percentage of the body's InitialHealth; an InactiveBody ignores it.
    pub fn set_initial_health(&mut self, id: u32, percent: i32) -> Result<(), String> {
        let index = self
            .index(id)
            .ok_or("initial health of an unknown object")?;
        if self.tick != 0 {
            return Err("initial health is set before the first frame".into());
        }
        let o = self.objects[index].as_ref().unwrap();
        if !o.has_body {
            return Ok(());
        }
        let t = &self.templates[o.template];
        let initial = t
            .definitions
            .as_ref()
            .map(|d| d.initial_health)
            .or_else(|| {
                t.modules.iter().find_map(|m| match &m.data {
                    ModuleData::ActiveBody { initial_health, .. } => Some(*initial_health),
                    _ => None,
                })
            });
        let Some(initial) = initial else {
            return Ok(());
        };
        let o = self.objects[index].as_mut().unwrap();
        o.actor.health = (percent as f32 / 100.0 * initial).clamp(0.0, o.max_health);
        Ok(())
    }
    /// `getDamageState`: an InactiveBody is always pristine.
    pub(super) fn damage_state(&self, o: &Object) -> BodyDamage {
        if !o.has_body {
            return BodyDamage::Pristine;
        }
        let ratio = o.actor.health / o.max_health;
        let r = &self.body_rules;
        if ratio > r.damaged {
            BodyDamage::Pristine
        } else if ratio > r.really_damaged {
            BodyDamage::Damaged
        } else if ratio > 0.0 {
            BodyDamage::ReallyDamaged
        } else {
            BodyDamage::Rubble
        }
    }
    /// `!IS_CONDITION_BETTER(state, MovementPenaltyDamageState)`: the locomotor's
    /// damaged speed, turn rate, acceleration and lift apply.
    pub(super) fn movement_damaged(&self, id: u32) -> bool {
        self.object(id)
            .is_some_and(|o| self.damage_state(o) >= self.body_rules.movement_penalty)
    }
}
