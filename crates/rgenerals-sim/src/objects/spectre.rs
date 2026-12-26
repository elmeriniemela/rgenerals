//! SpectreGunshipDeploymentUpdate and SpectreGunshipUpdate. See docs/AIRCRAFT.md.
use super::special_power::Target;
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deployment {
    pub power: String,
    pub gunship: String,
    pub science: Option<String>,
    /// TheGunshipCreateLocTypeNames index.
    pub location: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub power: String,
    pub gunner: String,
    pub howitzer: String,
    pub firing_rate: u32,
    pub orbit_frames: u32,
    pub follow_lag: u32,
    pub attack_radius: f32,
    pub strafe_increment: f32,
    pub insertion_slope: f32,
    pub scatter: f32,
    pub reticle_radius: f32,
    pub orbit_radius: f32,
    /// The source gates strafing progression on the particle template's existence.
    pub strafe_effect: bool,
    /// `AttackAreaDecal` and `TargetingReticleDecal`.
    #[serde(default)]
    pub decals: [RadiusDecalTemplate; 2],
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, serde::Deserialize)]
enum State {
    Inserting,
    Orbiting,
    Departing,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub(super) struct Run {
    state: State,
    center: [f32; 3],
    destination: [f32; 3],
    gunner_target: [f32; 3],
    shoot_at: [f32; 3],
    satellite: [f32; 3],
    escape: u32,
    follow_counter: u32,
}

fn length(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
fn delta(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

impl World {
    /// HelixContain's and OverlordContain's (with exactly one rider)
    /// onBodyDamageStateChange -> ActiveBody::setDamageState.
    pub(super) fn helix_damage_state_changed(&mut self, index: usize, before: f32, maximum: f32) {
        let o = self.objects[index].as_ref().unwrap();
        let overlord_rider = Self::transport_data_of(o)
            .filter(|d| d.overlord.is_some())
            .and(o.contain.as_ref())
            .filter(|c| c.riders.len() == 1)
            .map(|c| c.riders[0]);
        let Some(rider) = o.portable_rider.or(overlord_rider) else {
            return;
        };
        let ratio = before / maximum;
        let old = if ratio <= 0.0 {
            body::BodyDamage::Rubble
        } else if ratio <= self.body_rules.really_damaged {
            body::BodyDamage::ReallyDamaged
        } else if ratio <= self.body_rules.damaged {
            body::BodyDamage::Damaged
        } else {
            body::BodyDamage::Pristine
        };
        let state = self.damage_state(o);
        if state == old || state == body::BodyDamage::Rubble {
            return;
        }
        let ratio = match state {
            body::BodyDamage::Pristine => 1.0,
            body::BodyDamage::Damaged => self.body_rules.damaged,
            body::BodyDamage::ReallyDamaged => self.body_rules.really_damaged,
            body::BodyDamage::Rubble => unreachable!(),
        };
        if let Some(ri) = self.index(rider) {
            let r = self.objects[ri].as_mut().unwrap();
            r.actor.health = (r.max_health * ratio - 1.0).max(0.0);
        }
    }
    fn spectre_data(&self, id: u32) -> Option<Data> {
        self.object(id)?.modules.iter().find_map(|m| match m {
            ModuleData::SpectreGunship { data, .. } => Some(data.clone()),
            _ => None,
        })
    }

    /// Both modules' initiateIntentToDoSpecialPower. The caller already checked
    /// science, pause, recharge, construction and disable state.
    pub(super) fn initiate_spectre(
        &mut self,
        id: u32,
        power: &str,
        target: Target,
        forced: bool,
    ) -> bool {
        let Some(o) = self.object(id) else {
            return false;
        };
        let player = o.actor.player;
        let deployment = o.modules.iter().find_map(|m| match m {
            ModuleData::SpectreDeployment { data, .. }
                if data.power == power
                    && data
                        .science
                        .as_ref()
                        .is_none_or(|s| self.has_science(player, s)) =>
            {
                Some(data.clone())
            }
            _ => None,
        });
        let ship_data = self.spectre_data(id).filter(|d| d.power == power);
        if deployment.is_none() && ship_data.is_none() {
            return false;
        }
        let at = match target {
            Target::At(p, _) => p,
            Target::Object(v) => match self.object(v) {
                Some(o) => o.position,
                None => return true,
            },
            Target::None => return true,
        };
        if let Some(d) = deployment {
            let origin = self.object(id).unwrap().position;
            let mut start = match d.location {
                0 => self.closest_edge_point(origin),
                1 => self.farthest_edge_point(origin),
                2 => self.closest_edge_point(at),
                _ => self.farthest_edge_point(at),
            };
            // Deployment's m_gunshipOrbitRadius is neither initialized nor parsed
            // in the source. Its undefined extra off-map offset is taken as zero.
            start[2] = 0.0;
            let angle = rgenerals_compat::numeric::atan2(at[1] - start[1], at[0] - start[0]);
            let Some(ship) = self.new_payload_object(&d.gunship, player, start, angle) else {
                self.boundary(id, "spectre: gunship template not prepared");
                return true;
            };
            let index = self.index(ship).unwrap();
            self.objects[index].as_mut().unwrap().producer = id;
            let preferred = self
                .locomotors
                .get(&ship)
                .and_then(|l| l.definition().air.as_ref())
                .map_or(0.0, |a| a.preferred_height);
            start[2] = preferred;
            self.set_position(ship, start)
                .expect("Spectre creation position");
            if let Some(slot) = self
                .object(ship)
                .unwrap()
                .special_powers
                .iter()
                .position(|p| p.power == power)
            {
                self.trigger_special_power(ship, slot, power, Some(at));
                self.start_spectre(ship, at, forced);
            }
            self.selections.insert(player, vec![ship]);
            self.create_group();
        } else {
            self.start_spectre(id, at, forced);
            return true;
        }
        let slot = self
            .object(id)
            .unwrap()
            .special_powers
            .iter()
            .position(|p| p.power == power)
            .unwrap();
        self.trigger_special_power(id, slot, power, Some(at));
        true
    }

    fn start_spectre(&mut self, id: u32, at: [f32; 3], forced: bool) {
        let Some(d) = self.spectre_data(id) else {
            return;
        };
        let index = self.index(id).unwrap();
        // Script commands set only m_initialTargetPosition, leaving the other
        // targeting coordinates at their previous (initially zero) values.
        let old = self.objects[index].as_mut().unwrap().spectre.take();
        let (destination, gunner_target) = if forced {
            old.as_ref()
                .map_or(([0.0; 3], [0.0; 3]), |r| (r.destination, r.gunner_target))
        } else {
            (at, at)
        };
        // onObjectCreated records the new object's zero position before deployment
        // places it. Only XY are changed while orbiting.
        let satellite = old.as_ref().map_or([0.0; 3], |r| r.satellite);
        self.spectre_locomotor(id, true);
        if self
            .object(id)
            .unwrap()
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::HelixPortable { .. }))
        {
            let player = self.object(id).unwrap().actor.player;
            if let Some(gunner) = self.new_payload_object(&d.gunner, player, [0.0; 3], 0.0) {
                let gi = self.index(gunner).unwrap();
                self.objects[gi].as_mut().unwrap().contained_by = Some(id);
                self.objects[gi].as_mut().unwrap().paralyzed_until = u32::MAX;
                self.objects[index].as_mut().unwrap().portable_rider = Some(gunner);
            } else {
                self.boundary(id, "spectre: gunner template not prepared");
            }
        }
        self.objects[index]
            .as_mut()
            .unwrap()
            .conditions
            .jet_afterburner = true;
        self.objects[index]
            .as_mut()
            .unwrap()
            .conditions
            .spectre_door_open = Some(false);
        self.objects[index].as_mut().unwrap().spectre = Some(Run {
            state: State::Inserting,
            center: at,
            destination,
            gunner_target,
            shoot_at: old.as_ref().map_or([0.0; 3], |r| r.shoot_at),
            satellite,
            escape: 0,
            follow_counter: old.map_or(0, |r| r.follow_counter),
        });
        if let Some(slot) = self
            .object(id)
            .unwrap()
            .special_powers
            .iter()
            .position(|p| p.power == d.power)
        {
            self.trigger_special_power(id, slot, &d.power, Some(at));
        }
    }

    fn spectre_locomotor(&mut self, id: u32, transit: bool) {
        let index = self.index(id).unwrap();
        self.choose_set(
            index,
            if transit {
                LOCOMOTORSET_PANIC
            } else {
                LOCOMOTORSET_NORMAL
            },
        )
        .expect("Spectre locomotor set");
        if let Some(l) = self.locomotors.get_mut(&id) {
            l.set_ultra_accurate_only(true);
        }
        if let Some(m) = self.objects[index]
            .as_mut()
            .unwrap()
            .ai
            .as_mut()
            .and_then(Ai::motion_mut)
        {
            m.set_precise_air_movement(true);
        }
    }

    pub(super) fn update_helix_portable(&mut self, index: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let (position, angle, rider) = (o.position, o.angle, o.portable_rider);
        if let Some(id) = rider
            && self.object(id).is_some()
        {
            self.set_position(id, position).expect("portable position");
            self.set_orientation(id, angle).expect("portable heading");
        }
        SLEEP_NONE
    }

    pub(super) fn update_spectre(&mut self, index: usize, slot: usize) -> u32 {
        let o = self.objects[index].as_mut().unwrap();
        if Self::effectively_dead(o) {
            return SLEEP_FOREVER;
        }
        let id = o.actor.id;
        let Some(mut run) = o.spectre.take() else {
            return SLEEP_NONE;
        };
        let ModuleData::SpectreGunship { data: d, .. } = o.modules[slot].clone() else {
            unreachable!()
        };
        let (position, angle, gunner) = (o.position, o.angle, o.portable_rider);
        if run.state != State::Departing {
            let diff = [
                position[0] - run.center[0],
                position[1] - run.center[1],
                0.0,
            ];
            let distance = length(diff);
            let p = if distance > 0.0 {
                diff.map(|v| v / distance)
            } else {
                [0.0; 3]
            };
            let slope = d.insertion_slope.clamp(0.5, 0.8);
            run.satellite[0] =
                run.center[0] + (p[0] * slope - p[1] * (1.0 - slope)) * d.orbit_radius;
            run.satellite[1] =
                run.center[1] + (p[1] * slope + p[0] * (1.0 - slope)) * d.orbit_radius;
            self.spectre_move(id, run.satellite);
            let diff = delta(run.center, run.destination);
            let distance_from_cursor = length(diff);
            let constraint = d.attack_radius - d.reticle_radius;
            if distance_from_cursor > constraint && distance_from_cursor > 0.0 {
                run.destination[0] = run.center[0] - diff[0] / distance_from_cursor * constraint;
                run.destination[1] = run.center[1] - diff[1] / distance_from_cursor * constraint;
            }
            if run.state == State::Inserting && distance < d.orbit_radius {
                run.state = State::Orbiting;
                self.objects[index]
                    .as_mut()
                    .unwrap()
                    .conditions
                    .jet_afterburner = false;
                self.objects[index]
                    .as_mut()
                    .unwrap()
                    .conditions
                    .spectre_door_open = Some(true);
                run.escape = self.tick + d.orbit_frames;
                if let Some(gi) = gunner.and_then(|id| self.index(id)) {
                    self.objects[gi].as_mut().unwrap().paralyzed_until = 0;
                }
                self.spectre_locomotor(id, false);
            }
        }
        if run.state == State::Orbiting {
            if self.tick >= run.escape {
                if let Some(gunner) = gunner {
                    if let Some(i) = self.index(gunner) {
                        self.objects[i].as_mut().unwrap().paralyzed_until = u32::MAX;
                    }
                    self.queue_destroy(gunner);
                }
                self.objects[index].as_mut().unwrap().portable_rider = None;
                run.state = State::Departing;
                self.objects[index]
                    .as_mut()
                    .unwrap()
                    .conditions
                    .jet_afterburner = true;
                self.objects[index]
                    .as_mut()
                    .unwrap()
                    .conditions
                    .spectre_door_open = Some(false);
                self.spectre_move(
                    id,
                    [
                        position[0] + rgenerals_compat::numeric::cos(angle) * 99999.0,
                        position[1] + rgenerals_compat::numeric::sin(angle) * 99999.0,
                        position[2],
                    ],
                );
                self.spectre_locomotor(id, true);
            } else {
                if d.firing_rate > 0 && self.tick.is_multiple_of(d.firing_rate) {
                    run.shoot_at = run.destination;
                    let mut victim =
                        self.spectre_target(id, run.destination, d.reticle_radius, d.orbit_radius);
                    if victim.is_none() && self.ai_controlled(id) {
                        victim =
                            self.spectre_target(id, run.center, d.attack_radius, d.orbit_radius);
                        if let Some(v) = victim {
                            run.shoot_at = self.object(v).unwrap().position;
                        }
                    }
                    if let Some(gunner) = gunner
                        && self.object(gunner).is_some()
                    {
                        if let Some(target) = victim {
                            self.command(
                                gunner,
                                CommandSource::Ai,
                                |ai, view, rng, effects, _, ctx| {
                                    ai.attack_object(
                                        view,
                                        gunner,
                                        rng,
                                        effects,
                                        ctx,
                                        target,
                                        false,
                                        false,
                                        CommandSource::Ai,
                                    )
                                },
                            );
                        } else {
                            self.attack_position_order(
                                gunner,
                                run.gunner_target,
                                CommandSource::Ai,
                                ai::NO_MAX_SHOTS_LIMIT,
                            );
                        }
                    }
                    if run.follow_counter > d.follow_lag && !d.howitzer.is_empty() {
                        let offs = d.scatter as i32;
                        let at = [
                            run.gunner_target[0] + self.random.logic.int(-offs, offs) as f32,
                            run.gunner_target[1] + self.random.logic.int(-offs, offs) as f32,
                            run.gunner_target[2],
                        ];
                        self.fire_spectre_howitzer(id, &d.howitzer, at);
                        self.sound(id, SoundSource::PerUnit("HowitzerFire"), None, None);
                    }
                }
                if d.strafe_effect
                    && gunner
                        .and_then(|id| self.object(id))
                        .and_then(|o| o.ai.as_ref())
                        .is_some_and(Ai::firing)
                {
                    let diff = delta(run.shoot_at, run.gunner_target);
                    let distance = length(diff);
                    if distance < d.strafe_increment {
                        run.gunner_target = run.shoot_at;
                        run.follow_counter += 1;
                    } else if distance > 0.0 {
                        run.follow_counter = 0;
                        for (p, change) in run.gunner_target.iter_mut().zip(diff) {
                            *p += change / distance * d.strafe_increment;
                        }
                    }
                    self.notices.push(super::Notice::SpectreStrafe {
                        object: id,
                        position: run.gunner_target,
                    });
                }
            }
        } else if run.state == State::Departing && self.off_map(position) {
            self.queue_destroy(id);
        }
        self.objects[index].as_mut().unwrap().spectre = Some(run);
        SLEEP_NONE
    }

    fn spectre_move(&mut self, id: u32, position: [f32; 3]) {
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.move_to_position(
                view,
                id,
                rng,
                effects,
                ctx,
                position,
                true,
                false,
                CommandSource::Ai,
            )
        });
    }

    /// createAndFireTempWeapon uses a fresh weapon, independent of the aircraft's
    /// clip and delay. Projectiles use the aircraft's normal launch transform.
    fn fire_spectre_howitzer(&mut self, id: u32, name: &str, at: [f32; 3]) {
        let index = self.index(id).unwrap();
        let o = self.objects[index].as_ref().unwrap();
        let slot = o.weapons(&self.templates).and_then(|d| {
            (0..3).find(|&slot| {
                d.slot(slot)
                    .is_some_and(|w| w.weapon == name && w.projectile.is_some())
            })
        });
        if let Some(slot) = slot {
            self.launch_projectile(index, 0, slot, Some(at));
        } else {
            self.fire_temp_weapon(name, id, at);
        }
    }

    fn spectre_target(&self, id: u32, at: [f32; 3], radius: f32, orbit: f32) -> Option<u32> {
        let me = self.object(id)?;
        let distance = |other| {
            let o = self.object(other)?;
            let sphere = self.projectiles.as_ref()?.bounds[o.template].sphere;
            let dist = ((o.position[0] - at[0]).powi(2) + (o.position[1] - at[1]).powi(2)).sqrt();
            Some((dist - sphere).max(0.0).powi(2))
        };
        self.partition
            .as_ref()?
            .in_range(at, radius, distance)
            .into_iter()
            .map(|(id, _)| id)
            .find(|&other| {
                let Some(o) = self.object(other) else {
                    return false;
                };
                self.hostile(me, o)
                    && !Self::effectively_dead(o)
                    && self.off_map(me.position) == self.off_map(o.position)
                    && !(o.stealthed && self.tick >= o.detected_until)
                    && !self.stealth_garrisoned_for(o, me.actor.player)
                    && self.clear_to(other, me.actor.player)
                    && self
                        .able_to_attack(me, o, false, CommandSource::Ai)
                        .possible()
                    && ((o.position[0] - me.position[0]).powi(2)
                        + (o.position[1] - me.position[1]).powi(2))
                    .sqrt()
                        > orbit * 0.75
            })
    }

    /// `findSpecialPowerWithOverridableDestinationActive`: the Spectre until it
    /// departs, the Particle Cannon while its beam fires.
    pub fn special_power_override(&self, id: u32) -> Option<String> {
        if let Some(power) = self.particle_beam_overridable(id) {
            return Some(power);
        }
        let o = self.object(id)?;
        (o.spectre.as_ref()?.state != State::Departing)
            .then(|| self.spectre_data(id).unwrap().power)
    }
    /// `findSpecialPowerWithOverridableDestination`: the object accepts driving
    /// input once its power is active.
    pub fn has_overridable_destination(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| {
            o.modules.iter().any(|m| {
                matches!(
                    m,
                    ModuleData::ParticleCannon { .. } | ModuleData::SpectreGunship { .. }
                )
            })
        })
    }

    /// `AIGroup::groupOverrideSpecialPowerDestination` for one member.
    pub(super) fn override_destination(&mut self, id: u32, power: &str, at: [f32; 3]) {
        if self.special_power_override(id).as_deref() != Some(power) {
            return;
        }
        if self.particle_beam_overridable(id).is_some() {
            self.override_particle_beam(id, at);
            return;
        }
        let tick = self.tick;
        let index = self.index(id).unwrap();
        let o = self.objects[index].as_mut().unwrap();
        if !o.disabled(tick) {
            o.spectre.as_mut().unwrap().destination = at;
            let (template, owner) = (o.template, o.actor.player);
            self.notices.push(Notice::LocalSound {
                object: id,
                template,
                source: SoundSource::Field("VoiceAttack"),
                owner,
            });
        }
    }
    /// `RadiusDecalTemplate::createRadiusDecal`'s live decals: SpectreGunshipUpdate's
    /// AttackAreaDecal at the initial target and TargetingReticleDecal at the
    /// constrained override destination, from initiation until cleanUp at departure,
    /// DeliverPayloadAIUpdate's DeliveryDecal at the target until HeadOffMapState,
    /// NeutronMissileUpdate's DeliveryDecal at its target until it detonates,
    /// and DynamicShroudClearingRangeUpdate's grid decals while the range grows.
    /// An empty texture or a radius of zero makes none.
    pub fn radius_decals(&self) -> Vec<RadiusDecal<'_>> {
        let mut out = vec![];
        for o in self.objects() {
            let owner = o.actor.player;
            if let Some(run) = o.spectre.as_ref().filter(|r| r.state != State::Departing)
                && let Some(ModuleData::SpectreGunship { data: d, .. }) = o
                    .modules
                    .iter()
                    .find(|m| matches!(m, ModuleData::SpectreGunship { .. }))
            {
                for (template, position, radius) in [
                    (&d.decals[0], run.center, d.attack_radius),
                    (&d.decals[1], run.destination, d.reticle_radius),
                ] {
                    out.push(RadiusDecal {
                        template,
                        owner,
                        position,
                        radius,
                        opacity: None,
                        frame: o.actor.death_tick,
                    });
                }
            }
            if let Some((template, radius, position)) = self
                .delivery_decal(o.actor.id)
                .or_else(|| Self::neutron_decal(o))
            {
                out.push(RadiusDecal {
                    template,
                    owner,
                    position,
                    radius,
                    opacity: None,
                    frame: None,
                });
            }
            self.grid_decals(o, &mut out);
        }
        out.retain(|d| !d.template.texture.is_empty() && d.radius > 0.0);
        out
    }
}
