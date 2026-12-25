//! The weapon bonus conditions shared modules set: `TempWeaponBonusHelper`,
//! `WeaponBonusUpdate`, `HordeUpdate` with `AIUpdateInterface::evaluateMoraleBonus`,
//! and `PropagandaTowerBehavior`. See docs/UPGRADES.md#weapon-bonuses.
use super::*;

/// `TheWeaponBonusNames` bits these modules set.
pub const HORDE: u32 = 1;
pub const PLAYER_UPGRADE: u32 = 5;
pub const NATIONALISM: u32 = 4;
pub const ENTHUSIASTIC: u32 = 8;
pub const SUBLIMINAL: u32 = 15;
pub const FANATICISM: u32 = 23;

/// `WeaponBonusUpdateModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WeaponBonusData {
    /// RequiredAffectKindOf (all of) and ForbiddenAffectKindOf (none of).
    pub required: Vec<String>,
    pub forbidden: Vec<String>,
    /// BonusDuration and BonusDelay in frames.
    pub duration: u32,
    pub delay: u32,
    pub range: f32,
    /// BonusConditionType as a `TheWeaponBonusNames` bit; None is INVALID.
    pub condition: Option<u32>,
}

/// `HordeUpdateModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HordeData {
    /// UpdateRate in frames.
    pub rate: u32,
    /// KindOf: a member has all of these.
    pub kind_of: Vec<String>,
    pub count: i32,
    pub radius: f32,
    pub rub_off: f32,
    pub allies_only: bool,
    pub exact_match: bool,
    pub allowed_nationalism: bool,
}

/// `PropagandaTowerBehaviorModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PropagandaData {
    pub radius: f32,
    /// DelayBetweenUpdates in frames.
    pub delay: u32,
    /// HealPercentEachSecond and UpgradedHealPercentEachSecond as fractions.
    pub heal: f32,
    pub upgraded_heal: f32,
    pub upgrade: Option<String>,
    pub affects_self: bool,
    /// PulseFX and UpgradedPulseFX, played at each scan.
    #[serde(default)]
    pub pulse_fx: Option<String>,
    #[serde(default)]
    pub upgraded_pulse_fx: Option<String>,
}

/// HordeUpdate's `m_inHorde`, `m_trueHordeMember` and `m_lastHordeRefreshFrame`.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Horde {
    pub in_horde: bool,
    pub true_member: bool,
    pub last_refresh: u32,
}

/// PropagandaTowerBehavior's `m_lastScanFrame` and `m_insideList` (head first).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Propaganda {
    pub last_scan: u32,
    pub inside: Vec<u32>,
}

