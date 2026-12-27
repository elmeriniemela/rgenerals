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

/// The rest of `Object::updateObjValuesFromMapProperties` for one map object.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MapProperties {
    /// objectMaxHPs (applied when at least 0).
    pub max_hps: Option<i32>,
    /// objectRecruitableAI.
    pub recruitable: Option<bool>,
    /// objectStoppingDistance.
    pub stopping_distance: Option<f32>,
    /// objectVisualRange and objectShroudClearingDistance (negatives become 0).
    pub visual_range: Option<i32>,
    pub shroud_clearing: Option<i32>,
    /// objectGrantUpgrade0, 1, ... up to the first missing key.
    pub upgrades: Vec<String>,
}

impl World {
    /// `updateObjValuesFromMapProperties`' max health, recruitability, stopping
    /// distance, vision, shroud clearing and granted upgrades (before the first frame;
    /// the max health precedes objectInitialHealth).
    pub fn apply_map_properties(&mut self, id: u32, p: &MapProperties) -> Result<(), String> {
        let index = self
            .index(id)
            .ok_or("map properties of an unknown object")?;
        if self.tick != 0 {
            return Err("map properties are set before the first frame".into());
        }
        // ActiveBody::setMaxHealth(SAME_CURRENTHEALTH): InitialHealth follows, and a
        // current health above the cap drops to it.
        if let Some(max) = p.max_hps.filter(|&v| v >= 0)
            && self.objects[index].as_ref().unwrap().has_body
        {
            let o = self.objects[index].as_mut().unwrap();
            o.max_health = max as f32;
            o.initial_health = Some(max as f32);
            o.actor.health = o.actor.health.min(max as f32);
        }
        if let Some(on) = p.recruitable {
            let o = self.objects[index].as_mut().unwrap();
            if o.ai.is_some() {
                o.unrecruitable = !on;
            }
        }
        if let Some(distance) = p.stopping_distance {
            self.set_stopping_distance(&[id], distance);
        }
        if let Some(range) = p.visual_range {
            self.set_vision_range(index, range.max(0) as f32);
        }
        if let Some(range) = p.shroud_clearing {
            self.set_shroud_clearing_range(id, range.max(0) as f32);
        }
        for name in &p.upgrades {
            // Object::giveUpgrade: the object's own mask, whatever the upgrade's type.
            if self.retained.upgrades.contains_key(name) {
                let o = self.objects[index].as_mut().unwrap();
                o.object_upgrades.insert(name.clone());
                self.update_upgrade_modules(index);
            }
        }
        Ok(())
    }
    /// `Object::getVisionRange`: the template's VisionRange unless overridden.
    pub fn vision_range(&self, id: u32) -> Option<f32> {
        let o = self.object(id)?;
        Some(
            o.vision_range
                .unwrap_or(self.templates[o.template].vision_range),
        )
    }
    /// Object `m_visionRange` overridden: script sight checks and the AI's mood
    /// ranges use it, each keeping its guard modifier
    /// (`AI::getAdjustedVisionRangeForObject` multiplies the current range).
    pub(super) fn set_vision_range(&mut self, index: usize, range: f32) {
        let o = self.objects[index].as_mut().unwrap();
        let old = o
            .vision_range
            .unwrap_or(self.templates[o.template].vision_range);
        o.vision_range = Some(range);
        if let Some(mood) = o.ai.as_mut().and_then(|a| a.mood_mut()) {
            // A zero range kept no factor to scale; the human outer factor then
            // stands at one.
            let scale = |v: f32| if old > 0.0 { v * range / old } else { range };
            mood.vision_range = scale(mood.vision_range);
            mood.ai_vision_range = scale(mood.ai_vision_range);
            mood.guard.inner_range = scale(mood.guard.inner_range);
            mood.guard.ai_inner_range = scale(mood.guard.ai_inner_range);
        }
    }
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
        let o = self.objects[index].as_mut().unwrap();
        // setDisabled / clearDisabled (FOREVER) carry to the rider and weapon spawns.
        let carried = match flag {
            "Enabled" => Some(std::mem::replace(&mut o.script_status.disabled, !on) != !on),
            "Powered" => Some(std::mem::replace(&mut o.script_status.unpowered, !on) != !on),
            _ => None,
        };
        if let Some(changed) = carried {
            self.sync_disabled_edge(index);
            if changed || on {
                let flag = flag.to_owned();
                self.disable_dependents(index, changed && !on, move |w, i| {
                    let dependent = w.objects[i].as_ref().unwrap().actor.id;
                    w.object_panel_flag(dependent, &flag, on);
                });
            }
            return;
        }
        let o = self.objects[index].as_mut().unwrap();
        match flag {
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
        self.sync_disabled_edge(index);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived Object::updateObjValuesFromMapProperties: objectMaxHPs replaces
    /// the maximum and InitialHealth (setMaxHealth, SAME_CURRENTHEALTH clipped to the
    /// cap) before objectInitialHealth takes its percentage of it; the upgrade lands
    /// on the object whatever its type; a body-less object ignores the health.
    #[test]
    fn map_max_hps_precede_initial_health_and_upgrades_go_to_the_object() {
        let body = ModuleSpec {
            data: ModuleData::ActiveBody {
                tag: "body".into(),
                max_health: 100.0,
                initial_health: 100.0,
                hive: vec![],
                swallow: vec![],
                subdual: None,
                life: Default::default(),
            },
            interfaces: MODULEINTERFACE_BODY,
            phase: Phase::Normal,
            construct: vec![],
            created: vec![],
            helper: false,
        };
        let setup = |id, unit: &str| Setup {
            id: Some(id),
            player: 1,
            unit: unit.into(),
            position: [10.0, 10.0, 0.0],
            angle: 0.0,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        };
        let scenario = Scenario {
            schema_version: 2,
            rules: crate::RULES.into(),
            tick_limit: 1,
            objects: vec![setup(1, "tower"), setup(2, "rock")],
            ..Default::default()
        };
        let templates = vec![
            ThingTemplate {
                name: "tower".into(),
                modules: vec![body],
                ..Default::default()
            },
            ThingTemplate {
                name: "rock".into(),
                ..Default::default()
            },
        ];
        let mut w = World::new(&scenario, templates.into()).unwrap();
        w.enable_upgrades(vec![crate::upgrade::Template {
            name: "Upgrade_Test".into(),
            seconds: 0.0,
            cost: 0,
            player: true,
            academy_radar: false,
        }])
        .unwrap();
        let properties = MapProperties {
            max_hps: Some(400),
            upgrades: vec!["Upgrade_Test".into(), "Upgrade_Missing".into()],
            ..Default::default()
        };
        w.apply_map_properties(1, &properties).unwrap();
        let o = w.object(1).unwrap();
        assert_eq!((o.max_health, o.actor.health), (400.0, 100.0));
        assert!(o.object_upgrades.contains("Upgrade_Test"));
        assert!(!o.object_upgrades.contains("Upgrade_Missing"));
        w.set_initial_health(1, 50).unwrap();
        assert_eq!(w.object(1).unwrap().actor.health, 200.0);
        w.apply_map_properties(
            1,
            &MapProperties {
                max_hps: Some(150),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            w.object(1).unwrap().actor.health,
            150.0,
            "clipped to the cap"
        );
        w.apply_map_properties(2, &properties).unwrap();
        assert_eq!(w.object(2).unwrap().max_health, 0.0);
    }
}
