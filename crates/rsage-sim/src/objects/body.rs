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
        self.apply_initial_health(index, percent);
        Ok(())
    }
    /// BodyModule::setIndestructible (the map's objectIndestructible): only an
    /// ActiveBody keeps the flag.
    pub fn set_indestructible(&mut self, id: u32) {
        if let Some(index) = self.index(id) {
            let o = self.objects[index].as_mut().unwrap();
            o.indestructible = o
                .modules
                .iter()
                .any(|m| matches!(m, ModuleData::ActiveBody { .. }));
            self.mirror_indestructible(index);
        }
    }
    /// Object::setScriptStatus from the map's objectEnabled, objectPowered,
    /// objectUnsellable and objectTargetable (setDisabled follows the first two).
    pub fn set_script_status(&mut self, id: u32, status: ScriptStatus) {
        if let Some(index) = self.index(id) {
            self.objects[index].as_mut().unwrap().script_status = status;
        }
    }
    /// ScriptActions::changeObjectPanelFlagForSingleObject: one of
    /// TheObjectFlagsNames. Enabled and Powered set DISABLED_SCRIPT_DISABLED and
    /// _UNDERPOWERED, with onDisabledEdge when the object's disabledness changes;
    /// Indestructible holds only on an ActiveBody; AI Recruitable needs an AI.
    pub(super) fn object_panel_flag(&mut self, id: u32, flag: &str, on: bool) {
        let Some(index) = self.index(id) else {
            return;
        };
        let now = self.tick;
        let was = self.objects[index].as_ref().unwrap().disabled(now);
        let o = self.objects[index].as_mut().unwrap();
        match flag {
            "Enabled" => o.script_status.disabled = !on,
            "Powered" => o.script_status.unpowered = !on,
            "Indestructible" => {
                o.indestructible = on
                    && o.modules
                        .iter()
                        .any(|m| matches!(m, ModuleData::ActiveBody { .. }));
                self.mirror_indestructible(index);
            }
            "Unsellable" => o.script_status.unsellable = on,
            "Selectable" => o.selectable = on,
            "AI Recruitable" => {
                if o.ai.is_some() {
                    o.unrecruitable = !on;
                }
            }
            "Player Targetable" => o.script_status.targetable = on,
            _ => {}
        }
        let is = self.objects[index].as_ref().unwrap().disabled(now);
        if was != is {
            self.disabled_power_edge(index, is);
            self.spy_vision_disabled_edge(index, is);
        }
    }
    /// `setInitialHealth` on a live object (an OCL creation's MinHealth/MaxHealth).
    pub(super) fn apply_initial_health(&mut self, index: usize, percent: i32) {
        let o = self.objects[index].as_ref().unwrap();
        if !o.has_body {
            return;
        }
        let initial = self.initial_health(o);
        let o = self.objects[index].as_mut().unwrap();
        o.actor.health = (percent as f32 / 100.0 * initial).clamp(0.0, o.max_health);
    }
    /// The object's body damage state (the drawable's DAMAGED/REALLY_DAMAGED condition).
    pub fn body_damage(&self, id: u32) -> Option<BodyDamage> {
        self.object(id).map(|o| self.damage_state(o))
    }
    /// `ActiveBody::calcDamageState` for a health and maximum (a fogged ghost's frozen
    /// health).
    pub fn damage_state_at(&self, health: f32, maximum: f32) -> BodyDamage {
        self.calc_damage_state(health, maximum)
    }
    /// `getDamageState`: an InactiveBody is always pristine.
    pub(super) fn damage_state(&self, o: &Object) -> BodyDamage {
        if !o.has_body {
            return BodyDamage::Pristine;
        }
        self.calc_damage_state(o.actor.health, o.max_health)
    }
    /// `ActiveBody::calcDamageState`.
    pub(super) fn calc_damage_state(&self, health: f32, maximum: f32) -> BodyDamage {
        let ratio = health / maximum;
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
    /// attemptDamage/attemptHealing's `onBodyDamageStateChange` for the damage modules
    /// (TransitionDamageFX): recorded for the client when the state changed. Health
    /// changed through `internalChangeHealth` alone (construction) records nothing.
    pub(super) fn body_state_changed(
        &mut self,
        index: usize,
        before: f32,
        maximum: f32,
    ) -> Option<BodyDamage> {
        let o = self.objects[index].as_ref().unwrap();
        if !o.has_body {
            return None;
        }
        let old = self.calc_damage_state(before, maximum);
        let new = self.damage_state(o);
        if old == new {
            return None;
        }
        let (id, template) = (o.actor.id, o.template);
        let mut transform = self.object_transform(id).unwrap_or(crate::matrix::IDENTITY);
        transform.0[0][3] = o.position[0];
        transform.0[1][3] = o.position[1];
        transform.0[2][3] = o.position[2];
        self.transitions.push(Transition {
            damage_type: o.last_damage_type,
            object: id,
            template,
            old,
            new,
            transform,
        });
        self.landmark_state_changed(index, new);
        self.overlord_damage_state(index, new);
        self.warehouse_crippling_state_changed(index, old, new);
        Some(new)
    }
    /// `OverlordContain::onBodyDamageStateChange`: short of rubble, a lone rider (the
    /// carried turret or bunker) takes the carrier's state through
    /// `ActiveBody::setDamageState`, one below the state's threshold health.
    fn overlord_damage_state(&mut self, index: usize, state: BodyDamage) {
        let o = self.objects[index].as_ref().unwrap();
        if state == BodyDamage::Rubble
            || !Self::transport_data_of(o).is_some_and(|d| d.overlord.is_some())
        {
            return;
        }
        let riders = o.contain.as_ref().map_or(&[][..], |c| c.riders.as_slice());
        let [rider] = riders[..] else {
            return;
        };
        let Some(ri) = self.index(rider) else {
            return;
        };
        let ratio = match state {
            BodyDamage::Damaged => self.body_rules.damaged,
            BodyDamage::ReallyDamaged => self.body_rules.really_damaged,
            _ => 1.0,
        };
        let r = self.objects[ri].as_mut().unwrap();
        if r.has_body {
            r.actor.health = (r.max_health * ratio - 1.0).max(0.0);
        }
    }
    /// The type of the last damage or healing the object took (`getLastDamageInfo`).
    pub fn last_damage_type(&self, id: u32) -> Option<crate::damage_types::DamageType> {
        self.object(id)?.last_damage_type
    }
    /// The damage state changes of this frame.
    pub fn transitions(&self) -> &[Transition] {
        &self.transitions
    }
    /// `!IS_CONDITION_BETTER(state, MovementPenaltyDamageState)`: the locomotor's
    /// damaged speed, turn rate, acceleration and lift apply.
    pub(super) fn movement_damaged(&self, id: u32) -> bool {
        self.object(id)
            .is_some_and(|o| self.damage_state(o) >= self.body_rules.movement_penalty)
    }
}