impl World {
    /// `Object::setWeaponBonusCondition` / `clearWeaponBonusCondition`: a change
    /// updates the weapons at once.
    pub(super) fn set_bonus_condition(&mut self, index: usize, bit: u32, on: bool) {
        let o = self.objects[index].as_mut().unwrap();
        let old = o.bonus_condition;
        if on {
            o.bonus_condition |= 1 << bit;
        } else {
            o.bonus_condition &= !(1 << bit);
        }
        if o.bonus_condition != old {
            self.on_weapon_bonus_change(index);
        }
    }
    /// `Object::isKindOfMulti`: all of `required`, none of `forbidden`.
    pub(super) fn kind_of_multi(
        &self,
        o: &Object,
        required: &[String],
        forbidden: &[String],
    ) -> bool {
        let t = &self.templates[o.template];
        required.iter().all(|k| t.is_kind_of(k)) && !forbidden.iter().any(|k| t.is_kind_of(k))
    }
    /// `Object::doTempWeaponBonus` through the TempWeaponBonusHelper: a different
    /// bonus replaces the current one, the same one restarts its timer. The frenzy
    /// tint is presentation.
    pub(super) fn do_temp_weapon_bonus(&mut self, index: usize, bit: u32, duration: u32) {
        let Some(slot) = self.objects[index]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .position(|m| matches!(m, ModuleData::TempWeaponBonus { .. }))
        else {
            return;
        };
        if self.objects[index].as_ref().unwrap().temp_bonus != Some(bit) {
            self.clear_temp_weapon_bonus(index);
        }
        self.set_bonus_condition(index, bit, true);
        self.objects[index].as_mut().unwrap().temp_bonus = Some(bit);
        if let Some(h) = self.module_handle(index, slot) {
            self.scheduler.set_wake_delay(h, self.tick, duration);
        }
    }
    /// HordeUpdate's `m_inHorde`; None without a HordeUpdate.
    pub fn in_horde(&self, id: u32) -> Option<bool> {
        let o = self.object(id)?;
        o.modules
            .iter()
            .any(|m| matches!(m, ModuleData::Horde { .. }))
            .then_some(o.horde.in_horde)
    }
    /// The terrain decal a logic call site set on the object.
    pub fn decal_mark(&self, id: u32) -> Option<DecalMark> {
        self.object(id)?.decal_mark
    }
    /// SlowDeathBehavior::beginSlowDeath on infantry with a SinkRate, which fades its
    /// terrain decal out fast.
    pub fn sinking_infantry_death(&self, id: u32) -> bool {
        let Some(o) = self.object(id) else {
            return false;
        };
        let Some((slot, _)) = &o.death else {
            return false;
        };
        self.templates[o.template].is_kind_of("INFANTRY")
            && matches!(&o.modules[*slot], ModuleData::SlowDeath { data, .. } if data.sink_rate != 0.0)
    }
    /// TINT_STATUS_GAINING_SUBDUAL_DAMAGE: subdual damage arrived since the last
    /// heal step.
    pub fn gaining_subdual(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.gaining_subdual)
    }
    /// TINT_STATUS_FRENZY: a TempWeaponBonusHelper bonus is running (any temporary
    /// bonus, as `doTempWeaponBonus` sets it).
    pub fn frenzied(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.temp_bonus.is_some())
    }
    /// `TempWeaponBonusHelper::clearTempWeaponBonus`; its sleep-driven update.
    pub(super) fn clear_temp_weapon_bonus(&mut self, index: usize) {
        if let Some(bit) = self.objects[index].as_mut().unwrap().temp_bonus.take() {
            self.set_bonus_condition(index, bit, false);
        }
    }
    /// Allies (including itself) alive within `range` of `position` in 2D, in the
    /// order the original iterator lists them.
    pub(super) fn allies_in_range(&self, id: u32, position: [f32; 3], range: f32) -> Vec<u32> {
        let Some(partition) = self.partition.as_ref() else {
            return vec![];
        };
        let Some(me) = self.object(id) else {
            return vec![];
        };
        // PartitionFilterSameMapStatus: only objects on the scanner's side of the edge.
        let side = self.off_map(me.position);
        let mut found = partition.in_range(position, range, |other| {
            let o = self.object(other)?;
            if !self.allied(me, o) || Self::effectively_dead(o) || self.off_map(o.position) != side
            {
                return None;
            }
            let (dx, dy) = (o.position[0] - position[0], o.position[1] - position[1]);
            Some(dx * dx + dy * dy)
        });
        // The iterator lists the last encountered first.
        found.reverse();
        found.into_iter().map(|(other, _)| other).collect()
    }
    /// `WeaponBonusUpdate::update`: every BonusDelay, allies in BonusRange with the
    /// required kinds (and such passengers of anything in range) get the bonus.
    pub(super) fn update_weapon_bonus(&mut self, index: usize, data: &WeaponBonusData) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let (id, position) = (o.actor.id, o.position);
        for other in self.allies_in_range(id, position, data.range) {
            let Some(j) = self.index(other) else { continue };
            let o = self.objects[j].as_ref().unwrap();
            if let Some(bit) = data.condition
                && self.kind_of_multi(o, &data.required, &data.forbidden)
            {
                self.do_temp_weapon_bonus(j, bit, data.duration);
            }
            // iterateContained reaches passengers of transports that fail the test.
            for rider in self.riders(other) {
                let Some(r) = self.index(rider) else { continue };
                if let Some(bit) = data.condition
                    && self.kind_of_multi(
                        self.objects[r].as_ref().unwrap(),
                        &data.required,
                        &data.forbidden,
                    )
                {
                    self.do_temp_weapon_bonus(r, bit, data.duration);
                }
            }
        }
        data.delay
    }
    /// `PartitionFilterHordeMember` from `index`'s point of view.
    fn horde_member(&self, index: usize, other: &Object, data: &HordeData) -> bool {
        let me = self.objects[index].as_ref().unwrap();
        if data.exact_match && me.template != other.template {
            return false;
        }
        if !other
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::Horde { .. }))
        {
            return false;
        }
        if !self.kind_of_multi(other, &data.kind_of, &[]) {
            return false;
        }
        !(data.allies_only && !self.allied(me, other))
    }
    /// `HordeUpdate::update`: infantry recount every UpdateRate frames; others wake
    /// every frame but recount only after UpdateRate. The horde decal is presentation.
    pub(super) fn update_horde(&mut self, index: usize, data: &HordeData) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let (id, position, template) = (o.actor.id, o.position, o.template);
        let infantry = self.templates[template].is_kind_of("INFANTRY");
        if infantry || now > o.horde.last_refresh + data.rate {
            let members = self.horde_members_near(index, id, position, template, data);
            let mut horde = Horde {
                last_refresh: now,
                ..Default::default()
            };
            if members.len() as i32 >= data.count - 1 {
                horde.in_horde = true;
                horde.true_member = true;
            } else {
                let rub_off = data.rub_off * data.rub_off;
                for other in members {
                    let Some(m) = self.object(other) else {
                        continue;
                    };
                    if m.horde.true_member {
                        let (dx, dy) = (m.position[0] - position[0], m.position[1] - position[1]);
                        if dx * dx + dy * dy <= rub_off {
                            horde.in_horde = true;
                            break;
                        }
                    }
                }
            }
            self.objects[index].as_mut().unwrap().horde = horde;
            if self.objects[index].as_ref().unwrap().ai.is_some() {
                self.evaluate_morale_bonus(index);
            }
        }
        if infantry { data.rate } else { SLEEP_NONE }
    }
    /// Horde members within Radius by FROM_BOUNDINGSPHERE_3D, the object excluded.
    fn horde_members_near(
        &self,
        index: usize,
        id: u32,
        position: [f32; 3],
        template: usize,
        data: &HordeData,
    ) -> Vec<u32> {
        let (Some(system), Some(partition)) = (self.projectiles.as_ref(), self.partition.as_ref())
        else {
            return vec![];
        };
        let bounds = &system.bounds;
        let own = &bounds[template];
        let mut found = partition.in_range(position, data.radius, |other| {
            let o = self.object(other)?;
            if other == id || !self.horde_member(index, o, data) {
                return None;
            }
            let b = &bounds[o.template];
            let dx = o.position[0] - position[0];
            let dy = o.position[1] - position[1];
            let dz = (o.position[2] + b.center) - (position[2] + own.center);
            let shrunk = (dx * dx + dy * dy + dz * dz).sqrt() - own.sphere - b.sphere;
            Some(if shrunk <= 0.0 { 0.0 } else { shrunk * shrunk })
        });
        found.reverse();
        found.into_iter().map(|(other, _)| other).collect()
    }
    /// `AIUpdateInterface::evaluateMoraleBonus`. Without a horde, NATIONALISM clears
    /// but FANATICISM stays, as in the original.
    pub(super) fn evaluate_morale_bonus(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let completed = |name: &str| {
            self.player_upgrades
                .get(&o.actor.player)
                .is_some_and(|s| s.completed.contains(name))
        };
        let mut nationalism = completed("Upgrade_Nationalism");
        let mut fanaticism = completed("Upgrade_Fanaticism");
        let mut horde = false;
        for m in &o.modules {
            if let ModuleData::Horde { data, .. } = m
                && o.horde.in_horde
            {
                horde = true;
                if !data.allowed_nationalism {
                    nationalism = false;
                    fanaticism = false;
                }
            }
        }
        self.set_bonus_condition(index, HORDE, horde);
        if nationalism {
            self.set_bonus_condition(index, NATIONALISM, true);
            self.set_bonus_condition(index, FANATICISM, fanaticism);
        } else {
            self.set_bonus_condition(index, NATIONALISM, false);
        }
    }
    /// `PropagandaTowerBehavior::update`.
    pub(super) fn update_propaganda(&mut self, index: usize, data: &PropagandaData) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        if self.under_construction_site(id) {
            return SLEEP_NONE;
        }
        if o.sold {
            self.remove_all_influence(index);
            return SLEEP_FOREVER;
        }
        if Self::effectively_dead(o) {
            return SLEEP_FOREVER;
        }
        // Any disable but DISABLED_HELD lets everyone go.
        if o.disabled(self.tick) {
            self.remove_all_influence(index);
            return SLEEP_NONE;
        }
        // Not inside a container that is itself contained.
        if self
            .contained_by(id)
            .is_some_and(|c| self.contained_by(c).is_some())
        {
            self.remove_all_influence(index);
            return SLEEP_NONE;
        }
        let now = self.tick;
        if now.wrapping_sub(o.propaganda.last_scan) >= data.delay {
            self.propaganda_scan(index, data);
            self.objects[index].as_mut().unwrap().propaganda.last_scan = now;
        }
        let inside = self.objects[index]
            .as_ref()
            .unwrap()
            .propaganda
            .inside
            .clone();
        let mut kept = vec![];
        for other in inside {
            let scored = self.object(other).is_some_and(|o| {
                let t = &self.templates[o.template];
                [
                    "SCORE",
                    "SCORE_CREATE",
                    "SCORE_DESTROY",
                    "MP_COUNT_FOR_VICTORY",
                ]
                .iter()
                .any(|k| t.is_kind_of(k))
            });
            if scored {
                self.propaganda_effect(index, other, true, data);
                kept.push(other);
            }
        }
        self.objects[index].as_mut().unwrap().propaganda.inside = kept;
        SLEEP_NONE
    }
    /// `Object::hasAnyDamageWeapon` for the current weapon set.
    fn has_any_damage_weapon(&self, o: &Object) -> bool {
        o.weapons(&self.templates).is_some_and(|d| {
            (0..3).filter_map(|i| d.weapon(i)).any(|w| {
                use crate::damage_types::DamageType as D;
                match w.damage_type {
                    D::Deploy | D::Disarm => true,
                    D::Hack => false,
                    _ => {
                        w.damage > 0.0 || w.blast.as_ref().is_some_and(|b| b.secondary_damage > 0.0)
                    }
                }
            })
        })
    }
    /// `PropagandaTowerBehavior::effectLogic`: ENTHUSIASTIC (and SUBLIMINAL once the
    /// owner has the upgrade) for armed objects, and non-stacking healing.
    fn propaganda_effect(&mut self, index: usize, other: u32, giving: bool, data: &PropagandaData) {
        let Some(j) = self.index(other) else { return };
        if !giving {
            self.set_bonus_condition(j, ENTHUSIASTIC, false);
            self.set_bonus_condition(j, SUBLIMINAL, false);
            return;
        }
        let tower = self.objects[index].as_ref().unwrap();
        let tower_id = tower.actor.id;
        let upgraded = data.upgrade.as_ref().is_some_and(|u| {
            self.player_upgrades
                .get(&tower.actor.player)
                .is_some_and(|s| s.completed.contains(u))
        });
        if self.has_any_damage_weapon(self.objects[j].as_ref().unwrap()) {
            self.set_bonus_condition(j, ENTHUSIASTIC, true);
            if upgraded {
                self.set_bonus_condition(j, SUBLIMINAL, true);
            }
        }
        let o = self.objects[j].as_ref().unwrap();
        if o.has_body {
            let percent = if upgraded {
                data.upgraded_heal
            } else {
                data.heal
            };
            let amount = percent / 30.0 * o.max_health;
            self.heal_from_sole_benefactor(other, tower_id, amount, data.delay);
        }
    }
    /// `PropagandaTowerBehavior::removeAllInfluence` (also onDie and onDelete).
    pub(super) fn remove_all_influence(&mut self, index: usize) {
        let Some(data) = self.objects[index]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::PropagandaTower { data, .. } => Some(data.clone()),
                _ => None,
            })
        else {
            return;
        };
        let inside = std::mem::take(&mut self.objects[index].as_mut().unwrap().propaganda.inside);
        for other in inside {
            self.propaganda_effect(index, other, false, &data);
        }
    }
    /// `PropagandaTowerBehavior::doScan`: the pulse FX is presentation. A tower riding
    /// a vehicle inside something, or on a contained container, does not scan.
    fn propaganda_scan(&mut self, index: usize, data: &PropagandaData) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, position, template) = (o.actor.id, o.position, o.template);
        if let Some(overlord) = self.contained_by(id) {
            let t = &self.templates[template];
            if t.is_kind_of("VEHICLE") && !t.is_kind_of("PORTABLE_STRUCTURE") {
                return;
            }
            if self.contained_by(overlord).is_some() {
                return;
            }
        }
        // doScan's pulse: the upgraded one once the player has UpgradeRequired.
        let upgraded = data.upgrade.as_ref().is_some_and(|u| {
            self.player_upgrades
                .get(&self.objects[index].as_ref().unwrap().actor.player)
                .is_some_and(|s| s.completed.contains(u))
        });
        let pulse = if upgraded {
            &data.upgraded_pulse_fx
        } else {
            &data.pulse_fx
        };
        // Another player's pulse plays only while neither the tower nor the Overlord
        // carrying it is stealthed and undetected.
        if let Some(fx) = pulse {
            self.death_fx(id, fx, true);
            let concealed_by = std::iter::once(id).chain(self.contained_by(id)).collect();
            if let Some(e) = self.effects.last_mut() {
                e.concealed_by = concealed_by;
            }
        }
        // The new list prepends, so it runs in encounter order reversed twice.
        let mut inside: Vec<u32> = self
            .allies_in_range(id, position, data.radius)
            .into_iter()
            .filter(|&other| {
                self.object(other)
                    .is_some_and(|o| !self.templates[o.template].is_kind_of("STRUCTURE"))
                    && (other != id || data.affects_self)
            })
            .collect();
        inside.reverse();
        let old = self.objects[index]
            .as_ref()
            .unwrap()
            .propaganda
            .inside
            .clone();
        for other in old {
            if !inside.contains(&other) {
                self.propaganda_effect(index, other, false, data);
            }
        }
        self.objects[index].as_mut().unwrap().propaganda.inside = inside;
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A synthetic world on a flat 16-cell map with partition geometry per template.
    pub(in crate::objects) fn world(
        templates: Vec<ThingTemplate>,
        geometries: &[crate::partition::Geometry],
        objects: &[(&str, [f32; 3])],
    ) -> World {
        let scenario = Scenario {
            schema_version: 2,
            rules: RULES.into(),
            seed: 7,
            tick_limit: 200,
            terrain: Some(TerrainSetup {
                map: "synthetic.map".into(),
                active_boundary: 0,
            }),
            objects: objects
                .iter()
                .enumerate()
                .map(|(i, (unit, position))| Setup {
                    id: Some(i as u32 + 1),
                    player: 1,
                    unit: (*unit).into(),
                    position: *position,
                    angle: 0.0,
                    aim_inputs: AimInputs {
                        relative_angle: 0.0,
                        aim_delta: 0.0,
                        preventing_aim: false,
                    },
                    module_tags: None,
                    team: None,
                })
                .collect(),
            ..Default::default()
        };
        let terrain = std::sync::Arc::new(
            crate::terrain::Terrain::new(16, 16, 0, vec![0; 256], vec![0; 32], vec![[15, 15]], 0)
                .unwrap(),
        );
        let mut w = World::with_terrain(&scenario, templates.into(), Some(terrain)).unwrap();
        w.enable_partition(40.0, geometries).unwrap();
        w
    }

    pub(in crate::objects) fn spec(data: ModuleData, construct: Vec<ConstructStep>) -> ModuleSpec {
        ModuleSpec {
            data,
            interfaces: MODULEINTERFACE_UPDATE,
            phase: Phase::Normal,
            construct,
            created: vec![],
            helper: false,
        }
    }

    const FRENZY_ONE: u32 = 24;
    const FRENZY_TWO: u32 = 25;

    /// TempWeaponBonusHelper::doTempWeaponBonus: the bonus lasts its duration, a
    /// different one replaces it, and the same one restarts the timer.
    #[test]
    fn temporary_bonus_expires_and_a_different_one_replaces_it() {
        let unit = ThingTemplate {
            name: "unit".into(),
            modules: vec![spec(
                ModuleData::TempWeaponBonus { tag: "temp".into() },
                vec![ConstructStep::Wake {
                    phase: Phase::Normal,
                    delay: SLEEP_FOREVER,
                }],
            )],
            ..Default::default()
        };
        let sphere = crate::partition::Geometry {
            shape: crate::partition::Shape::Sphere,
            small: true,
            major: 1.0,
            minor: 1.0,
        };
        let mut w = world(vec![unit], &[sphere], &[("unit", [50.0, 50.0, 0.0])]);
        let held = |w: &World| w.weapon_bonus_conditions(1).unwrap();
        let i = w.index(1).unwrap();
        w.do_temp_weapon_bonus(i, FRENZY_ONE, 10);
        assert_eq!(held(&w), 1 << FRENZY_ONE);
        for _ in 0..5 {
            w.step(|_| {});
        }
        // Frame 5: FRENZY_TWO replaces FRENZY_ONE and runs its own ten frames.
        w.do_temp_weapon_bonus(i, FRENZY_TWO, 10);
        assert_eq!(held(&w), 1 << FRENZY_TWO);
        for _ in 5..14 {
            w.step(|_| {});
        }
        // Frame 14: the same bonus restarts its timer.
        w.do_temp_weapon_bonus(i, FRENZY_TWO, 10);
        for _ in 14..24 {
            w.step(|_| {});
            assert_eq!(held(&w), 1 << FRENZY_TWO, "tick {}", w.tick);
        }
        w.step(|_| {});
        assert_eq!(held(&w), 0, "expired at tick {}", w.tick);
    }
}
