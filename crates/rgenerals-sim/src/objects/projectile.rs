//! World integration of projectile weapons: `Weapon::fireWeaponTemplate`'s
//! projectile branch, `DumbProjectileBehavior`'s per-frame update and detonation,
//! and `WeaponTemplate::dealDamageInternal`'s radius loop. See docs/PROJECTILE.md.
use super::*;
use crate::matrix::Matrix;
use crate::projectile::{self as proj, Flight, LaunchSpec};
use rgenerals_compat::numeric::atan2;
use std::f32::consts::PI;

/// Host-prepared per-template inputs.
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
pub struct ProjectileSpec {
    /// Pristine launch data of the template's first PRIMARY barrel.
    pub launch: Option<LaunchSpec>,
    /// The same for SECONDARY and TERTIARY projectile weapons.
    #[serde(default, skip_serializing_if = "no_extra_launch")]
    pub extra_launch: [Option<LaunchSpec>; 2],
    /// GeometryHeight (bounding sphere and center for radius damage).
    pub height: f32,
    /// Per slot: `getBarrelCount` of the default condition state and the weapon's
    /// ShotsPerBarrel.
    #[serde(default)]
    pub barrels: [Barrels; 3],
    /// A MissileAIUpdate template's SET_NORMAL THRUST locomotor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missile_locomotor: Option<crate::locomotor::Definition>,
    /// Every condition state and alias in file order, each with its own model posed
    /// at its first animation (none when all launch as the default state).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<LaunchVariant>,
}

/// One condition state's launch data (`findBestInfo` at each shot).
#[derive(Debug, Clone, Default, PartialEq, Serialize, serde::Deserialize)]
pub struct LaunchVariant {
    /// The state's model condition names, matched against
    /// `World::logic_conditions`.
    pub conditions: Vec<String>,
    pub launch: [Option<LaunchSpec>; 3],
    pub barrels: [Barrels; 3],
}

impl ProjectileSpec {
    /// The launch data and barrels of `slot` in the state `findBestInfo` picks for the
    /// held model conditions (`World::logic_conditions`).
    pub fn for_state(&self, slot: usize, held: &[&str]) -> (Option<&LaunchSpec>, Barrels) {
        let best = crate::weapon_set::best_state(
            self.variants.iter().map(|v| v.conditions.as_slice()),
            held,
        )
        .map(|i| &self.variants[i]);
        let default = if slot == 0 {
            self.launch.as_ref()
        } else {
            self.extra_launch[slot - 1].as_ref()
        };
        match best {
            Some(v) => (v.launch[slot].as_ref().or(default), v.barrels[slot]),
            None => (default, self.barrels[slot]),
        }
    }
}

fn no_extra_launch(v: &[Option<LaunchSpec>; 2]) -> bool {
    v.iter().all(Option::is_none)
}

/// Projectile weapons enabled on a world: specs and the shells in flight.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct System {
    pub(super) specs: Vec<ProjectileSpec>,
    pub(super) bounds: Vec<proj::Bounds>,
    pub(super) flights: BTreeMap<u32, Flight>,
    pub(super) missiles: BTreeMap<u32, crate::missile::Missile>,
    /// The projectiles that detonated with a weapon during the last step, and where:
    /// the client's ProjectileDetonationFX (fireWeaponTemplate). Not world state.
    pub(super) detonations: Vec<(u32, [f32; 3])>,
}
/// A weapon slot's barrels (`validateWeaponBarrelInfo`) and `ShotsPerBarrel`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Barrels {
    pub count: u32,
    pub shots: u32,
}
impl System {
    pub fn missiles(&self) -> &BTreeMap<u32, crate::missile::Missile> {
        &self.missiles
    }
    pub fn flights(&self) -> &BTreeMap<u32, Flight> {
        &self.flights
    }
    pub(super) fn hash_state(&self, crc: &mut Crc) {
        crc.update(b"projectile-flight-v1");
        for (&id, f) in &self.flights {
            let mut word = |v: u32| crc.update(&v.to_le_bytes());
            word(id);
            word(f.launcher);
            word(f.victim.unwrap_or(u32::MAX));
            word(f.lifespan_frame);
            word(f.step as u32);
            word(f.segments as u32);
            word(u32::from(f.detonated));
            word(u32::from(f.no_collisions));
            for v in f.start.iter().chain(&f.end) {
                word(v.to_bits());
            }
            word(f.path.len() as u32);
        }
        if !self.missiles.is_empty() {
            crc.update(b"missile-v1");
            for (&id, m) in &self.missiles {
                m.hash_state(id, crc);
            }
        }
    }
}

