//! `StealthUpdate` (innate, upgraded, disguise and granted stealth; rider stealth is
//! not ported), `GrantStealthBehavior` and `StealthDetectorUpdate`. See
//! docs/ATTACK.md#stealth.
use super::*;

/// `TheStealthLevelNames` the module tests.
pub const STEALTH_NOT_ATTACKING: u32 = 1 << 0;
pub const STEALTH_NOT_MOVING: u32 = 1 << 1;
pub const STEALTH_NOT_USING_ABILITY: u32 = 1 << 2;
pub const STEALTH_NOT_FIRING: u32 = 7 << 3;
pub const STEALTH_NOT_TAKING_DAMAGE: u32 = 1 << 7;
pub const STEALTH_NOT_RIDERS_ATTACKING: u32 = 1 << 8;

/// `StealthDetectorUpdateModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DetectorData {
    pub rate: u32,
    /// DetectionRange; zero uses the vision range.
    pub range: f32,
    /// The template's VisionRange (`Object::getVisionRange` before sight scalars).
    #[serde(default)]
    pub vision: f32,
    pub while_garrisoned: bool,
    pub while_contained: bool,
    pub initially_disabled: bool,
    /// ExtraRequiredKindOf / ExtraForbiddenKindOf (PartitionFilterAcceptByKindOf: all
    /// of the first, none of the second; a Dozer detects only mines).
    #[serde(default)]
    pub required: Vec<String>,
    #[serde(default)]
    pub forbidden: Vec<String>,
}

/// `GrantStealthBehaviorModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GrantData {
    pub start_radius: f32,
    pub final_radius: f32,
    pub grow_rate: f32,
    /// KindOf: any of these.
    pub kind_of: Vec<String>,
}

/// The stealth owner's rules (`calcStealthOwner`).
#[derive(Clone, Copy)]
pub(super) struct StealthRules {
    pub delay: u32,
    pub forbidden: u32,
    pub can_stealth: bool,
    pub order_idle_attack: bool,
}

