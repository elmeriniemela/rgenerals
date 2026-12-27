//! `NeutronBlastBehavior`: a neutron shell's death kills the infantry and passengers
//! around it and leaves vehicles crewless and neutral. See
//! docs/PROJECTILE.md#neutron-blasts.
use super::*;

/// `NeutronBlastBehaviorModuleData`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeutronBlastData {
    pub radius: f32,
    pub airborne: bool,
    pub allies: bool,
}

impl World {
    /// `NeutronBlastBehavior::onDie`: every living object within BlastRadius (2D from
    /// the center), aircraft and airborne targets only with AffectAirborne.
    pub(super) fn neutron_blast(&mut self, index: usize, data: &NeutronBlastData) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, player, position) = (o.actor.id, o.actor.player, o.position);
        let Some(partition) = self.partition.as_ref() else {
            return;
        };
        let side = self.off_map(position);
        let victims = partition.in_range(position, data.radius, |other| {
            let o = self.object(other)?;
            if Self::effectively_dead(o) || self.off_map(o.position) != side {
                return None;
            }
            let (dx, dy) = (o.position[0] - position[0], o.position[1] - position[1]);
            Some(dx * dx + dy * dy)
        });
        for (victim, _) in victims {
            let Some(o) = self.object(victim) else {
                continue;
            };
            let t = &self.templates[o.template];
            if data.airborne || (!t.is_kind_of("AIRCRAFT") && !o.airborne_target) {
                self.neutron_blast_to_object(id, player, victim, data);
            }
        }
    }
    /// `neutronBlastToObject`.
    fn neutron_blast_to_object(
        &mut self,
        id: u32,
        player: u32,
        victim: u32,
        data: &NeutronBlastData,
    ) {
        let Some(o) = self.object(victim) else { return };
        // getObject()->getRelationship(obj), the player's when the blast is gone.
        let allies = match self.object(id) {
            Some(blast) => {
                self.object_relationship(blast, o) == crate::players::Relationship::Allies
            }
            None => self.player_allies(player, o.actor.player),
        };
        if victim == id || (!data.allies && allies) {
            return;
        }
        let t = &self.templates[o.template];
        let (infantry, vehicle, drone, jumper) = (
            t.is_kind_of("INFANTRY"),
            t.is_kind_of("VEHICLE"),
            t.is_kind_of("DRONE"),
            t.is_kind_of("CLIFF_JUMPER"),
        );
        if infantry {
            self.kill_object(victim);
        }
        // ContainModuleInterface::killAllContained.
        for rider in self.riders(victim) {
            self.kill_object(rider);
        }
        if vehicle && !drone {
            if jumper {
                self.kill_object(victim);
            } else {
                self.make_unmanned(victim);
                // Clear any terrain decals here.
                if let Some(i) = self.index(victim) {
                    self.objects[i].as_mut().unwrap().decal_mark = Some(DecalMark::None);
                }
            }
        }
    }
    /// DISABLED_UNMANNED: the vehicle idles, is deselected for every player and joins
    /// the neutral player's team.
    ///
    /// `Object::setDisabledUntil(DISABLED_UNMANNED)` on a non-drone first plays the
    /// SplatterVehiclePilotsBrain sound. A template with a CARBOMB weapon set (the
    /// civilian vehicles) blows up, its last damager scoring the kill: the driver's
    /// dead-man's trigger. Any other vehicle loses its veterancy
    /// (`setExperienceAndLevel(0)`) and its first AutoHealBehavior's upgrade.
    pub(super) fn make_unmanned(&mut self, id: u32) {
        let Some(index) = self.index(id) else { return };
        let o = self.objects[index].as_ref().unwrap();
        let t = &self.templates[o.template];
        if !t.is_kind_of("DRONE") {
            let (position, source) = (o.position, o.last_damage_source);
            let flag = 1 << crate::weapon_set::WEAPONSET_CARBOMB;
            let car_bomb = t
                .weapon_set(flag)
                .is_some_and(|s| t.weapon_sets[s].conditions & flag != 0);
            self.sound(
                id,
                SoundSource::Misc("SplatterVehiclePilotsBrain"),
                Some(position),
                None,
            );
            if car_bomb {
                if let Some(source) = source.filter(|&s| self.object(s).is_some()) {
                    self.score_the_kill(source, index);
                }
                self.kill_object(id);
                return;
            }
            self.set_veterancy_level(index, 0, false);
            self.objects[index].as_mut().unwrap().experience = 0;
            self.undo_auto_heal_upgrade(index);
        }
        self.objects[index].as_mut().unwrap().unmanned = true;
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
        });
        for selection in self.selections.values_mut() {
            selection.retain(|&object| object != id);
        }
        self.set_object_team(id, MAP_PLAYER_BASE);
    }
    /// `PhysicsBehavior::onCollide`'s special case: an infantry colliding with the
    /// unmanned vehicle it was sent into clears DISABLED_UNMANNED, the vehicle
    /// defects to the infantry's team (`Object::defect`: VoiceDefect and the
    /// defection flash) and takes over its script name, and the infantry goes.
    pub(super) fn crew_unmanned(&mut self, infantry: u32, vehicle: u32) {
        let Some(o) = self.object(infantry) else {
            return;
        };
        let (player, team, instance) = (o.actor.player, o.team, o.team_instance);
        let Some(index) = self.index(vehicle) else {
            return;
        };
        let v = self.objects[index].as_mut().unwrap();
        v.unmanned = false;
        if v.decal_mark == Some(DecalMark::None) {
            v.decal_mark = None;
        }
        // Object::setCaptured, for SKIRMISH_PLAYER_HAS_COMPARISON_CAPTURED_UNITS.
        v.captured = true;
        self.defect(vehicle, player, 0);
        if self
            .object(vehicle)
            .is_some_and(|v| v.actor.player == player)
            && let Some(prototype) = team
        {
            self.join_team(index, prototype);
            self.objects[index]
                .as_mut()
                .unwrap()
                .set_team_instance(instance, &mut self.team_joins);
        }
        self.transfer_object_name(infantry, vehicle);
        self.queue_destroy(infantry);
    }
}