/// The firing data a shell needs from its weapon.
pub(super) struct Shell {
    pub weapon: crate::projectile::Weapon,
    pub damage: f32,
    pub damage_type: crate::damage_types::DamageType,
    pub death_type: String,
    pub bonus_set: Option<crate::veterancy::BonusSet>,
}
impl World {
    /// `Weapon::isWithinTargetPitch` for the weapon `source` would fire at `target`.
    pub(super) fn within_target_pitch(&self, source: &Object, target: &Object) -> bool {
        let Some(system) = &self.projectiles else {
            return true;
        };
        let Some(limits) = source
            .weapons(&self.templates)
            .and_then(|d| d.slot(source.current_slot.get()))
            .and_then(|w| w.projectile.or(w.blast))
            .and_then(|w| w.pitch)
        else {
            return true;
        };
        proj::within_target_pitch(
            source.position,
            &system.bounds[source.template],
            target.position,
            &system.bounds[target.template],
            limits,
        )
    }
    /// Prepare projectile weapons once after movement. `specs` is indexed by template.
    pub fn enable_projectiles(&mut self, specs: Vec<ProjectileSpec>) -> Result<(), String> {
        if self.projectiles.is_some()
            || self.tick != 0
            || !self.movement_enabled
            || !self.physics_enabled
            || specs.len() != self.templates.len()
            || specs
                .iter()
                .any(|s| !s.height.is_finite() || s.height < 0.0)
        {
            return Err("projectiles must be prepared once after movement".into());
        }
        let mut bounds = vec![];
        for (template, spec) in self.templates.iter().zip(&specs) {
            let g = self.retained.geometries[bounds.len()];
            bounds.push(proj::bounds(g.shape, g.major, g.minor, spec.height));
            // Every weapon set's projectile slots.
            let sets = template
                .weapon_sets
                .iter()
                .filter_map(|s| s.definitions.as_ref());
            for (d, slot) in sets.flat_map(|d| (0..3).map(move |slot| (d, slot))) {
                let Some(weapon) = d.slot(slot).and_then(|w| w.projectile) else {
                    continue;
                };
                let shell = self
                    .templates
                    .iter()
                    .position(|t| t.name == weapon.template)
                    .ok_or_else(|| format!("missing projectile template {}", weapon.template))?;
                let modules = &self.templates[shell].modules;
                let dumb = modules
                    .iter()
                    .any(|m| matches!(m.data, ModuleData::Projectile { .. }));
                let missile = modules
                    .iter()
                    .any(|m| matches!(m.data, ModuleData::Missile { .. }));
                // A missile without a THRUST locomotor flies on physics alone.
                if !(dumb || missile) || self.retained.physics_defs[shell].is_none() {
                    return Err(format!("{} is not a flying projectile", weapon.template));
                }
                let launch = if slot == 0 {
                    &spec.launch
                } else {
                    &spec.extra_launch[slot - 1]
                };
                if launch.is_none() {
                    return Err(format!("{} has no projectile launch bone", template.name));
                }
            }
        }
        if let Some(partition) = &mut self.partition {
            let terrain = self.terrain.as_ref().ok_or("projectiles require terrain")?;
            partition.cache_terrain(|x, y| terrain.sample(x, y).map_or(0.0, |s| s.height));
        }
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"projectile-weapons-v1");
        identity.update(&serde_json::to_vec(&specs).map_err(|e| e.to_string())?);
        self.config_crc = identity.value();
        self.retained.missile_locomotors =
            specs.iter().map(|s| s.missile_locomotor.clone()).collect();
        if specs
            .iter()
            .flat_map(|s| &s.missile_locomotor)
            .any(|l| !l.validate() || l.thrust.is_none())
        {
            return Err("invalid missile locomotor".into());
        }
        self.projectiles = Some(System {
            specs,
            bounds,
            flights: BTreeMap::new(),
            missiles: BTreeMap::new(),
            detonations: vec![],
        });
        Ok(())
    }
    pub(super) fn ground_height(&self, x: f32, y: f32) -> f32 {
        self.terrain
            .as_ref()
            .and_then(|t| t.sample(x, y).ok())
            .map_or(0.0, |s| s.height)
    }
    /// Object::getLayer: the bridge layer an AI mover stands on, else the ground.
    pub(super) fn object_layer(o: &Object) -> u8 {
        o.ai.as_ref()
            .and_then(|a| a.motion())
            .map_or(o.plain_layer.max(crate::route::LAYER_GROUND), |m| {
                m.mover.layer
            })
    }
    /// Object::getHeightAboveTerrain: height over getLayerHeight on its layer.
    pub(super) fn height_above_terrain(&self, o: &Object) -> f32 {
        let [x, y, z] = o.position;
        let ground = self.terrain.as_ref().map_or(0.0, |t| {
            t.sample(x, y)
                .map_or(0.0, |_| t.layer_height(x, y, Self::object_layer(o)))
        });
        z - ground
    }
    /// The victim's `getCenterPosition`.
    pub(super) fn center_position(&self, o: &Object) -> [f32; 3] {
        let delta = self
            .projectiles
            .as_ref()
            .map_or(0.0, |p| p.bounds[o.template].center);
        [o.position[0], o.position[1], o.position[2] + delta]
    }
    /// `estimateTerrainExtremesAlongLine`'s highest ground height.
    fn highest_terrain(&self, a: [f32; 3], b: [f32; 3]) -> Option<f32> {
        self.partition
            .as_ref()?
            .terrain_extremes_along_line([a[0], a[1]], [b[0], b[1]])
            .map(|e| e[1])
    }
    /// `WeaponTemplate::fireWeaponTemplate`, projectile branch: pick the scatter
    /// point, create the shell, position it at the launch bone and start its flight.
    /// `aim`: the sneaky targeting position that replaces the victim.
    pub(super) fn launch_projectile(
        &mut self,
        index: usize,
        target: u32,
        slot: usize,
        aim: Option<[f32; 3]>,
    ) {
        if self.projectiles.is_none() {
            let id = self.objects[index].as_ref().unwrap().actor.id;
            self.boundary(id, "projectile: weapons are not enabled on this world");
            return;
        }
        let w = self.objects[index]
            .as_ref()
            .unwrap()
            .weapons(&self.templates)
            .and_then(|d| d.slot(slot))
            .expect("firing weapon slot");
        let shell = Shell {
            weapon: w.projectile.clone().expect("projectile weapon"),
            damage: w.damage,
            damage_type: w.damage_type,
            death_type: w.death_type,
            bonus_set: w.bonus,
        };
        self.launch_shell(index, target, slot, aim, shell);
    }
    /// The rest of `fireWeaponTemplate`'s projectile branch, for a slot weapon or a
    /// temp weapon (`createAndFireTempWeapon` fires as the PRIMARY slot).
    pub(super) fn launch_shell(
        &mut self,
        index: usize,
        target: u32,
        slot: usize,
        aim: Option<[f32; 3]>,
        shell: Shell,
    ) {
        if self.projectiles.is_none() {
            let id = self.objects[index].as_ref().unwrap().actor.id;
            self.boundary(id, "projectile: weapons are not enabled on this world");
            return;
        }
        let now = self.tick;
        let launcher = self.objects[index].as_ref().unwrap();
        let (id, player, template, position) = (
            launcher.actor.id,
            launcher.actor.player,
            launcher.template,
            launcher.position,
        );
        let Shell {
            weapon,
            damage,
            damage_type,
            death_type,
            bonus_set,
        } = shell;
        let bonus_flags = self.weapon_bonus_flags(index);
        let victim = self.object(target);
        let infantry = aim.is_none()
            && victim.is_some_and(|v| self.templates[v.template].is_kind_of("INFANTRY"));
        let structure = aim.is_none()
            && victim.is_some_and(|v| self.templates[v.template].is_kind_of("STRUCTURE"));
        // fireWeaponTemplate: a bridge victim is shot at its nearer attack point.
        let mut destination = aim
            .or_else(|| {
                victim.map(|v| {
                    self.nearer_bridge_point(position, target, false)
                        .unwrap_or(v.position)
                })
            })
            .expect("shot has an object or position");
        let victim_center = aim
            .or_else(|| victim.map(|v| self.center_position(v)))
            .unwrap();
        let victim_layer = victim.map_or(crate::route::LAYER_GROUND, Self::object_layer);
        let mut scatter_radius = 0.0;
        if weapon.scatter > 0.0 || (weapon.scatter_infantry > 0.0 && infantry) {
            // This weapon scatters: the victim object is no longer shot directly.
            scatter_radius = weapon.scatter;
            if structure {
                destination = victim_center;
            }
            if weapon.scatter_infantry > 0.0 && infantry {
                scatter_radius += weapon.scatter_infantry;
            }
            scatter_radius = self.random.logic.real(0.0, scatter_radius);
            let angle = self.random.logic.real(0.0, 2.0 * PI);
            destination[0] += scatter_radius * rgenerals_compat::numeric::cos(angle);
            destination[1] += scatter_radius * rgenerals_compat::numeric::sin(angle);
            // Fire at the layer the victim is on, in case it is on a bridge.
            destination[2] = self.terrain.as_ref().map_or(0.0, |t| {
                t.layer_height(destination[0], destination[1], victim_layer)
            });
        }
        let shell = self
            .templates
            .iter()
            .position(|t| t.name == weapon.template)
            .expect("validated projectile template");
        let setup = Setup {
            id: None,
            player,
            unit: self.templates[shell].name.clone(),
            position: [0.0; 3],
            angle: 0.0,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        };
        let pid = self.new_object(&setup).expect("validated projectile");
        self.register_spawned(pid)
            .expect("validated projectile registration");
        if let Some(stream) = &weapon.stream {
            let victim = aim
                .is_none()
                .then_some(target)
                .filter(|&t| self.object(t).is_some());
            self.new_projectile_fired(index, slot, stream, pid, victim, aim.unwrap_or(destination));
        }
        // Weapon::positionProjectileForLaunch from the launcher's whole transform
        // (a jet's pitch and bank too). A firing transport passenger is out of the
        // partition: its stored yaw.
        let object = self.object_transform(id).unwrap_or_else(|| {
            Matrix::from_yaw(position, self.objects[index].as_ref().unwrap().angle)
        });
        // calcProjectileLaunchPosition: a rider in an enclosing container launches
        // from its own transform, not its launch bone.
        let enclosed = self.objects[index]
            .as_ref()
            .unwrap()
            .contained_by
            .is_some_and(|c| self.enclosing_container_for(c, id));
        let world = if enclosed {
            object
        } else {
            let launcher_ai = self.objects[index].as_ref().unwrap().ai.as_ref();
            let turret_angle = launcher_ai.and_then(Ai::turret_angle).unwrap_or(0.0);
            let turret_pitch = launcher_ai.and_then(Ai::turret_pitch).unwrap_or(0.0);
            let barrel = self.objects[index].as_ref().unwrap().barrel[slot].0 as usize;
            let held = self.logic_conditions(self.objects[index].as_ref().unwrap(), slot);
            let specs = &self.projectiles.as_ref().unwrap().specs[template];
            // Without a ProjectileLaunchPos the attach transform is the identity.
            match specs.for_state(slot, &held).0.cloned() {
                Some(spec) => {
                    proj::launch_transform(&object, &spec, barrel, turret_angle, turret_pitch)
                }
                None => object,
            }
        };
        let launch = world.translation();
        self.set_position(pid, launch)
            .expect("bounded launch position");
        self.set_orientation(pid, atan2(world.0[1][0], world.0[0][0]))
            .expect("launch yaw");
        let velocity = self.physics.get(&id).map(|(_, p)| p.snapshot().velocity);
        if let (Some(velocity), Some((_, physics))) = (velocity, self.physics.get_mut(&pid)) {
            physics.add_velocity(velocity);
        }
        if self.missile_data(self.index(pid).unwrap()).is_some() {
            // MissileAIUpdate::projectileLaunchAtObjectOrPosition: the victim's
            // position (or the scatter point), with the launch transform's heading.
            let heading = [world.0[0][0], world.0[1][0], world.0[2][0]];
            let blast = Blast {
                source: pid,
                launcher: id,
                player,
                weapon,
                damage,
                damage_type,
                death_type,
                bonus_flags,
                bonus_set,
                primary: None,
                orphan: false,
            };
            let aim_victim = (scatter_radius <= 0.0 && aim.is_none()).then_some(target);
            self.missile_fire(pid, id, aim_victim, destination, heading, blast);
            if aim.is_some() {
                return;
            }
            if let Some(frames) = self.report_missile(pid, target) {
                self.missile_mut(pid).decoy_frame = now + frames;
            }
            return;
        }
        // DumbProjectileBehavior::projectileFireAtObjectOrPosition.
        let (aim_victim, end) = if scatter_radius > 0.0 || aim.is_some() {
            (None, destination)
        } else {
            (Some(target), victim_center)
        };
        let data = self.objects[self.index(pid).unwrap()]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::Projectile { data, .. } => Some(data.clone()),
                _ => None,
            })
            .expect("projectile module");
        // TumbleRandomly: pitch, yaw and roll rates of up to 1/PI a frame.
        if data.tumble_randomly && self.physics.contains_key(&pid) {
            let limit = 1.0 / std::f32::consts::PI;
            let pitch = self.random.logic.real(-limit, limit);
            let yaw = self.random.logic.real(-limit, limit);
            let roll = self.random.logic.real(-limit, limit);
            self.physics
                .get_mut(&pid)
                .unwrap()
                .1
                .set_rates(yaw, roll, pitch);
        }
        let flight = Flight::launch(
            &data,
            &weapon,
            id,
            aim_victim,
            now + data.max_lifespan,
            launch,
            end,
            |a, b| self.highest_terrain(a, b),
        );
        match flight {
            Some(mut flight) => {
                flight.damage = damage;
                flight.damage_type = damage_type;
                flight.death_type = death_type;
                flight.launcher_player = player;
                flight.bonus_flags = bonus_flags;
                flight.bonus_set = bonus_set;
                self.projectiles
                    .as_mut()
                    .unwrap()
                    .flights
                    .insert(pid, flight);
            }
            None => self.queue_destroy(pid),
        }
        // A dumb projectile ignores the diversion it is given.
        if aim.is_none() {
            self.report_missile(pid, target);
        }
    }
    /// `DumbProjectileBehavior::update` for the shell at `index`.
    pub(super) fn update_projectile(&mut self, index: usize, emit: &mut impl FnMut(Event)) -> u32 {
        let object = self.objects[index].as_ref().unwrap();
        let id = object.actor.id;
        let data = object
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::Projectile { data, .. } => Some(data.clone()),
                _ => None,
            })
            .expect("projectile module");
        let Some(mut flight) = self
            .projectiles
            .as_mut()
            .and_then(|p| p.flights.remove(&id))
        else {
            // No flight path (never launched, or the launch failed): the step index
            // is past the empty path, so detonate() kills the shell without a weapon.
            self.detonate_without_weapon(index);
            return SLEEP_NONE;
        };
        let victim = flight.victim.and_then(|v| self.object(v));
        let victim_center = victim.map(|v| self.center_position(v));
        let update = flight.update(self.tick, &data, victim_center, |a, b| {
            self.highest_terrain(a, b)
        });
        self.projectiles
            .as_mut()
            .unwrap()
            .flights
            .insert(id, flight);
        match update {
            proj::Update::Detonate => self.detonate_projectile(id, emit),
            proj::Update::Move { position, angle } => {
                self.set_position(id, position)
                    .expect("bounded flight position");
                if let Some(angle) = angle {
                    self.set_orientation(id, angle).expect("flight yaw");
                }
                self.projectile_bridge_layer(id, position, emit);
            }
        }
        SLEEP_NONE
    }
    /// The end of `DumbProjectileBehavior::update`: the shell takes the highest
    /// layer at or below it; dropping from a bridge layer to the ground while still
    /// over that bridge, it moves 2 above the deck and detonates there.
    fn projectile_bridge_layer(
        &mut self,
        id: u32,
        position: [f32; 3],
        emit: &mut impl FnMut(Event),
    ) {
        let Some(terrain) = self.terrain.as_ref() else {
            return;
        };
        let new = terrain.highest_layer_for_destination(position);
        let test = terrain.highest_layer_for_destination([position[0], position[1], 9999.0]);
        let deck = terrain.layer_height(position[0], position[1], test);
        let Some(flight) = self
            .projectiles
            .as_mut()
            .and_then(|p| p.flights.get_mut(&id))
        else {
            return;
        };
        let old = flight.layer;
        flight.layer = new;
        let ground = crate::route::LAYER_GROUND;
        if old != ground && new == ground && test == old {
            const FUDGE: f32 = 2.0;
            let _ = self.set_position(id, [position[0], position[1], deck + FUDGE]);
            self.detonate_projectile(id, emit);
        }
    }
    /// `detonate()` with no detonation weapon: UNRESISTABLE damage of the maximum
    /// health with DEATH_DETONATED (the shell's DestroyDie then destroys it).
    pub(super) fn detonate_without_weapon(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        if o.actor.health <= 0.0 {
            return;
        }
        let maximum = o
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::ActiveBody { max_health, .. } => Some(*max_health),
                _ => None,
            })
            .unwrap_or(0.0);
        if let Some(hit) = self.hit(
            index,
            maximum,
            crate::damage_types::DamageType::Unresistable,
        ) && hit.died
        {
            self.on_die(
                index,
                None,
                "DETONATED",
                hit.damage,
                hit.before - hit.health,
                hit.maximum,
            );
        }
    }
    /// `DumbProjectileBehavior::detonate` (a no-op after the first call).
    pub(super) fn detonate_projectile(&mut self, id: u32, emit: &mut impl FnMut(Event)) {
        let Some(flight) = self.projectiles.as_ref().unwrap().flights.get(&id) else {
            return;
        };
        if flight.detonated {
            return;
        }
        let flight = flight.clone();
        let position = self.object(id).expect("detonating shell").position;
        self.blast_damage(&Blast::of_flight(id, &flight), position, emit);
        let system = self.projectiles.as_mut().unwrap();
        system.detonations.push((id, position));
        let calls_kill = self.object(id).is_some_and(|o| {
            o.modules.iter().any(
                |m| matches!(m, ModuleData::Projectile { data, .. } if data.detonate_calls_kill),
            )
        });
        if calls_kill {
            // DetonateCallsKill: the shell dies (DETONATED) instead of being destroyed.
            let index = self.index(id).expect("detonating shell");
            self.detonate_without_weapon(index);
        } else {
            self.queue_destroy(id);
        }
        self.projectiles
            .as_mut()
            .unwrap()
            .flights
            .get_mut(&id)
            .unwrap()
            .detonated = true;
    }
    /// `dealDamageInternal`'s historic bonus. When this detonation makes HistoricBonusCount
    /// within HistoricBonusRadius (2D) and HistoricBonusTime, the bonus weapon fires
    /// from the source at the position and the template's history clears; otherwise the
    /// detonation joins the history. The history expires after HistoricBonusTime rather
    /// than GameData's HistoricDamageLimit; with the stock limit the longer, the same
    /// entries count.
    fn historic_damage(&mut self, h: &proj::Historic, source: u32, position: [f32; 3]) {
        if h.weapon == h.name {
            return;
        }
        let now = self.tick;
        let oldest = now.saturating_sub(h.time);
        let list = self.historic.entry(h.name.clone()).or_default();
        list.retain(|&(frame, _)| frame >= oldest);
        let r2 = h.radius * h.radius;
        let count = list
            .iter()
            .filter(|(_, p)| (p[0] - position[0]).powi(2) + (p[1] - position[1]).powi(2) <= r2)
            .count() as i32;
        if count >= h.count - 1 {
            list.clear();
            self.fire_temp_weapon(&h.weapon, source, position);
        } else {
            list.push((now, position));
        }
    }
    /// `WeaponTemplate::dealDamageInternal` for a projectile detonation at
    /// `position` (no primary victim: the detonation is by position).
    pub(super) fn blast_damage(
        &mut self,
        blast: &Blast,
        position: [f32; 3],
        emit: &mut impl FnMut(Event),
    ) {
        let weapon = &blast.weapon;
        if let Some(ocl) = &weapon.detonation_ocl {
            self.create_ocl_at(ocl, blast.launcher, position, position, 0.0);
        }
        if let Some(h) = &weapon.historic {
            self.historic_damage(h, blast.source, position);
        }
        // WeaponStore::handleProjectileDetonation -> computeBonus(shell, extraBonusFlags):
        // the shell's own conditions (a projectile's WeaponBonusUpgrade, AP Rockets)
        // join the launcher's flags captured at launch.
        let own = self
            .index(blast.source)
            .map_or(0, |index| self.weapon_bonus_flags(index));
        let bonus = match &self.veterancy {
            Some(rules) => rules.compute(blast.bonus_flags | own, blast.bonus_set.as_ref()),
            None => crate::veterancy::Bonus::default(),
        };
        let radius_bonus = bonus.field(crate::veterancy::RADIUS);
        let primary_radius = weapon.primary_radius * radius_bonus;
        let secondary_radius = weapon.secondary_radius * radius_bonus;
        let primary_damage = blast.damage * bonus.field(crate::veterancy::DAMAGE);
        let secondary_damage = weapon.secondary_damage * bonus.field(crate::veterancy::DAMAGE);
        let radius = primary_radius.max(secondary_radius);
        let primary_squared = primary_radius * primary_radius;
        let Some(system) = self.projectiles.as_ref() else {
            return;
        };
        let bounds = system.bounds.clone();
        // FROM_BOUNDINGSPHERE_3D from a point (no geometry on the origin side).
        let distance = |id: u32| {
            let o = self.object(id)?;
            Some(proj::point_distance_squared(
                position,
                o.position,
                &bounds[o.template],
            ))
        };
        let mut victims = if radius > 0.0 {
            self.partition
                .as_ref()
                .unwrap()
                .in_range(position, radius, distance)
        } else {
            vec![]
        };
        // SimpleObjectIterator::insert prepends: the last encountered comes first.
        victims.reverse();
        // Without a radius, the primary victim alone (dealDamageInternal).
        if radius <= 0.0
            && let Some(primary) = blast.primary
        {
            victims.push((primary, 0.0));
        }
        let source_template = self.object(blast.source).map(|o| o.template);
        let source_position = self.object(blast.source).map(|o| o.position);
        // Object::attemptDamage pushes the victim with the weapon's shockwave after the
        // body takes the damage.
        let shock = |w: &mut Self, id: u32| {
            if let Some(shock) = weapon.shock {
                w.apply_shockwave(id, source_position, shock);
            }
        };
        for (id, distance_squared) in victims {
            let filtered = !blast.orphan && Some(id) != blast.primary;
            let kill_self =
                filtered && weapon.affects & proj::AFFECTS_KILLS_SELF != 0 && id == blast.source;
            if filtered
                && !kill_self
                && weapon.affects & proj::AFFECTS_SELF == 0
                && (id == blast.source || id == blast.launcher)
            {
                continue;
            }
            let Some(j) = self.index(id) else { continue };
            let victim = self.objects[j].as_ref().unwrap();
            if kill_self {
                if let Some(hit) = self.hit(j, HUGE_DAMAGE, blast.damage_type) {
                    self.finish_hit(blast.launcher, j, hit, &blast.death_type, emit);
                }
                shock(self, id);
                continue;
            }
            if !filtered {
                let amount = if distance_squared <= primary_squared {
                    primary_damage
                } else {
                    secondary_damage
                };
                if victim.has_body
                    && !Self::effectively_dead(victim)
                    && let Some((j, hit)) =
                        self.hit_from(blast.launcher, j, amount, blast.damage_type)
                {
                    self.finish_hit(blast.launcher, j, hit, &blast.death_type, emit);
                }
                shock(self, id);
                continue;
            }
            if weapon.affects & proj::AFFECTS_NOT_AIRBORNE != 0
                && self.significantly_above_terrain(victim)
            {
                continue;
            }
            // Object::getRelationship with the source (both ways), else the firing
            // player's.
            use crate::players::Relationship;
            let (source_to_victim, victim_to_source) = match self.object(blast.source) {
                Some(s) => (
                    self.object_relationship(s, victim),
                    self.object_relationship(victim, s),
                ),
                None => {
                    let r = self.player_relationship(victim.actor.player, blast.player);
                    (r, r)
                }
            };
            // isEquivalentTo and an ALLIES relationship.
            if weapon.affects & proj::AFFECTS_NOT_SIMILAR != 0
                && source_template.is_some_and(|t| {
                    self.templates[t].is_equivalent_to(&self.templates[victim.template])
                })
                && source_to_victim == Relationship::Allies
            {
                continue;
            }
            let required = match victim_to_source {
                Relationship::Allies => proj::AFFECTS_ALLIES,
                Relationship::Enemies => proj::AFFECTS_ENEMIES,
                Relationship::Neutral => proj::AFFECTS_NEUTRALS,
            };
            if weapon.affects & required == 0 {
                continue;
            }
            let amount = if distance_squared <= primary_squared {
                primary_damage
            } else {
                secondary_damage
            };
            // ActiveBody::attemptDamage ignores objects without a body and dead ones.
            if victim.has_body
                && !Self::effectively_dead(victim)
                && let Some((j, hit)) = self.hit_from(blast.launcher, j, amount, blast.damage_type)
            {
                self.finish_hit(blast.launcher, j, hit, &blast.death_type, emit);
            }
            shock(self, id);
        }
    }
    /// `Object::attemptDamage`'s shockwave: an object with physics that is neither an
    /// airborne target nor a projectile is pushed away from the damage source, tapered
    /// by its distance, lifted as hard as it is pushed, spun and stunned.
    fn apply_shockwave(&mut self, id: u32, source: Option<[f32; 3]>, shock: [f32; 3]) {
        let [amount, radius, taper] = shock;
        if radius <= 0.0 || !self.physics.contains_key(&id) {
            return;
        }
        let Some(o) = self.object(id) else { return };
        if o.airborne_target || self.templates[o.template].is_kind_of("PROJECTILE") {
            return;
        }
        // The vector from the source to the victim, straight up when they coincide
        // (or the source is gone).
        let mut vector = source.map_or([0.0; 3], |s| {
            [
                o.position[0] - s[0],
                o.position[1] - s[1],
                o.position[2] - s[2],
            ]
        });
        if vector.iter().all(|v| v.abs() < 1.0e-6) {
            vector[2] = 1.0;
        }
        let length = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let scalar = length(vector);
        let from_center = (scalar / radius).min(1.0);
        let multiplier = 1.0 - from_center * (1.0 - taper);
        let mut force = vector.map(|v| v / scalar * amount * multiplier);
        force[2] = length(force);
        // applyShock: less the ShockResistance.
        let physics = &self.physics[&id].1;
        let resisted = 1.0 - physics.definition().shock[0].clamp(0.0, 1.0);
        self.physics_force(id, force.map(|f| f * resisted));
        // applyRandomRotation: nothing for a stick-to-ground object, else three integer
        // draws of -1, 0 or 1 (GameLogicRandomValue).
        let stick = self
            .locomotors
            .get(&id)
            .is_some_and(|l| l.definition().stick_to_ground);
        let physics = &mut self.physics.get_mut(&id).unwrap().1;
        if !stick {
            let r = [(); 3].map(|_| self.random.logic.int(-1, 1) as f32);
            physics.apply_random_rotation(r);
        }
        physics.set_stunned(true);
        let index = self.index(id).unwrap();
        self.objects[index]
            .as_mut()
            .unwrap()
            .conditions
            .stunned_flailing = true;
    }
}