impl World {
    /// `StealthUpdate::receiveGrant`: on, stealth starts at once (and for `frames`
    /// frames when nonzero); off, it ends. A disguiser refuses; a RiderChangeContain
    /// passes the grant to its rider.
    pub(super) fn receive_grant(&mut self, index: usize, active: bool, frames: u32) {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let Some((slot, disguises)) = o.modules.iter().enumerate().find_map(|(slot, m)| match m {
            ModuleData::Stealth { disguises, .. } => Some((slot, *disguises)),
            _ => None,
        }) else {
            return;
        };
        if disguises {
            return;
        }
        let id = o.actor.id;
        let rider_change = Self::transport_data_of(o).is_some_and(|d| !d.rider_change.is_empty());
        let o = self.objects[index].as_mut().unwrap();
        if active {
            o.can_stealth = true;
            o.stealthed = true;
            o.stealth_allowed = now;
            o.stealth_granted = frames;
            if let Some(h) = self.module_handle(index, slot) {
                self.scheduler.set_wake_delay(h, now, SLEEP_NONE);
            }
        } else {
            o.can_stealth = false;
            o.stealthed = false;
            o.stealth_allowed = u32::MAX;
            o.stealth_granted = 0;
        }
        if rider_change && let Some(rider) = self.riders(id).first().and_then(|&r| self.index(r)) {
            self.receive_grant(rider, active, frames);
        }
    }
    /// SupplyCenterDockUpdate::action and SupplyCenterProductionExitUpdate: a
    /// STEALTHED center grants `frames` of stealth to its docker or new unit unless
    /// the unit holds another, permanent stealth.
    pub(super) fn grant_temporary_stealth(&mut self, center: u32, unit: u32, frames: u32) {
        if frames == 0 || !self.object(center).is_some_and(|c| c.stealthed) {
            return;
        }
        let Some(index) = self.index(unit) else {
            return;
        };
        let o = self.objects[index].as_ref().unwrap();
        let Some(innate) = o.modules.iter().find_map(|m| match m {
            ModuleData::Stealth { innate, .. } => Some(*innate),
            _ => None,
        }) else {
            return;
        };
        if o.stealth_granted > 0 || !(innate || o.can_stealth) {
            self.receive_grant(index, true, frames);
        }
    }
    /// `GrantStealthBehavior::update`: the scan grows by RadiusGrowRate each frame and
    /// grants permanent stealth to allied units of the KindOf; the final scan destroys
    /// the grantor. Each grant flashes its unit as selected (`flashAsSelected`), every
    /// frame it stays in the radius.
    pub(super) fn update_grant_stealth(&mut self, index: usize, data: &GrantData) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        if Self::effectively_dead(o) {
            return SLEEP_FOREVER;
        }
        let (id, position) = (o.actor.id, o.position);
        let mut radius = o.grant_radius.unwrap_or(data.start_radius) + data.grow_rate;
        let last = radius >= data.final_radius;
        if last {
            radius = data.final_radius;
        }
        self.objects[index].as_mut().unwrap().grant_radius = Some(radius);
        for other in self.allies_in_range(id, position, radius) {
            let Some(j) = self.index(other) else { continue };
            let t = &self.templates[self.objects[j].as_ref().unwrap().template];
            if other != id && data.kind_of.iter().any(|k| t.is_kind_of(k)) {
                let stealthy = (self.objects[j].as_ref().unwrap().modules.iter())
                    .any(|m| matches!(m, ModuleData::Stealth { .. }));
                if stealthy {
                    self.receive_grant(j, true, 0);
                    self.notices.push(Notice::SelectionFlash { target: other });
                }
            }
        }
        if last {
            self.queue_destroy(id);
            return SLEEP_FOREVER;
        }
        SLEEP_NONE
    }
    /// Stealthed and not detected: what `isAbleToAttack` and enemy drawing test.
    pub fn stealthed_undetected(&self, id: u32) -> bool {
        self.object(id)
            .is_some_and(|o| o.stealthed && self.tick >= o.detected_until)
    }
    /// The template a disguised (OBJECT_STATUS_DISGUISED) object shows other players:
    /// its drawable since the last `changeVisualDisguise`.
    pub fn disguised_as(&self, id: u32) -> Option<usize> {
        Some(self.object(id)?.disguised?.0)
    }
    /// The player a disguised object passes for (its drawable's indicator color).
    pub fn disguised_player(&self, id: u32) -> Option<u32> {
        Some(self.object(id)?.disguised?.1)
    }
    /// `disguiseAsObject`: the target's template and player (or its own disguise's
    /// `getDisguisedTemplate`) and stealth on at once; the model swaps halfway through
    /// DisguiseTransitionTime.
    pub(super) fn disguise_as(&mut self, index: usize, target: u32) {
        let Some(t) = self.object(target) else {
            return;
        };
        let (template, owner) = match t.disguise {
            Some(d) => (d, t.disguise_player.unwrap_or(t.actor.player)),
            None => (t.template, t.actor.player),
        };
        let o = self.objects[index].as_mut().unwrap();
        let frames = o.modules.iter().find_map(|m| match m {
            ModuleData::Stealth { transition, .. } => Some(*transition),
            _ => None,
        });
        o.disguise = Some(template);
        o.disguise_player = Some(owner);
        o.disguise_enabled = true;
        o.disguise_transition = (frames.unwrap_or(0), true, false);
        self.enable_stealth(index);
    }
    /// `disguiseAsObject(NULL)` from markAsDetected while disguised: the disguise
    /// template goes at once, the model swaps back halfway through
    /// DisguiseRevealTransitionTime and stealth ends with it. Called again before the
    /// swap (every frame within RevealDistanceFromTarget), the transition restarts.
    pub(super) fn reveal_disguise(&mut self, index: usize) {
        let o = self.objects[index].as_mut().unwrap();
        if o.disguised.is_none() {
            return;
        }
        let frames = o.modules.iter().find_map(|m| match m {
            ModuleData::Stealth {
                reveal_transition, ..
            } => Some(*reveal_transition),
            _ => None,
        });
        o.disguise = None;
        o.disguise_player = Some(0);
        o.disguise_transition = (frames.unwrap_or(0), false, false);
    }
    /// `StealthUpdate::changeVisualDisguise`: the drawable swaps to the disguise (with
    /// DisguiseStarted, DisguiseFX and OBJECT_STATUS_DISGUISED) or back to the object's
    /// own (DisguiseRevealedSuccess with a victim, else DisguiseRevealedFailure, and
    /// DisguiseRevealFX).
    fn change_visual_disguise(&mut self, index: usize, fx: [Option<String>; 2]) {
        let o = self.objects[index].as_mut().unwrap();
        let (id, player) = (o.actor.id, o.actor.player);
        let [disguise_fx, reveal_fx] = fx;
        if let (Some(template), Some(owner)) = (o.disguise, o.disguise_player) {
            o.disguised = Some((template, owner));
            self.sound(id, SoundSource::PerUnit("DisguiseStarted"), None, None);
            if let Some(fx) = disguise_fx {
                self.death_fx(id, &fx, false);
            }
            self.academy_disguised(player);
        } else if o.disguise_player.take().is_some() {
            let victim = o.ai.as_ref().and_then(Ai::current_victim).is_some();
            let sound = if victim {
                "DisguiseRevealedSuccess"
            } else {
                "DisguiseRevealedFailure"
            };
            self.sound(id, SoundSource::PerUnit(sound), None, None);
            if let Some(fx) = reveal_fx {
                self.death_fx(id, &fx, false);
            }
            self.objects[index].as_mut().unwrap().disguised = None;
        }
    }
    /// The disguise transition's drawable opacity this frame, if transitioning.
    pub fn disguise_fade(&self, id: u32) -> Option<f32> {
        self.object(id)?.disguise_fade
    }
    /// STEALTHED, whether or not detected (the owner's translucent draw).
    /// `Object::getLayer`: the bridge or wall layer the object stands on.
    pub fn layer(&self, id: u32) -> u8 {
        self.object(id)
            .map_or(crate::route::LAYER_GROUND, Self::object_layer)
    }
    pub fn stealthed(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.stealthed)
    }
    /// `calcStealthOwner` and the rules it supplies: with UseRiderStealth the first
    /// rider's StealthDelay, forbidden conditions, OrderIdleEnemiesToAttackMeUponReveal
    /// and OBJECT_STATUS_CAN_STEALTH decide; otherwise the object's own. A rider
    /// without a StealthUpdate cannot stealth (its delay and conditions stay ours).
    pub(super) fn stealth_rules(&self, index: usize) -> Option<StealthRules> {
        let o = self.objects[index].as_ref()?;
        let own = |o: &Object| {
            o.modules.iter().find_map(|m| match *m {
                ModuleData::Stealth {
                    delay,
                    forbidden,
                    innate,
                    order_idle_attack,
                    use_rider_stealth,
                    ..
                } => Some((
                    StealthRules {
                        delay,
                        forbidden,
                        can_stealth: innate || o.can_stealth,
                        order_idle_attack,
                    },
                    use_rider_stealth,
                )),
                _ => None,
            })
        };
        let (mut rules, use_rider) = own(o)?;
        if use_rider && let Some(rider) = self.riders(o.actor.id).first().copied() {
            let rider = self.object(rider)?;
            match own(rider) {
                Some((r, _)) => rules = r,
                None => rules.can_stealth = false,
            }
        }
        Some(rules)
    }
    /// `StealthUpdate::allowedToStealth`.
    fn allowed_to_stealth(&self, o: &Object, forbidden: u32) -> bool {
        // OBJECT_STATUS_IS_FIRING_WEAPON: the attack's fire state (not its approach).
        let firing = o.ai.as_ref().is_some_and(Ai::firing);
        if forbidden & STEALTH_NOT_ATTACKING != 0 && firing {
            return false;
        }
        // OBJECT_STATUS_IS_USING_ABILITY: from a SpecialAbilityUpdate's preparation on.
        if forbidden & STEALTH_NOT_USING_ABILITY != 0 && Self::using_ability_status(o) {
            return false;
        }
        // Firing any weapon when all three slots are named, else only a named slot
        // that shot this frame or the last (`Weapon::getLastShotFrame`).
        if forbidden & STEALTH_NOT_FIRING != 0 && firing {
            if forbidden & STEALTH_NOT_FIRING == STEALTH_NOT_FIRING {
                return false;
            }
            let last_frame = self.tick.wrapping_sub(1);
            for slot in 0..3 {
                let shot = match slot {
                    0 => o.last_shot,
                    s => o.slots[s - 1].last_shot,
                };
                if forbidden & (1 << (3 + slot)) != 0 && shot.is_some_and(|f| f >= last_frame) {
                    return false;
                }
            }
        }
        if forbidden & STEALTH_NOT_TAKING_DAMAGE != 0
            && o.last_damage_source.is_some()
            && o.last_damage_frame >= self.tick.saturating_sub(1)
            // Healing is not damage here.
            && o.last_damage_type != Some(crate::damage_types::DamageType::Healing)
        {
            return false;
        }
        // Inside a container that is not a garrison nothing stealths.
        if o.contained_by.is_some_and(|c| !self.garrisonable(c)) {
            return false;
        }
        // RIDERS_ATTACKING: a container whose passengers may fire and any rider has
        // OBJECT_STATUS_IS_ATTACKING (`isAnyRiderAttacking`).
        if forbidden & STEALTH_NOT_RIDERS_ATTACKING != 0
            && Self::transport_data_of(o).is_some_and(|d| {
                d.garrison.is_some()
                    || ((d.passengers_fire || o.passengers_fire_upgrade)
                        && o.contained_by.is_none())
            })
            && self.riders(o.actor.id).iter().any(|&r| {
                self.object(r)
                    .and_then(|r| r.ai.as_ref())
                    .is_some_and(Ai::attacking)
            })
        {
            return false;
        }
        // MOVING: the physics velocity above this module's MoveThresholdSpeed.
        let threshold = o.modules.iter().find_map(|m| match m {
            ModuleData::Stealth { move_threshold, .. } => Some(*move_threshold),
            _ => None,
        });
        let moving = threshold.is_some_and(|t| {
            self.physics.get(&o.actor.id).is_some_and(|(_, p)| {
                let v = p.snapshot().velocity;
                (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() > t
            })
        });
        // OBJECT_STATUS_SCRIPT_UNSTEALTHED: a script disabled stealth.
        !(forbidden & STEALTH_NOT_MOVING != 0 && moving) && !o.script_unstealthed
    }
    /// The slaves of a SPAWNS_ARE_THE_WEAPONS object's SpawnBehavior
    /// (`getSpawnBehaviorInterface`: the first one).
    fn weapon_slaves(&self, index: usize) -> Vec<u32> {
        let o = self.objects[index].as_ref().unwrap();
        if !self.templates[o.template].is_kind_of("SPAWNS_ARE_THE_WEAPONS") {
            return vec![];
        }
        let slot = o
            .modules
            .iter()
            .position(|m| matches!(m, ModuleData::Spawner { .. }));
        slot.and_then(|slot| o.spawn_states.get(&slot))
            .map(|s| s.members().to_vec())
            .unwrap_or_default()
    }
    /// `SpawnBehavior::areAllSlavesStealthed` (each slave's own `allowedToStealth`;
    /// one without a StealthUpdate never is), else `revealSlaves`.
    fn slaves_may_stealth(&mut self, index: usize) -> bool {
        let slaves: Vec<usize> = self
            .weapon_slaves(index)
            .into_iter()
            .filter_map(|s| self.index(s))
            .collect();
        let all = slaves.iter().all(|&i| {
            self.stealth_rules(i).is_some_and(|r| {
                r.can_stealth
                    && self.allowed_to_stealth(self.objects[i].as_ref().unwrap(), r.forbidden)
            })
        });
        if !all {
            for i in slaves {
                if self.stealth_rules(i).is_some() {
                    self.mark_detected(i);
                }
            }
        }
        all
    }
    /// `StealthUpgrade`: OBJECT_STATUS_CAN_STEALTH, and for a SPAWNS_ARE_THE_WEAPONS
    /// object its current slaves' too (`giveSlavesStealthUpgrade`).
    pub(super) fn stealth_upgrade(&mut self, index: usize) {
        self.enable_stealth(index);
        for slave in self.weapon_slaves(index) {
            if let Some(i) = self.index(slave) {
                self.enable_stealth(i);
            }
        }
    }
    /// OBJECT_STATUS_CAN_STEALTH wakes the StealthUpdate.
    pub(super) fn enable_stealth(&mut self, index: usize) {
        let o = self.objects[index].as_mut().unwrap();
        o.can_stealth = true;
        let slot = o
            .modules
            .iter()
            .position(|m| matches!(m, ModuleData::Stealth { .. }));
        if let Some(h) = slot.and_then(|slot| self.module_handle(index, slot)) {
            self.scheduler.set_wake_delay(h, self.tick, 1);
        }
    }
    /// `StealthUpdate::update`.
    pub(super) fn update_stealth(&mut self, index: usize, slot: usize) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let ModuleData::Stealth {
            innate,
            disguises,
            reveal_distance,
            hint_firing,
            hint_ability,
            ref disguise_fx,
            ref reveal_fx,
            transition,
            reveal_transition,
            ..
        } = o.modules[slot]
        else {
            return SLEEP_FOREVER;
        };
        // A disguiser's StealthUpdate runs only while `m_enabled` (disguising or
        // disguised).
        let enabled = if disguises {
            o.disguise_enabled
        } else {
            innate || o.can_stealth
        };
        if !enabled || Self::effectively_dead(o) {
            return SLEEP_FOREVER;
        }
        // The disguise transition: the model swaps at its halfway point (opacity
        // fades out and back in, presentation); a finished reveal ends stealth.
        let (left, to_disguise, halfway) = o.disguise_transition;
        if left > 0 && !self.templates[o.template].is_kind_of("MINE") {
            let fx = [disguise_fx.clone(), reveal_fx.clone()];
            let total = if to_disguise {
                transition
            } else {
                reveal_transition
            };
            let left = left - 1;
            let factor = 1.0 - left as f32 / total as f32;
            let o = self.objects[index].as_mut().unwrap();
            o.disguise_transition.0 = left;
            // Opacity runs from full to none at the midpoint and back to full.
            o.disguise_fade = (left > 0).then_some((1.0 - factor * 2.0).abs());
            if factor >= 0.5 && !halfway {
                o.disguise_transition.2 = true;
                self.change_visual_disguise(index, fx);
            }
            if left == 0 && !to_disguise {
                let o = self.objects[index].as_mut().unwrap();
                o.disguise_enabled = false;
                o.stealthed = false;
                o.detected_until = o.detected_until.min(now);
                return SLEEP_FOREVER;
            }
        }
        let o = self.objects[index].as_ref().unwrap();
        // RevealDistanceFromTarget: closing on the victim gives the disguise away.
        if reveal_distance > 0.0
            && let Some(victim) = o.ai.as_ref().and_then(Ai::current_victim)
            && let Some(v) = self.object(victim)
            && rgenerals_compat::numeric::hypot(
                v.position[0] - o.position[0],
                v.position[1] - o.position[1],
            ) <= reveal_distance
        {
            self.mark_detected(index);
            return SLEEP_NONE;
        }
        // Temporary stealth ends when it runs out or a player orders the unit.
        if o.stealth_granted > 0 {
            let player = o.ai.as_ref().and_then(Ai::last_source) == Some(CommandSource::Player);
            let o = self.objects[index].as_mut().unwrap();
            o.stealth_granted -= 1;
            let expired = o.stealth_granted == 0;
            if player {
                self.receive_grant(index, false, 0);
            }
            if expired {
                self.receive_grant(index, false, 0);
            }
        }
        // allowedToStealth: a spawner whose slaves cannot all stealth reveals them
        // and stays visible itself.
        let slaves_hidden = self.slaves_may_stealth(index);
        let o = self.objects[index].as_ref().unwrap();
        // allowedToStealth also needs the stealth owner's OBJECT_STATUS_CAN_STEALTH.
        let rules = self.stealth_rules(index).unwrap();
        let allowed =
            slaves_hidden && rules.can_stealth && self.allowed_to_stealth(o, rules.forbidden);
        let o = self.objects[index].as_mut().unwrap();
        let id = o.actor.id;
        // SoundStealthOn on entering stealth and on leaving it of its own will.
        if allowed {
            if o.stealth_allowed <= now {
                if !o.stealthed {
                    self.sound(id, SoundSource::Field("SoundStealthOn"), None, None);
                }
                self.objects[index].as_mut().unwrap().stealthed = true;
            }
        } else {
            if o.stealthed {
                self.sound(id, SoundSource::Field("SoundStealthOn"), None, None);
            }
            let o = self.objects[index].as_mut().unwrap();
            // Unsigned: the UINT_MAX default delay wraps to the frame before.
            o.stealth_allowed = now.wrapping_add(rules.delay);
            o.stealthed = false;
            // hintDetectableWhileUnstealthed.
            if (hint_firing && o.ai.as_ref().is_some_and(Ai::firing))
                || (hint_ability && Self::using_ability_status(o))
            {
                let object = o.actor.id;
                self.notices.push(Notice::HeatVision {
                    object,
                    owner_only: true,
                });
            }
        }
        // OBJECT_STATUS_DETECTED follows the detection timer: a new detection plays
        // SoundStealthOff for all, its end SoundStealthOn for the owner only.
        let o = self.objects[index].as_mut().unwrap();
        let detected = o.detected_until > now;
        if detected != o.detected_status {
            o.detected_status = detected;
            let player = o.actor.player;
            if detected {
                self.sound(id, SoundSource::Field("SoundStealthOff"), None, None);
            } else {
                self.sound(id, SoundSource::Field("SoundStealthOn"), None, Some(player));
            }
        }
        SLEEP_NONE
    }
    /// `StealthDetectorUpdate::setSDEnabled`: wake now, or sleep forever.
    pub(super) fn set_detector_enabled(&mut self, index: usize, enabled: bool) {
        let o = self.objects[index].as_mut().unwrap();
        o.detector_enabled = Some(enabled);
        let o = self.objects[index].as_ref().unwrap();
        let handle = o.handles.iter().copied().find(|&h| {
            matches!(
                o.modules[self.module_refs[h].slot],
                ModuleData::StealthDetector { .. }
            )
        });
        if let Some(h) = handle {
            let delay = if enabled { SLEEP_NONE } else { SLEEP_FOREVER };
            self.scheduler.set_wake_delay(h, self.tick, delay);
        }
    }
    /// `StealthDetectorUpdate::update`: enemies stealthed in range stay detected until
    /// the next scan.
    pub(super) fn update_stealth_detector(&mut self, index: usize, slot: usize) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let ModuleData::StealthDetector { data, .. } = &o.modules[slot] else {
            return SLEEP_FOREVER;
        };
        let data = data.clone();
        if !o.detector_enabled.unwrap_or(!data.initially_disabled) || Self::effectively_dead(o) {
            return SLEEP_FOREVER;
        }
        let id = o.actor.id;
        if self.under_construction_site(id) {
            return SLEEP_NONE;
        }
        // Off for good the moment it is sold (OBJECT_STATUS_SOLD).
        if o.sold {
            return SLEEP_FOREVER;
        }
        if let Some(container) = o.contained_by {
            let allowed = if self.garrisonable(container) {
                data.while_garrisoned
            } else {
                data.while_contained
            };
            if !allowed {
                return data.rate.max(1);
            }
        }
        let position = o.position;
        let range = if data.range > 0.0 {
            data.range
        } else {
            data.vision * o.sight_scalar
        };
        let squared = range * range;
        // PartitionFilterStealthedOrStealthGarrisoned: stealthed, or a garrison holding
        // a STEALTH_GARRISON rider.
        let candidates: Vec<usize> = self
            .objects
            .iter()
            .enumerate()
            .filter_map(|(i, other)| {
                let other = other.as_ref()?;
                let (dx, dy) = (
                    other.position[0] - position[0],
                    other.position[1] - position[1],
                );
                let t = &self.templates[other.template];
                (self.stealth_or_stealth_garrisoned(other)
                    && data.required.iter().all(|k| t.is_kind_of(k))
                    && !data.forbidden.iter().any(|k| t.is_kind_of(k))
                    && !self.allied(o, other)
                    && !Self::effectively_dead(other)
                    // PartitionFilterSameMapStatus.
                    && self.off_map(other.position) == self.off_map(position)
                    && dx * dx + dy * dy <= squared)
                    .then_some(i)
            })
            .collect();
        let has_stealth =
            |o: &Object| (o.modules.iter()).any(|m| matches!(m, ModuleData::Stealth { .. }));
        let mut found = vec![];
        let mut found_someone = false;
        let owner = o.actor.player;
        for i in candidates {
            let other = self.objects[i].as_ref().unwrap();
            if has_stealth(other) {
                found.push(i);
                continue;
            }
            // Perhaps they are garrisoning something stealthy: each stealthy rider
            // counts, and a non-allied other player's is marked detected for
            // updateRate + 2 frames.
            if !self.garrisonable(other.actor.id) {
                continue;
            }
            for rider in self.riders(other.actor.id) {
                let Some(j) = self.index(rider) else { continue };
                let r = self.objects[j].as_ref().unwrap();
                if !has_stealth(r) {
                    continue;
                }
                found_someone = true;
                let me = self.objects[index].as_ref().unwrap();
                if r.actor.player != owner && !self.allied(me, r) {
                    self.mark_as_detected(j, data.rate + 2);
                }
            }
        }
        let mut grid = vec![];
        found_someone |= !found.is_empty();
        for i in found {
            let other = self.objects[i].as_ref().unwrap();
            let p = other.position;
            grid.push([
                p[0] - ((p[0] as i32) % 12) as f32,
                p[1] - ((p[1] as i32) % 12) as f32,
                position[2] + 17.0,
            ]);
            if other.detected_until <= now {
                // Not detected before: the UI feedback for both players.
                let target = other.actor.id;
                self.notices.push(Notice::StealthDetected {
                    detector: id,
                    target,
                });
            }
            // markAsDetected(updateRate + 1); a disguise falls.
            self.mark_as_detected(i, data.rate + 1);
            let other = self.objects[i].as_ref().unwrap();
            let (object, mine) = (
                other.actor.id,
                self.templates[other.template].is_kind_of("MINE"),
            );
            if !mine {
                self.notices.push(Notice::HeatVision {
                    object,
                    owner_only: false,
                });
            }
        }
        self.notices.push(Notice::DetectorPing {
            detector: id,
            found: found_someone,
            grid,
        });
        data.rate.max(1)
    }
    /// PartitionFilterStealthedOrStealthGarrisoned: OBJECT_STATUS_STEALTHED, or a
    /// garrisonable contain holding a STEALTH_GARRISON rider.
    fn stealth_or_stealth_garrisoned(&self, o: &Object) -> bool {
        o.stealthed
            || (self.garrisonable(o.actor.id) && self.stealth_garrison_counts(o.actor.id).1 > 0)
    }
    pub(super) fn hash_stealth(&self, words: &mut Vec<u32>) {
        for o in self.objects() {
            if o.stealthed || o.detected_until > self.tick {
                words.extend([o.actor.id, u32::from(o.stealthed), o.detected_until]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::bonus::tests::{spec, world};

    /// GrantTemporaryStealth: only a STEALTHED center grants; the grant stealths at
    /// once, counts down in StealthUpdate::update and ends with receiveGrant(FALSE).
    /// A unit that already holds permanent CAN_STEALTH keeps it untouched.
    #[test]
    fn temporary_stealth_grant_runs_out() {
        let stealth = ModuleData::Stealth {
            tag: "stealth".into(),
            delay: 30,
            forbidden: 0,
            innate: false,
            disguises: false,
            reveal_distance: 0.0,
            friendly_opacity: 0.5,
            hint_firing: false,
            hint_ability: false,
            order_idle_attack: false,
            use_rider_stealth: false,
            move_threshold: 0.0,
            disguise_fx: None,
            reveal_fx: None,
            transition: 0,
            reveal_transition: 0,
        };
        let template = |name: &str| ThingTemplate {
            name: name.into(),
            modules: vec![spec(
                stealth.clone(),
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
        let mut w = world(
            vec![template("center"), template("unit")],
            &[sphere, sphere],
            &[
                ("center", [50.0, 50.0, 0.0]),
                ("unit", [60.0, 50.0, 0.0]),
                ("unit", [70.0, 50.0, 0.0]),
            ],
        );
        w.grant_temporary_stealth(1, 2, 10);
        assert!(!w.stealthed(2), "an unstealthed center grants nothing");
        let center = w.index(1).unwrap();
        w.objects[center].as_mut().unwrap().stealthed = true;
        let permanent = w.index(3).unwrap();
        w.objects[permanent].as_mut().unwrap().can_stealth = true;
        w.grant_temporary_stealth(1, 2, 10);
        w.grant_temporary_stealth(1, 3, 10);
        assert!(w.stealthed(2), "the grant stealths at once");
        assert!(!w.stealthed(3), "permanent stealth waits for its own delay");
        // The module wakes the next frame and counts the grant down once per frame.
        for _ in 0..10 {
            w.step(|_| {});
            assert!(w.stealthed(2), "tick {}", w.tick);
        }
        w.step(|_| {});
        assert!(!w.stealthed(2), "the grant ran out at tick {}", w.tick);
        assert!(!w.object(2).unwrap().can_stealth);
    }
}