/// `NeutronMissileUpdateModuleData` (rates per frame, the turn rate in radians).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeutronMissileData {
    pub initial_dist: f32,
    pub max_turn_rate: f32,
    pub forward_damping: f32,
    pub relative_speed: f32,
    pub from_above: f32,
    pub accel_factor: f32,
    pub special_time: u32,
    pub special_height: f32,
    /// SpecialJitterDistance.
    #[serde(default)]
    pub jitter: f32,
    /// LaunchFX and IgnitionFX.
    #[serde(default)]
    pub launch_fx: Option<String>,
    #[serde(default)]
    pub ignition_fx: Option<String>,
    /// DeliveryDecal and DeliveryDecalRadius.
    #[serde(default)]
    pub decal: Option<(RadiusDecalTemplate, f32)>,
}

/// `NeutronMissileUpdate::MissileStateType` after the launch call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MissileState {
    Launch,
    Attack,
    Dead,
}

/// A fired neutron missile's flight.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NeutronMissile {
    pub state: MissileState,
    pub launcher: u32,
    pub target: [f32; 3],
    pub intermediate: [f32; 3],
    pub velocity: [f32; 3],
    /// The forward (X) axis of the missile's transform.
    pub forward: [f32; 3],
    pub launched: bool,
    pub armed: bool,
    pub no_turn_left: f32,
    pub reached_intermediate: bool,
    pub launch_frame: u32,
    pub launch_height: f32,
    /// The fired temp weapon, whose ProjectileExhaust (`m_exhaustSysTmpl`) the client
    /// attaches at ignition.
    #[serde(default)]
    pub weapon: String,
    /// The drawable's instance offset along the missile's own Y and Z axes
    /// (`setInstanceMatrix`), shaking it during the launch rise.
    #[serde(default)]
    pub jitter: [f32; 2],
}

/// `STRAIGHT_DOWN_SLOW_FACTOR`.
const STRAIGHT_DOWN_SLOW_FACTOR: f32 = 0.5;

fn length(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
fn normalized(v: [f32; 3]) -> [f32; 3] {
    let l = length(v);
    if l > 0.0 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        v
    }
}