/// The detonation weapon of a projectile (`dealDamageInternal`'s inputs).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Blast {
    /// The projectile object (the damage source).
    pub source: u32,
    /// Its producer and experience sink.
    pub launcher: u32,
    pub player: u32,
    pub weapon: proj::Weapon,
    pub damage: f32,
    pub damage_type: crate::damage_types::DamageType,
    pub death_type: String,
    pub bonus_flags: u32,
    pub bonus_set: Option<crate::veterancy::BonusSet>,
    /// The victim named by the shot, always hit if in range.
    pub primary: Option<u32>,
    /// A delayed shot whose source is gone (`dealDamageInternal` without a source):
    /// no victim is filtered.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub orphan: bool,
}
/// `WeaponDelayedDamageInfo`: a shot's damage due at `frame`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct DelayedDamage {
    pub frame: u32,
    pub source: u32,
    /// The intended victim; while it exists the damage follows it.
    pub victim: Option<u32>,
    pub position: [f32; 3],
    pub hit: DelayedHit,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) enum DelayedHit {
    /// A weapon without a radius: the victim alone.
    Direct {
        damage: f32,
        damage_type: crate::damage_types::DamageType,
        death_type: String,
        status: Option<String>,
    },
    Blast(Box<Blast>),
}
/// HUGE_DAMAGE_AMOUNT.
pub(super) const HUGE_DAMAGE: f32 = 999_999.0;
impl Blast {
    fn of_flight(shell: u32, f: &Flight) -> Self {
        Self {
            source: shell,
            launcher: f.launcher,
            player: f.launcher_player,
            weapon: f.weapon.clone(),
            damage: f.damage,
            damage_type: f.damage_type,
            death_type: f.death_type.clone(),
            bonus_flags: f.bonus_flags,
            bonus_set: f.bonus_set.clone(),
            primary: None,
            orphan: false,
        }
    }
}

impl World {
    /// `Object::isSignificantlyAboveTerrain`.
    pub(super) fn significantly_above_terrain(&self, o: &Object) -> bool {
        self.height_above_terrain(o) > 9.0
    }
    /// `WeaponTemplate::fireWeaponTemplate` -> `dealDamageInternal` with no projectile:
    /// instant radius damage at the victim or (`DamageDealtAtSelfPosition`) the source,
    /// and a suicide weapon's end of its source.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fire_blast(
        &mut self,
        index: usize,
        target: u32,
        at_self: bool,
        weapon: proj::Weapon,
        damage: f32,
        damage_type: crate::damage_types::DamageType,
        death_type: String,
        aim: Option<[f32; 3]>,
        due: Option<u32>,
        emit: &mut impl FnMut(Event),
    ) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, player, own) = (o.actor.id, o.actor.player, o.position);
        let bonus_flags = self.weapon_bonus_flags(index);
        let bonus_set = o
            .weapons(&self.templates)
            .and_then(|d| d.weapon(o.current_slot.get()))
            .and_then(|w| w.bonus.clone());
        let Some(position) = (if at_self {
            Some(own)
        } else {
            aim.or_else(|| self.object(target).map(|o| o.position))
        }) else {
            return;
        };
        let no_radius = weapon.primary_radius <= 0.0 && weapon.secondary_radius <= 0.0;
        let kills_self = weapon.affects & proj::AFFECTS_KILLS_SELF != 0;
        // Without a radius a suicide weapon hurts only its source.
        if no_radius && kills_self {
            if let Some(hit) = self.hit(index, HUGE_DAMAGE, damage_type) {
                self.finish_hit(id, index, hit, &death_type, emit);
            }
            return;
        }
        let blast = Blast {
            source: id,
            launcher: id,
            player,
            weapon,
            damage,
            damage_type,
            death_type,
            bonus_flags,
            bonus_set,
            primary: (!at_self && aim.is_none()).then_some(target),
            orphan: false,
        };
        if let Some(frame) = due {
            self.delayed_damage.push(DelayedDamage {
                frame,
                source: id,
                victim: blast.primary,
                position,
                hit: DelayedHit::Blast(Box::new(blast)),
            });
            return;
        }
        self.blast_damage(&blast, position, emit);
    }
    /// `WeaponStore::update`: each delayed shot due by now deals its damage
    /// (`dealDamageInternal`), at its victim's current position while the victim exists.
    pub(super) fn update_delayed_damage(&mut self, emit: &mut impl FnMut(Event)) {
        if self.delayed_damage.is_empty() {
            return;
        }
        let tick = self.tick;
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.delayed_damage)
            .into_iter()
            .partition(|d| tick >= d.frame);
        self.delayed_damage = later;
        for d in due {
            match d.hit {
                DelayedHit::Direct {
                    damage,
                    damage_type,
                    death_type,
                    status,
                } => {
                    let Some(j) = d.victim.and_then(|v| self.index(v)) else {
                        continue;
                    };
                    let Some(k) = self.hive_redirect(j, d.source, damage_type) else {
                        continue;
                    };
                    let Some(hit) = self.hit(k, damage, damage_type) else {
                        continue;
                    };
                    if let Some(status) = &status
                        && damage_type == crate::damage_types::DamageType::Status
                        && !hit.died
                    {
                        self.do_status_damage(k, status, hit.damage);
                    }
                    self.finish_hit(d.source, k, hit, &death_type, emit);
                }
                DelayedHit::Blast(mut blast) => {
                    blast.orphan = self.object(blast.source).is_none();
                    let position = d
                        .victim
                        .and_then(|v| self.object(v))
                        .map_or(d.position, |v| v.position);
                    self.blast_damage(&blast, position, emit);
                }
            }
        }
    }
    /// `PartitionData::collidesWith` input for one object.
    pub(super) fn collider(&self, id: u32) -> Option<proj::Collider> {
        let o = self.object(id)?;
        let g = self.retained.geometries[o.template];
        Some(proj::Collider {
            position: o.position,
            shape: g.shape,
            major: g.major,
            minor: g.minor,
            bounds: self.projectiles.as_ref()?.bounds[o.template],
            angle: self.partition.as_ref()?.entry(id)?.angle,
        })
    }
    /// `DumbProjectileBehavior::projectileHandleCollision`.
    pub(super) fn projectile_collide(
        &mut self,
        shell: u32,
        other: Option<u32>,
        emit: &mut impl FnMut(Event),
    ) {
        if let Some(other) = other {
            if !self.should_projectile_collide(shell, other) {
                return;
            }
            let launcher = self.projectiles.as_ref().unwrap().flights[&shell].launcher;
            let garrison = self.object(shell).and_then(|o| {
                o.modules.iter().find_map(|m| match m {
                    ModuleData::Projectile { data, .. } => data.garrison_hit_kill.clone(),
                    _ => None,
                })
            });
            // Garrisonable buildings subvert the normal process: no explosion.
            if let Some(spec) = garrison
                && self.garrison_hit_kill(launcher, other, &spec)
            {
                self.queue_destroy(shell);
                let flight = self.projectiles.as_mut().unwrap().flights.get_mut(&shell);
                if let Some(flight) = flight {
                    flight.detonated = true;
                    flight.no_collisions = true;
                }
                return;
            }
        }
        // Collided with something (or the ground): blow up, then mark ourselves
        // as "no collisions".
        self.detonate_projectile(shell, emit);
        if let Some(flight) = self.projectiles.as_mut().unwrap().flights.get_mut(&shell) {
            flight.no_collisions = true;
        }
    }
    /// `WeaponTemplate::shouldProjectileCollideWith` for a shell.
    fn should_projectile_collide(&mut self, shell: u32, other: u32) -> bool {
        let flight = &self.projectiles.as_ref().unwrap().flights[&shell];
        let (victim, launcher, player, mask, damage_type) = (
            flight.victim,
            flight.launcher,
            flight.launcher_player,
            flight.weapon.collide_mask,
            flight.damage_type,
        );
        self.should_collide_with(victim, launcher, player, mask, damage_type, other)
    }
    /// `WeaponTemplate::shouldProjectileCollideWith`.
    pub(super) fn should_collide_with(
        &mut self,
        victim: Option<u32>,
        launcher: u32,
        launcher_player: u32,
        mask: u32,
        damage_type: crate::damage_types::DamageType,
        other: u32,
    ) -> bool {
        use crate::damage_types::DamageType;
        if victim == Some(other) {
            return true;
        }
        // Never the launcher or the container it fires from.
        if launcher == other || self.object(launcher).and_then(|l| l.contained_by) == Some(other) {
            return false;
        }
        let other_id = other;
        let Some(o) = self.object(other) else {
            return false;
        };
        // "never bother burning already-burned things."
        if matches!(damage_type, DamageType::Flame | DamageType::ParticleBeam) && o.flame.burned {
            return false;
        }
        let (player, template) = (o.actor.player, o.template);
        let airfield = self.templates[template].is_kind_of("FS_AIRFIELD");
        let t = &self.templates[template];
        let other = proj::Other {
            ally: self.player_allies(player, launcher_player),
            enemy: self.player_enemies(player, launcher_player),
            structure: t.is_kind_of("STRUCTURE"),
            controlled_by_shell_player: player == launcher_player,
            shrubbery: t.is_kind_of("SHRUBBERY"),
            projectile: t.is_kind_of("PROJECTILE"),
            wall: t.fence_width > 0.0,
            small_missile: t.is_kind_of("SMALL_MISSILE"),
            ballistic_missile: t.is_kind_of("BALLISTIC_MISSILE"),
        };
        // An airfield holding the intended victim's space does not stop shots at it.
        if airfield && victim.is_some_and(|v| self.has_reserved_space(other_id, v)) {
            return false;
        }
        // A jet with a sneaky targeting offset is momentarily immune to being hit.
        if self.sneaky_offset(other_id).is_some() {
            return false;
        }
        proj::should_collide(mask, &other)
    }
}