/// `calcTransform`'s new forward direction: straight at the point when within the
/// turn rate, else turned by the rate about the axis perpendicular to both.
fn turn_toward(forward: [f32; 3], from: [f32; 3], to: [f32; 3], rate: f32) -> [f32; 3] {
    let other = normalized([to[0] - from[0], to[1] - from[1], to[2] - from[2]]);
    let c =
        (forward[0] * other[0] + forward[1] * other[1] + forward[2] * other[2]).clamp(-1.0, 1.0);
    if rgenerals_compat::numeric::acos(c).abs() < rate {
        return other;
    }
    // Rodrigues' rotation of forward about the normalized cross product.
    let axis = normalized([
        forward[1] * other[2] - forward[2] * other[1],
        forward[2] * other[0] - forward[0] * other[2],
        forward[0] * other[1] - forward[1] * other[0],
    ]);
    let (s, c) = rgenerals_compat::numeric::sin_cos(rate);
    let dot = axis[0] * forward[0] + axis[1] * forward[1] + axis[2] * forward[2];
    let cross = [
        axis[1] * forward[2] - axis[2] * forward[1],
        axis[2] * forward[0] - axis[0] * forward[2],
        axis[0] * forward[1] - axis[1] * forward[0],
    ];
    std::array::from_fn(|i| forward[i] * c + cross[i] * s + axis[i] * dot * (1.0 - c))
}