impl World {
    /// The model conditions the drawable holds when `slot` fires: the weapon set,
    /// damage, ATTACKING and MOVING ones plus `setFiringConditionForCurrentWeapon`'s
    /// USING_WEAPON and FIRING flags, set before `fireCurrentWeapon`.
    pub(super) fn logic_conditions(&self, o: &Object, slot: usize) -> Vec<&'static str> {
        let mut held = self.held_conditions(o);
        held.push(["USING_WEAPON_A", "USING_WEAPON_B", "USING_WEAPON_C"][slot]);
        held.push(["FIRING_A", "FIRING_B", "FIRING_C"][slot]);
        held
    }
    /// The logic-side model conditions a drawable holds: the weapon set, salvaged
    /// armor crate (SalvageCrateCollide), a missile launcher's door
    /// (MissileLauncherBuildingUpdate), damage, SECOND_LIFE, ATTACKING and MOVING
    /// ones.
    pub(super) fn held_conditions(&self, o: &Object) -> Vec<&'static str> {
        let mut held: Vec<&str> = crate::weapon_set::model_conditions(o.weapon_set_flags).collect();
        held.extend(Self::salvage_armor_flags(o));
        held.extend(
            self.launcher_door(o.actor.id)
                .and_then(launcher::Door::flag),
        );
        if o.conditions.second_life {
            held.push("SECOND_LIFE");
        }
        if o.conditions.attacking {
            held.push("ATTACKING");
        }
        if o.ai()
            .and_then(|ai| ai.motion())
            .is_some_and(|m| m.snapshot().model_moving)
        {
            held.push("MOVING");
        }
        held.extend(match self.damage_state(o) {
            body::BodyDamage::Pristine => None,
            body::BodyDamage::Damaged => Some("DAMAGED"),
            body::BodyDamage::ReallyDamaged => Some("REALLYDAMAGED"),
            body::BodyDamage::Rubble => Some("RUBBLE"),
        });
        held
    }
    /// SalvageCrateCollide's MODELCONDITION_ARMORSET_CRATEUPGRADE_ONE/TWO, set with
    /// ARMORSET_CRATE_UPGRADE_ONE/TWO.
    pub(super) fn salvage_armor_flags(o: &Object) -> impl Iterator<Item = &'static str> + use<> {
        let flags = o.armor_set_flags;
        [
            (6, "ARMORSET_CRATEUPGRADE_ONE"),
            (7, "ARMORSET_CRATEUPGRADE_TWO"),
        ]
        .into_iter()
        .filter(move |(bit, _)| flags & (1 << bit) != 0)
        .map(|(_, flag)| flag)
    }
}