impl World {
    pub(super) fn neutron_missile_data(&self, index: usize) -> Option<NeutronMissileData> {
        self.objects[index]
            .as_ref()?
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::NeutronMissile { data, .. } => Some(data.clone()),
                _ => None,
            })
    }
    /// `Weapon::fireWeaponTemplate`'s projectile branch for a temp weapon whose shell
    /// has NeutronMissileUpdate: the shell joins the source's team and
    /// `projectileLaunchAtObjectOrPosition` aims it at the position. A shell without a
    /// projectile update is put at the position; one that flies as a
    /// DumbProjectileBehavior or MissileAIUpdate launches as a slot weapon's shell
    /// does, from the source's PRIMARY launch bone (a mod's cluster bombs).
    pub(super) fn fire_temp_projectile(
        &mut self,
        source: u32,
        weapon: &str,
        shell: &str,
        at: [f32; 3],
    ) {
        let Some((player, position)) = self.object(source).map(|o| (o.actor.player, o.position))
        else {
            return;
        };
        let Some(t) = self.templates.iter().find(|t| t.name == shell) else {
            return;
        };
        let neutron = t
            .modules
            .iter()
            .any(|m| matches!(m.data, ModuleData::NeutronMissile { .. }));
        // DumbProjectileBehavior and MissileAIUpdate are the other
        // ProjectileUpdateInterfaces.
        let other_update = t.modules.iter().any(|m| match &m.data {
            ModuleData::Projectile { .. } | ModuleData::Missile { .. } => true,
            ModuleData::Stub { name, .. } => {
                name == "DumbProjectileBehavior" || name == "MissileAIUpdate"
            }
            _ => false,
        });
        if other_update {
            let temp = self.retained.temp_weapons.get(weapon);
            let Some((temp, flight)) = temp.and_then(|t| Some((t.clone(), t.shell.clone()?)))
            else {
                self.boundary(
                    source,
                    format!("weapon: temp projectile weapon {weapon} not ported"),
                );
                return;
            };
            let index = self.index(source).unwrap();
            self.launch_shell(
                index,
                0,
                0,
                Some(at),
                super::projectile::Shell {
                    weapon: flight,
                    damage: temp.damage,
                    damage_type: temp.damage_type,
                    death_type: temp.death_type,
                    bonus_set: temp.bonus,
                },
            );
            return;
        }
        if !neutron {
            // A projectile without a ProjectileUpdateInterface (a neutron mine's
            // NeutronBlastObject) is just put at the destination.
            if let Some(id) = self.new_payload_object(shell, player, at, 0.0) {
                let index = self.index(id).unwrap();
                self.objects[index].as_mut().unwrap().producer = source;
            }
            return;
        }
        let Some(id) = self.new_payload_object(shell, player, position, 0.0) else {
            return;
        };
        let index = self.index(id).unwrap();
        let data = self.neutron_missile_data(index).unwrap();
        // The launcher's PhysicsBehavior velocity carries over.
        let velocity = self
            .physics
            .get(&source)
            .map_or([0.0; 3], |(_, p)| p.snapshot().velocity);
        let mut intermediate = at;
        intermediate[2] += data.from_above;
        let o = self.objects[index].as_mut().unwrap();
        o.producer = source;
        o.neutron = Some(Box::new(NeutronMissile {
            state: MissileState::Launch,
            launcher: source,
            target: at,
            intermediate,
            velocity,
            forward: [1.0, 0.0, 0.0],
            launched: false,
            armed: false,
            no_turn_left: data.initial_dist,
            reached_intermediate: true,
            launch_frame: 0,
            launch_height: 0.0,
            weapon: weapon.to_owned(),
            jitter: [0.0; 2],
        }));
    }
    /// A fired neutron missile's flight state.
    pub fn neutron_missile(&self, id: u32) -> Option<&NeutronMissile> {
        self.object(id)?.neutron.as_deref()
    }
    /// NeutronMissileUpdate's m_deliveryDecal: made at the target when fired, cleared
    /// when the missile detonates or dies.
    pub(super) fn neutron_decal(o: &Object) -> Option<(&RadiusDecalTemplate, f32, [f32; 3])> {
        let m = o.neutron.as_deref()?;
        if m.state == MissileState::Dead || o.actor.health <= 0.0 {
            return None;
        }
        o.modules.iter().find_map(|module| match module {
            ModuleData::NeutronMissile { data, .. } => {
                let (template, radius) = data.decal.as_ref()?;
                Some((template, *radius, m.target))
            }
            _ => None,
        })
    }
    /// `NeutronMissileUpdate::update`.
    pub(super) fn update_neutron_missile(
        &mut self,
        index: usize,
        data: &NeutronMissileData,
    ) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let Some(mut m) = o.neutron.as_deref().cloned() else {
            return SLEEP_NONE;
        };
        let mut position = o.position;
        if !m.reached_intermediate {
            let d: [f32; 3] = std::array::from_fn(|i| position[i] - m.intermediate[i]);
            let bound = self
                .projectiles
                .as_ref()
                .map_or(0.0, |p| p.bounds[o.template].sphere);
            if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= bound * bound {
                m.reached_intermediate = true;
                position = m.intermediate;
                let speed = length(m.velocity);
                m.velocity = [0.0, 0.0, -speed * STRAIGHT_DOWN_SLOW_FACTOR];
            }
        }
        let old = position;
        let attacking = m.state == MissileState::Attack;
        match m.state {
            MissileState::Launch => {
                if !self.neutron_launch(id, &mut m, &mut position, data) {
                    return SLEEP_FOREVER;
                }
            }
            MissileState::Attack => self.neutron_attack(&mut m, &mut position, data),
            MissileState::Dead => {}
        }
        if m.no_turn_left > 0.0 && attacking {
            m.no_turn_left -= length(std::array::from_fn(|i| position[i] - old[i]));
        }
        let _ = self.set_position(id, position);
        if m.forward[0] != 0.0 || m.forward[1] != 0.0 {
            let _ = self.set_orientation(
                id,
                rgenerals_compat::numeric::atan2(m.forward[1], m.forward[0]),
            );
        }
        // isAboveTerrain fails: onCollide with the ground, and an armed warhead
        // detonates (kill, so the die modules run) and stops colliding.
        let state = m.state;
        let armed = m.armed;
        if state != MissileState::Dead
            && position[2] <= self.ground_height(position[0], position[1])
            && armed
        {
            m.state = MissileState::Dead;
            self.objects[index].as_mut().unwrap().neutron = Some(Box::new(m));
            self.kill_object(id);
            return SLEEP_NONE;
        }
        if let Some(o) = self.objects[index].as_mut() {
            o.neutron = Some(Box::new(m));
        }
        SLEEP_NONE
    }
    /// `doLaunch`: the first frame places the missile at the launcher's PRIMARY launch
    /// bone (pristine; the original reads the raised platform's animated bone) and
    /// credits its kills to the launcher. Every launch frame falls by the velocity,
    /// then arms the warhead for ATTACK. Returns false when the launcher is gone and
    /// the missile is destroyed.
    fn neutron_launch(
        &mut self,
        id: u32,
        m: &mut NeutronMissile,
        position: &mut [f32; 3],
        data: &NeutronMissileData,
    ) -> bool {
        if !m.launched {
            let Some(index) = self.index(m.launcher) else {
                self.queue_destroy(id);
                return false;
            };
            let l = self.objects[index].as_ref().unwrap();
            let object = crate::matrix::Matrix::from_yaw(l.position, l.angle);
            let world = match self
                .projectiles
                .as_ref()
                .and_then(|p| p.specs[l.template].launch.as_ref())
            {
                Some(spec) => crate::projectile::launch_transform(&object, spec, 0, 0.0, 0.0),
                None => object,
            };
            *position = world.translation();
            // Rotate_X keeps the bone's X axis: the missile flies along it.
            m.forward = normalized([world.0[0][0], world.0[1][0], world.0[2][0]]);
            if let Some(i) = self.index(id) {
                self.objects[i].as_mut().unwrap().experience_sink = Some(m.launcher);
            }
            m.launched = true;
            if data.from_above != 0.0 {
                m.reached_intermediate = false;
            }
            m.launch_height = position[2];
            m.launch_frame = self.tick;
            self.neutron_fx(id, data.launch_fx.as_deref(), *position, m.forward);
        }
        for (p, v) in position.iter_mut().zip(m.velocity) {
            *p += v;
        }
        self.neutron_fx(id, data.ignition_fx.as_deref(), *position, m.forward);
        m.state = MissileState::Attack;
        m.armed = true;
        true
    }
    /// `FXList::doFXObj` at the missile, which is already placed (the logic's position
    /// is set after the update).
    fn neutron_fx(&mut self, id: u32, fx: Option<&str>, position: [f32; 3], forward: [f32; 3]) {
        let (Some(fx), Some(player)) = (fx, self.object(id).map(|o| o.actor.player)) else {
            return;
        };
        let angle = if forward[0] != 0.0 || forward[1] != 0.0 {
            rgenerals_compat::numeric::atan2(forward[1], forward[0])
        } else {
            self.object(id).map_or(0.0, |o| o.angle)
        };
        self.effects.push(Effect {
            object: Some(id),
            fx: fx.to_owned(),
            position,
            angle: Some(angle),
            player: Some(player),
            concealed_by: vec![],
            radius: 0.0,
        });
    }
    /// `doAttack`: turn toward the point above the target (then the target) once past
    /// DistanceToTravelBeforeTurning, accelerate along the heading against
    /// ForwardDamping, and during SpecialSpeedTime rise on the quadratic launch curve.
    fn neutron_attack(
        &mut self,
        m: &mut NeutronMissile,
        position: &mut [f32; 3],
        data: &NeutronMissileData,
    ) {
        let mut speed = data.relative_speed;
        if data.from_above != 0.0 && m.reached_intermediate {
            speed *= STRAIGHT_DOWN_SLOW_FACTOR;
        }
        if m.no_turn_left <= 0.0 {
            let aim = if m.reached_intermediate {
                m.target
            } else {
                m.intermediate
            };
            m.forward = turn_toward(m.forward, *position, aim, data.max_turn_rate);
        }
        let dir = normalized(m.forward);
        for (v, d) in m.velocity.iter_mut().zip(dir) {
            *v += speed * d - data.forward_damping * *v;
        }
        let now = self.tick;
        if data.special_time > 0 && now <= m.launch_frame + data.special_time {
            // setInstanceMatrix(NULL), then the jitter while rising.
            m.jitter = [0.0; 2];
            let elapsed = now - m.launch_frame;
            if elapsed < data.special_time {
                let t = elapsed as f32 / data.special_time as f32;
                let accel = data.accel_factor.max(0.01);
                let z = m.launch_height + ((accel * t) * (accel * t) / accel) * data.special_height;
                m.velocity = [0.0, 0.0, z - position[2]];
                if data.jitter > 0.0 {
                    let amplitude = (1.0 - t) * data.jitter;
                    let y = self.random.logic.real(-1.0, 1.0) * amplitude;
                    let z = self.random.logic.real(-1.0, 1.0) * amplitude;
                    m.jitter = [y, z];
                }
            }
        }
        for (p, v) in position.iter_mut().zip(m.velocity) {
            *p += v;
        }
    }
}

/// One `BlastInfo` of NeutronMissileSlowDeathBehavior, delays in frames.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeutronWave {
    pub delay: f32,
    pub scorch_delay: f32,
    pub inner: f32,
    pub outer: f32,
    pub max_damage: f32,
    pub min_damage: f32,
    pub topple_speed: f32,
}

/// NeutronMissileSlowDeathBehavior's progress: the frame its slow death activated and
/// the waves (bit per blast) already dealt.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeutronWaves {
    pub activation: u32,
    pub done: u16,
    /// `m_scorchPlaced`.
    #[serde(default)]
    pub scorched: bool,
    /// `m_completedScorchBlasts`, a bit per blast.
    #[serde(default)]
    pub scorch_done: u16,
}

impl World {
    /// `NeutronMissileSlowDeathBehavior::update` after the base slow death: each
    /// enabled wave whose delay has passed since activation topples and damages
    /// everything within its outer radius (2D) once, and after its ScorchDelay sets
    /// MODELCONDITION_BURNED on everything there (`doScorchBlast`).
    pub(super) fn neutron_waves(&mut self, index: usize, waves: &[NeutronWave], scorch: f32) {
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        let (id, position) = (o.actor.id, o.position);
        let progress = o.neutron_waves.get_or_insert(NeutronWaves {
            activation: now,
            done: 0,
            scorched: false,
            scorch_done: 0,
        });
        let (activation, mut done, mut scorch_done) =
            (progress.activation, progress.done, progress.scorch_done);
        for (i, wave) in waves.iter().enumerate() {
            let age = (now - activation) as f32;
            if done & (1 << i) == 0 && age > wave.delay {
                done |= 1 << i;
                // The first damaging blast places ScorchMarkSize's SCORCH_1 once.
                if self.neutron_wave(id, position, wave) {
                    let o = self.objects[index].as_mut().unwrap();
                    let w = o.neutron_waves.as_mut().unwrap();
                    if !w.scorched {
                        w.scorched = true;
                        self.notices.push(Notice::Scorch {
                            position,
                            radius: scorch,
                            kind: 0,
                        });
                    }
                }
            }
            if scorch_done & (1 << i) == 0 && age > wave.scorch_delay {
                scorch_done |= 1 << i;
                self.neutron_scorch_blast(position, wave.outer);
            }
        }
        if let Some(o) = self.objects[index].as_mut() {
            let w = o.neutron_waves.as_mut().unwrap();
            (w.done, w.scorch_done) = (done, scorch_done);
        }
    }
    /// The drawable's shadows were switched off (`setShadowsEnabled(FALSE)`): a
    /// neutron scorch blast's shrubbery. Topples and sinking infantry deaths are
    /// [`World::toppling`] and [`World::sinking_infantry_death`].
    pub fn shadows_disabled(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.shadows_disabled)
    }
    /// `doScorchBlast`: everything within the outer radius (2D) looks burned and
    /// shrubbery loses its shadows. Its ignition is commented out in the original.
    fn neutron_scorch_blast(&mut self, position: [f32; 3], outer: f32) {
        let Some(partition) = self.partition.as_ref().filter(|_| outer != 0.0) else {
            return;
        };
        let others = partition.in_range(position, outer, |other| {
            let o = self.object(other)?;
            let (dx, dy) = (o.position[0] - position[0], o.position[1] - position[1]);
            Some(dx * dx + dy * dy)
        });
        for (other, _) in others {
            if let Some(j) = self.index(other) {
                let shrubbery = self.templates[self.objects[j].as_ref().unwrap().template]
                    .is_kind_of("SHRUBBERY");
                let o = self.objects[j].as_mut().unwrap();
                o.conditions.burned = true;
                // Trees lose their shadows (W3DTreeDraw ignores it).
                o.shadows_disabled |= shrubbery;
            }
        }
    }
    /// `doBlast`: EXPLOSION damage with EXPLODED deaths, full inside the inner radius
    /// and falling off linearly (3D distance) to the outer, never below the minimum.
    /// Whether it damaged anything.
    fn neutron_wave(&mut self, id: u32, position: [f32; 3], wave: &NeutronWave) -> bool {
        if wave.outer == 0.0 {
            return false;
        }
        let Some(partition) = self.partition.as_ref() else {
            return false;
        };
        let mut damaged = false;
        let others = partition.in_range(position, wave.outer, |other| {
            let o = self.object(other)?;
            let (dx, dy) = (o.position[0] - position[0], o.position[1] - position[1]);
            Some(dx * dx + dy * dy)
        });
        for (other, _) in others {
            let Some(j) = self.index(other) else { continue };
            let p = self.objects[j].as_ref().unwrap().position;
            let force = [p[0] - position[0], p[1] - position[1], p[2] - position[2]];
            self.topple(
                j,
                [force[0], force[1]],
                wave.topple_speed,
                super::topple::NO_BOUNCE,
            );
            let dist = length(force);
            let amount = if dist <= wave.inner {
                wave.max_damage
            } else {
                let percent = 1.0 - (dist - wave.inner) / (wave.outer - wave.inner + 0.01);
                (wave.max_damage * percent).max(wave.min_damage)
            };
            if amount != 0.0 {
                self.damage_from(
                    other,
                    id,
                    amount,
                    crate::damage_types::DamageType::Explosion,
                    "EXPLODED",
                );
                damaged = true;
            }
        }
        damaged
    }
}
