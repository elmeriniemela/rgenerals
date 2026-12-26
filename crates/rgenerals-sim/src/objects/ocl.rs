//! `ObjectCreationList::create` for the generic `CreateObject`/`CreateDebris` nuggets
//! (`GenericObjectCreationNugget::reallyCreate` / `doStuffToObj`), with the original
//! logic random draw order. See docs/OBJECTS.md.
use super::*;
use crate::matrix::{IDENTITY, Matrix};
use crate::ocl::{self as data, Generic, Nugget};
use rgenerals_compat::numeric::atan2;
use std::f32::consts::PI;

impl World {
    /// Host-prepared lists by name (the last stock definition of each).
    pub fn enable_effects(&mut self, lists: BTreeMap<String, data::Ocl>) -> Result<(), String> {
        if self.tick != 0 || !self.retained.ocls.is_empty() {
            return Err("effects must be prepared once before simulation".into());
        }
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"object-creation-lists-v1");
        identity.update(&serde_json::to_vec(&lists).map_err(|e| e.to_string())?);
        self.config_crc = identity.value();
        self.retained.ocls = Arc::new(lists);
        Ok(())
    }
    /// Debris model names the prepared lists create (what a client must be able to draw).
    pub fn debris_models(&self) -> std::collections::BTreeSet<String> {
        self.retained
            .ocls
            .values()
            .flat_map(|list| &list.nuggets)
            .filter_map(|n| match n {
                Nugget::Generic(g) if !g.names_are_objects => Some(g.names.clone()),
                _ => None,
            })
            .flatten()
            .collect()
    }
    /// Each debris model's AnimationSets across the prepared lists, in list order.
    pub fn debris_anim_sets(&self) -> std::collections::BTreeMap<String, Vec<[String; 3]>> {
        let mut sets = std::collections::BTreeMap::<String, Vec<[String; 3]>>::new();
        for n in self.retained.ocls.values().flat_map(|list| &list.nuggets) {
            let Nugget::Generic(g) = n else { continue };
            if g.names_are_objects {
                continue;
            }
            for name in &g.names {
                let list = sets.entry(name.clone()).or_default();
                for set in &g.anim_sets {
                    if !list.contains(set) {
                        list.push(set.clone());
                    }
                }
            }
        }
        sets.retain(|_, s| !s.is_empty());
        sets
    }
    /// The object's `Thing::m_transform`: its tumbling rotation or plain yaw.
    fn transform_of(&self, id: u32) -> Option<(Matrix, f32)> {
        let o = self.object(id)?;
        let angle = self.partition.as_ref()?.entry(id)?.angle;
        // ToppleUpdate sets the whole transform while the object falls.
        let mut m = match (
            o.topple.as_ref(),
            self.physics.get(&id).and_then(|(_, p)| p.rotation()),
        ) {
            (Some(t), _) => t.transform(),
            (None, Some(m)) => *m,
            (None, None) => Matrix::from_yaw(o.position, angle),
        };
        m.0[0][3] = o.position[0];
        m.0[1][3] = o.position[1];
        m.0[2][3] = o.position[2];
        Some((m, angle))
    }
    /// Read-only drawable transform, including THRUST's `buildTransformMatrix`
    /// heading, PhysicsBehavior's pitch/roll and a parachute's sway. No client state enters World.
    pub fn object_transform(&self, id: u32) -> Option<Matrix> {
        let (mut transform, _) = self.transform_of(id)?;
        // A dumb projectile oriented along its flight path, else a THRUST missile.
        let shell = (self.projectiles.as_ref())
            .and_then(|p| p.flights.get(&id))
            .and_then(|f| f.heading);
        if let Some(heading) =
            shell.or_else(|| self.locomotors.get(&id).and_then(|l| l.thrust_heading()))
        {
            // Matrix3D::buildTransformMatrix: Rotate_Z(siny, cosy), then
            // Rotate_Y(-sinp, cosp). The heading is already unitized.
            let xy = (heading[0] * heading[0] + heading[1] * heading[1]).sqrt();
            let (siny, cosy) = if xy != 0.0 {
                (heading[1] / xy, heading[0] / xy)
            } else {
                (0.0, 1.0)
            };
            let sinp = heading[2];
            transform.0[0][..3].copy_from_slice(&[xy * cosy, -siny, -sinp * cosy]);
            transform.0[1][..3].copy_from_slice(&[xy * siny, cosy, -sinp * siny]);
            transform.0[2][..3].copy_from_slice(&[sinp, 0.0, xy]);
        }
        if let Some(sway) = self.sway_matrix(id) {
            transform = Matrix::mul(&transform, &sway);
        }
        Some(transform)
    }
    /// `ObjectCreationList::create(ocl, source, NULL)`.
    /// Returns the first object a nugget created (`theFirstObject`).
    pub(super) fn create_ocl(&mut self, name: &str, source: u32) -> Option<u32> {
        self.create_nuggets(name, source, None, 0)
    }
    /// `ObjectCreationList::create(ocl, source, source, lifetimeFrames)`: a nonzero
    /// lifetime overrides the created objects' LifetimeUpdate range.
    pub(super) fn create_ocl_lifetime(&mut self, name: &str, source: u32, lifetime: u32) {
        self.create_nuggets(name, source, None, lifetime);
    }
    /// `ObjectCreationList::create(ocl, source, primary, secondary, angle)`: created at
    /// `primary` aiming at `secondary`.
    pub(super) fn create_ocl_at(
        &mut self,
        name: &str,
        source: u32,
        primary: [f32; 3],
        secondary: [f32; 3],
        angle: f32,
    ) {
        self.create_nuggets(name, source, Some((primary, secondary, angle)), 0);
    }
    fn create_nuggets(
        &mut self,
        name: &str,
        source: u32,
        at: Option<([f32; 3], [f32; 3], f32)>,
        lifetime: u32,
    ) -> Option<u32> {
        let Some(list) = self.retained.ocls.get(name).cloned() else {
            self.boundary(source, "ocl: list not prepared by the host");
            return None;
        };
        let mut first = None;
        for nugget in &list.nuggets {
            match nugget {
                Nugget::Generic(g) => {
                    let created = self.create_generic(g, source, at.map(|a| a.0), lifetime);
                    first = first.or(created);
                }
                Nugget::DeliverPayload(d) => {
                    let origin = self.object(source).map_or([0.0; 3], |o| o.position);
                    let (primary, secondary) = at.map_or((origin, origin), |a| (a.0, a.1));
                    self.create_delivery(d, source, primary, secondary);
                }
                Nugget::FireWeapon { weapon } => {
                    let origin = self.object(source).map_or([0.0; 3], |o| o.position);
                    self.fire_temp_weapon(weapon, source, at.map_or(origin, |a| a.1));
                }
                Nugget::ApplyRandomForce {
                    spin_rate,
                    min_magnitude,
                    max_magnitude,
                    min_pitch,
                    max_pitch,
                } => {
                    // The location overload and a primary without PhysicsBehavior
                    // only DEBUG_CRASH in the source; neither applies a force.
                    if at.is_some() || !self.physics.contains_key(&source) {
                        continue;
                    }
                    let force =
                        self.random_force(*min_magnitude, *max_magnitude, *min_pitch, *max_pitch);
                    self.physics_force(source, force);
                    let yaw = self.random.logic.real(-spin_rate, *spin_rate);
                    let roll = self.random.logic.real(-spin_rate, *spin_rate);
                    let pitch = self.random.logic.real(-spin_rate, *spin_rate);
                    self.physics
                        .get_mut(&source)
                        .unwrap()
                        .1
                        .set_rates(yaw, roll, pitch);
                }
                Nugget::Attack { slot, shots } => {
                    // Without a secondary position the source only DEBUG_CRASHes.
                    if let Some((_, secondary, _)) = at {
                        self.ocl_attack(source, *slot, *shots, secondary);
                    }
                }
                Nugget::Unsupported { .. } => {
                    self.boundary(source, "ocl: nugget kind not ported");
                }
            }
        }
        first
    }
    /// `AttackNugget::create`: an AI source locks the slot temporarily and attacks the
    /// position with at most `shots` shots.
    fn ocl_attack(&mut self, source: u32, slot: usize, shots: i32, position: [f32; 3]) {
        let Some(index) = self.index(source) else {
            return;
        };
        if self.objects[index].as_ref().unwrap().ai.is_none() {
            return;
        }
        self.set_weapon_lock(index, slot, false);
        self.attack_position_order(source, position, CommandSource::Ai, shots);
    }
    fn create_generic(
        &mut self,
        g: &Generic,
        source: u32,
        at: Option<[f32; 3]>,
        lifetime: u32,
    ) -> Option<u32> {
        let (mut mtx, orientation) = self.transform_of(source)?;
        let o = self.object(source).unwrap();
        let (player, mut position, template) = (o.actor.player, o.position, o.template);
        if let Some(at) = at {
            position = at;
            mtx.0[0][3] = at[0];
            mtx.0[1][3] = at[1];
            mtx.0[2][3] = at[2];
        }
        if g.skip_if_airborne {
            let gravity = self.retained.physics_defs[template]
                .as_ref()
                .map_or(-1.0, |d| d.gravity);
            if position[2] - self.ground_height(position[0], position[1]) > -9.0 * gravity {
                return None;
            }
        }
        if g.names.is_empty() {
            return None;
        }
        if g.requires_live_player && self.dead_players.contains(&player) {
            return None; // no useful objects for dead players
        }
        // The container exists before its contents; only a ParachuteContain is ported.
        let container = g.put_in_container.as_ref().and_then(|name| {
            let id = self.new_payload_object(name, player, position, 0.0)?;
            if !self.is_parachute(id) {
                self.boundary(
                    source,
                    "ocl: PutInContainer other than a parachute not ported",
                );
                self.destroy(id).ok();
                return None;
            }
            let index = self.index(id).unwrap();
            self.objects[index].as_mut().unwrap().producer = source;
            Some(id)
        });
        let mut first = container;
        for _ in 0..g.count {
            let pick = self.random.logic.int(0, g.names.len() as i32 - 1) as usize;
            let unit = if g.names_are_objects {
                g.names[pick].clone()
            } else {
                "GenericDebris".to_owned()
            };
            let setup = Setup {
                id: None,
                player,
                unit,
                position,
                angle: 0.0,
                aim_inputs: AimInputs {
                    relative_angle: 0.0,
                    aim_delta: 0.0,
                    preventing_aim: false,
                },
                module_tags: None,
                team: None,
            };
            let Ok(id) = self.new_object(&setup) else {
                self.boundary(source, "ocl: created template is not available");
                continue;
            };
            first = first.or(Some(id));
            self.register_spawned(id)
                .expect("registration of an OCL object");
            // `ObjectCreationList`: a created slave serves its source.
            let index = self.index(id).unwrap();
            // PreserveLayer: an uncontained creation takes its source's non-ground layer.
            if g.preserve_layer
                && container.is_none()
                && let Some(layer) = self
                    .object(source)
                    .map(Self::object_layer)
                    .filter(|&l| l != crate::route::LAYER_GROUND)
            {
                self.set_object_layer(index, layer);
            }
            let slave = self.objects[index]
                .as_ref()
                .unwrap()
                .modules
                .iter()
                .any(|m| matches!(m, ModuleData::Slaved { .. }));
            if slave {
                self.enslave(id, source);
            }
            // ParachuteContain::isValidContainerFor: one rider.
            if let Some(chute) = container
                && !self.parachutes.contains_key(&chute)
            {
                self.add_to_contain(chute, id);
                let rates = self.object(chute).unwrap().para_rates;
                self.parachutes
                    .insert(chute, payload::Parachute::new(id, rates));
            }
            // SpreadFormation: findPositionAround (FPF_USE_HIGHEST_LAYER) from a random
            // minimum radius; a failed search keeps the creation position here.
            let mut at = position;
            if let Some([min_a, min_b, max]) = g.spread_formation {
                let options = crate::supply::FindOptions {
                    min_radius: self.random.logic.real(min_a, min_b),
                    max_radius: max,
                    ignore: id,
                    source_to_path: 0,
                    max_z_delta: 1e10,
                    ally_units_of: 0,
                    clear_cells_only: false,
                };
                if let Some(finder) = self.pathfinder.as_ref() {
                    let mut rng = self.random.logic.clone();
                    let spot = self.find_position_around(position, &options, &mut rng, finder);
                    self.random.logic = rng;
                    at = spot.unwrap_or(position);
                }
            }
            let model = (!g.names_are_objects).then(|| g.names[pick].clone());
            self.do_stuff_to_object(id, model, g, at, &mtx, orientation, source, lifetime);
            // ContainInsideSourceObject: into the source's contain, or stillborn.
            if g.contain_inside {
                if self.valid_container_for(source, id, true) {
                    self.add_to_contain(source, id);
                } else {
                    let _ = self.destroy(id);
                }
            }
            if g.dies_on_bad_land {
                self.kill_on_bad_land(id);
            }
            // FadeIn/FadeOut: each plays FadeSound at the source and fades the
            // drawable (`drawable_opacity`).
            for sound in &g.fade_sounds {
                self.sound(source, SoundSource::Named(sound.clone()), None, None);
            }
            if let (Some((fade_in, frames)), Some(index)) = (g.fade, self.index(id)) {
                let now = self.tick;
                self.objects[index].as_mut().unwrap().drawable_fade = Some((now, frames, fade_in));
            }
        }
        if let Some(chute) = container {
            self.do_stuff_to_object(
                chute,
                None,
                g,
                position,
                &mtx,
                orientation,
                source,
                lifetime,
            );
        }
        first
    }
    pub(super) fn lifetime_handle(&self, id: u32) -> Option<Handle> {
        let o = self.object(id)?;
        o.handles.iter().copied().find(|&h| {
            matches!(
                o.modules[self.module_refs[h].slot],
                ModuleData::Lifetime { .. }
            )
        })
    }
    #[allow(clippy::too_many_arguments)]
    fn do_stuff_to_object(
        &mut self,
        id: u32,
        model: Option<String>,
        g: &Generic,
        pos: [f32; 3],
        mtx: &Matrix,
        mut orientation: f32,
        source: u32,
        lifetime: u32,
    ) {
        let now = self.tick;
        if let Some(index) = self.index(id) {
            self.objects[index].as_mut().unwrap().producer = source;
        }
        // A passed-in lifetime overrides the nugget's MinLifetime/MaxLifetime.
        let (min, max) = if lifetime > 0 {
            (lifetime, lifetime)
        } else {
            (g.min_frames, g.max_frames)
        };
        if max > 0
            && let Some(handle) = self.lifetime_handle(id)
        {
            let delay = (self.random.logic.int(min as i32, max as i32) as u32).max(1);
            self.scheduler.set_wake_delay(handle, now, delay);
        }
        if let Some(model) = model {
            let index = self.index(id).unwrap();
            let anim = (!g.anim_sets.is_empty()).then(|| {
                let which = self.random.logic.int(0, g.anim_sets.len() as i32 - 1) as usize;
                Box::new(crate::ocl::DebrisAnim {
                    clips: g.anim_sets[which].clone(),
                    fx_final: g.fx_final.clone(),
                })
            });
            let o = self.objects[index].as_mut().unwrap();
            o.debris_model = Some(model);
            o.debris_anim = anim;
        }
        let offset = mtx.rotate_vector(g.offset);
        let mut chunk = [pos[0] + offset[0], pos[1] + offset[1], pos[2] + offset[2]];
        // IgnorePrimaryObstacle: its physics ignores collisions with the source
        // (setIgnoreCollisionsWith), as a drone launched from its vehicle.
        if g.ignore_primary
            && self.physics.contains_key(&id)
            && let Some(index) = self.index(id)
        {
            self.objects[index].as_mut().unwrap().ignore_collisions_with = Some(source);
        }
        // setInitialHealth(GameLogicRandomValueReal(minHealth, maxHealth) * 100).
        let percent = self.random.logic.real(g.min_health, g.max_health) * 100.0;
        if let Some(index) = self.index(id) {
            self.apply_initial_health(index, percent as i32);
        }
        if g.inherits_veterancy
            && let (Some(index), Some(level)) =
                (self.index(id), self.object(source).map(|o| o.level))
            && self.templates[self.objects[index].as_ref().unwrap().template]
                .experience
                .is_some_and(|e| e.trainable)
        {
            self.set_veterancy_level(index, level, false);
            self.transfer_object_name(source, id);
        }
        if g.invulnerable_frames > 0
            && let Some(index) = self.index(id)
        {
            self.objects[index].as_mut().unwrap().defector_until = now + g.invulnerable_frames;
        }
        if g.disposition & data::INHERIT_VELOCITY != 0
            && let Some(velocity) = self
                .physics
                .get(&source)
                .map(|(_, p)| p.snapshot().velocity)
            && self.physics.contains_key(&id)
        {
            self.physics_force(id, velocity);
        }
        // A contained creation is out of the world: its container places it.
        if self.object(id).is_some_and(|o| o.contained_by.is_some()) {
            return;
        }
        if g.disposition & data::LIKE_EXISTING != 0 {
            self.set_transform_matrix(id, mtx);
            self.set_position(id, chunk).expect("bounded OCL position");
            // An airborne source's creation falls even if it sticks to the ground.
            if let Some(p) = self.object(source).map(|o| o.position)
                && p[2] - self.ground_height(p[0], p[1]) > 0.0
                && let Some((_, physics)) = self.physics.get_mut(&id)
            {
                physics.set_allow_to_fall(true);
            }
            if self
                .object(id)
                .is_some_and(|o| self.templates[o.template].is_kind_of("STRUCTURE"))
                && let Some(entry) = self.partition.as_ref().and_then(|p| p.entry(id))
            {
                // The Sneak Attack bypasses DozerAI::build: flatten the terrain under it,
                // drop it to the flattened height at `pos`, then add it to the pathfind map.
                let (angle, geometry) = (entry.angle, entry.geometry);
                let at = self.object(id).unwrap().position;
                let terrain = Arc::make_mut(self.terrain.as_mut().unwrap());
                terrain
                    .flatten(at, angle, geometry)
                    .expect("validated terrain flattening");
                if let Some(finder) = self.pathfinder.as_mut() {
                    finder.set_terrain(self.terrain.as_ref().unwrap().clone());
                }
                let z = self.ground_height(pos[0], pos[1]);
                self.set_position(id, [at[0], at[1], z])
                    .expect("bounded OCL position");
                let index = self.index(id).unwrap();
                self.classify_footprint(index, true);
            }
        }
        if g.disposition & data::ON_GROUND_ALIGNED != 0 {
            // The highest layer at the spot: a hulk or crate stays on a bridge deck,
            // slightly above it for sloppy art.
            let layer = self
                .terrain
                .as_ref()
                .map_or(crate::route::LAYER_GROUND, |t| {
                    t.highest_layer_for_destination([chunk[0], chunk[1], 99999.0])
                });
            let angle = self.random.logic.real(0.0, 2.0 * PI);
            self.set_orientation(id, angle).expect("bounded OCL angle");
            chunk[2] = self
                .terrain
                .as_ref()
                .map_or(0.0, |t| t.layer_height(chunk[0], chunk[1], layer));
            if layer != crate::route::LAYER_GROUND {
                chunk[2] += 1.0;
            }
            if let Some(index) = self.index(id) {
                self.set_object_layer(index, layer);
            }
            self.set_position(id, chunk).expect("bounded OCL position");
        }
        if g.disposition & data::SEND_IT_OUT != 0 {
            let angle = self.random.logic.real(0.0, 2.0 * PI);
            self.set_orientation(id, angle).expect("bounded OCL angle");
            chunk[2] = self.ground_height(chunk[0], chunk[1]);
            self.set_position(id, chunk).expect("bounded OCL position");
            if self.physics.contains_key(&id) {
                if !g.names_are_objects {
                    self.physics.get_mut(&id).unwrap().1.set_mass(g.mass);
                }
                self.physics
                    .get_mut(&id)
                    .unwrap()
                    .1
                    .set_extra_friction(g.extra_friction);
                let horizontal = 4.0 * g.intensity;
                let x = self.random.logic.real(-horizontal, horizontal);
                let y = self.random.logic.real(-horizontal, horizontal);
                self.physics_force(id, [x, y, 0.0]);
                if g.orient_in_force_direction {
                    orientation = atan2(y, x);
                }
            }
        }
        let flying = data::SEND_IT_FLYING | data::SEND_IT_UP | data::RANDOM_FORCE;
        if g.disposition & flying != 0 {
            self.set_transform_matrix(id, mtx);
            self.set_position(id, chunk).expect("bounded OCL position");
            if self.physics.contains_key(&id) {
                self.fling(id, g, &mut orientation);
            }
        }
        if g.disposition & data::WHIRLING != 0 && self.physics.contains_key(&id) {
            let yaw = self.random.logic.real(-g.intensity, g.intensity);
            let roll = self.random.logic.real(-g.intensity, g.intensity);
            let pitch = self.random.logic.real(-g.intensity, g.intensity);
            self.physics
                .get_mut(&id)
                .unwrap()
                .1
                .set_rates(yaw, roll, pitch);
        }
        if g.disposition & data::FLOATING != 0 {
            let index = self.index(id).unwrap();
            let o = self.objects[index].as_mut().unwrap();
            if o.modules
                .iter()
                .any(|m| matches!(m, ModuleData::Float { .. }))
            {
                o.float_enabled = Some(true);
            }
        }
    }
    /// FloatUpdate::update: an enabled float moves to the water surface below it.
    pub(super) fn update_float(&mut self, index: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let enabled = o.float_enabled.unwrap_or_else(|| {
            o.modules
                .iter()
                .any(|m| matches!(m, ModuleData::Float { enabled: true, .. }))
        });
        let (id, p) = (o.actor.id, o.position);
        // Off water the original reads an unset water Z; the object stays put.
        let water = self
            .pathfinder
            .as_ref()
            .and_then(|f| f.water_height(p[0], p[1]));
        if let (true, Some(z)) = (enabled, water) {
            self.set_position(id, [p[0], p[1], z])
                .expect("bounded float position");
        }
        SLEEP_NONE
    }
    /// The SEND_IT_FLYING / SEND_IT_UP / RANDOM_FORCE branch for a physics object.
    fn fling(&mut self, id: u32, g: &Generic, orientation: &mut f32) {
        if !g.names_are_objects {
            self.physics.get_mut(&id).unwrap().1.set_mass(g.mass);
        }
        {
            let physics = &mut self.physics.get_mut(&id).unwrap().1;
            physics.set_extra_friction(g.extra_friction);
            physics.set_allow_bounce(true);
        }
        let spin = if g.spin_rate >= 0.0 {
            g.spin_rate
        } else {
            (PI / 32.0) * g.intensity
        };
        let rate = |own: f32| if own >= 0.0 { own } else { spin };
        let (yaw_rate, roll_rate, pitch_rate) =
            (rate(g.yaw_rate), rate(g.roll_rate), rate(g.pitch_rate));
        let yaw = self.random.logic.real(-yaw_rate, yaw_rate);
        let roll = self.random.logic.real(-roll_rate, roll_rate);
        let pitch = self.random.logic.real(-pitch_rate, pitch_rate);
        let force = if g.disposition & data::SEND_IT_FLYING != 0 {
            let horizontal = 4.0 * g.intensity;
            let vertical = 3.0 * g.intensity;
            let x = self.random.logic.real(-horizontal, horizontal);
            let y = self.random.logic.real(-horizontal, horizontal);
            let z = self.random.logic.real(vertical * 0.33, vertical);
            [x, y, z]
        } else if g.disposition & data::SEND_IT_UP != 0 {
            let horizontal = 2.0 * g.intensity;
            let vertical = 4.0 * g.intensity;
            let x = self.random.logic.real(-horizontal, horizontal);
            let y = self.random.logic.real(-horizontal, horizontal);
            let z = self.random.logic.real(vertical * 0.75, vertical);
            [x, y, z]
        } else {
            self.random_force(g.min_magnitude, g.max_magnitude, g.min_pitch, g.max_pitch)
        };
        self.physics_force(id, force);
        if g.orient_in_force_direction {
            *orientation = atan2(force[1], force[0]);
        }
        self.set_angles(id, *orientation, 0.0, 0.0);
        self.physics
            .get_mut(&id)
            .unwrap()
            .1
            .set_rates(yaw, roll, pitch);
    }
    /// `calcRandomForce`.
    pub(super) fn random_force(
        &mut self,
        min_mag: f32,
        max_mag: f32,
        min_pitch: f32,
        max_pitch: f32,
    ) -> [f32; 3] {
        let angle = self.random.logic.real(-PI, PI);
        let pitch = self.random.logic.real(min_pitch, max_pitch);
        let mag = self.random.logic.real(min_mag, max_mag);
        let mut m = IDENTITY;
        for row in &mut m.0 {
            for v in &mut row[..3] {
                *v *= mag;
            }
        }
        m.rotate_z(angle);
        m.rotate_y(-pitch);
        [m.0[0][0], m.0[1][0], m.0[2][0]]
    }
    /// `PhysicsBehavior::applyForce` from outside the physics update (wakes it).
    pub(super) fn physics_force(&mut self, id: u32, force: [f32; 3]) {
        let angle = self.partition.as_ref().unwrap().entry(id).unwrap().angle;
        let tick = self.tick;
        let (handle, physics) = self.physics.get_mut(&id).unwrap();
        physics
            .apply_force(
                force,
                [
                    rgenerals_compat::numeric::cos(angle),
                    rgenerals_compat::numeric::sin(angle),
                ],
                tick,
            )
            .expect("bounded OCL force");
        self.scheduler.set_wake_delay(*handle, tick, SLEEP_NONE);
    }
    /// `PhysicsBehavior::setAngles` on the object's transform.
    pub(super) fn set_angles(&mut self, id: u32, yaw: f32, pitch: f32, roll: f32) {
        let position = self.object(id).unwrap().position;
        let angle = self
            .physics
            .get_mut(&id)
            .unwrap()
            .1
            .set_angles(position, yaw, pitch, roll);
        self.partition
            .as_mut()
            .unwrap()
            .set_transform(id, position, angle)
            .expect("bounded OCL angle");
    }
    /// `Thing::setTransformMatrix` for a plain yaw source transform.
    fn set_transform_matrix(&mut self, id: u32, mtx: &Matrix) {
        let position = self.object(id).unwrap().position;
        let angle = mtx.z_rotation();
        if let Some((_, physics)) = self.physics.get_mut(&id) {
            physics.clear_rotation();
        }
        self.partition
            .as_mut()
            .unwrap()
            .set_transform(id, position, angle)
            .expect("bounded OCL angle");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic body: exercise the OCL dispatch, mass-scaled impulse and spin
    /// without a death animation or locomotor changing the result.
    #[test]
    fn random_force_affects_primary_only_for_the_object_overload() {
        let scenario = Scenario {
            schema_version: 2,
            rules: crate::RULES.into(),
            tick_limit: 2,
            terrain: Some(TerrainSetup {
                map: "synthetic.map".into(),
                active_boundary: 0,
            }),
            objects: vec![Setup {
                id: Some(1),
                player: 1,
                unit: "body".into(),
                position: [100.0, 100.0, 0.0],
                angle: 0.0,
                aim_inputs: AimInputs {
                    relative_angle: 0.0,
                    aim_delta: 0.0,
                    preventing_aim: false,
                },
                module_tags: None,
                team: None,
            }],
            ..Default::default()
        };
        let template = ThingTemplate {
            name: "body".into(),
            modules: vec![ModuleSpec {
                data: ModuleData::Physics {
                    tag: "physics".into(),
                    bounce: false,
                },
                interfaces: MODULEINTERFACE_UPDATE,
                phase: Phase::Physics,
                construct: vec![],
                created: vec![],
                helper: false,
            }],
            ..Default::default()
        };
        let terrain = crate::terrain::Terrain::new(
            32,
            32,
            1,
            vec![0; 32 * 32],
            vec![0; 4 * 32],
            vec![[30, 30]],
            0,
        )
        .unwrap();
        let mut world =
            World::with_terrain(&scenario, vec![template].into(), Some(Arc::new(terrain))).unwrap();
        world
            .enable_partition(
                40.0,
                &[crate::partition::Geometry {
                    shape: crate::partition::Shape::Cylinder,
                    small: true,
                    major: 1.0,
                    minor: 1.0,
                }],
            )
            .unwrap();
        world
            .enable_physics(&[Some(crate::physics::Definition {
                mass: 2.0,
                gravity: -0.1,
                forward_friction: 0.0,
                lateral_friction: 0.0,
                aerodynamic_friction: 0.0,
                min_fall_speed: 999.0,
                fall_damage_factor: 0.0,
                allow_bounce: false,
                kill_when_resting: false,
                pitch_roll_yaw_factor: 1.0,
                shock: crate::physics::DEFAULT_SHOCK,
                center_of_mass_offset: 0.0,
                ground_stiffness: 0.5,
                no_collide_force: false,
            })])
            .unwrap();
        world
            .enable_effects(BTreeMap::from([(
                "kick".into(),
                data::Ocl {
                    nuggets: vec![Nugget::ApplyRandomForce {
                        spin_rate: 0.2,
                        min_magnitude: 8.0,
                        max_magnitude: 8.0,
                        min_pitch: PI / 2.0,
                        max_pitch: PI / 2.0,
                    }],
                },
            )]))
            .unwrap();

        // The location overload does nothing, even with a valid primary object.
        world.create_ocl_at("kick", 1, [100.0, 100.0, 0.0], [0.0; 3], 0.0);
        assert_eq!(world.physics[&1].1.snapshot().acceleration, [0.0; 3]);
        assert_eq!(world.physics[&1].1.snapshot().rates, [0.0; 3]);
        world.create_ocl("kick", 1);
        let state = world.physics[&1].1.snapshot();
        assert!((state.acceleration[2] - 4.0).abs() < 0.0001);
        assert!(state.acceleration[..2].iter().all(|v| v.abs() < 0.0001));
        assert!(state.rates.iter().all(|r| r.abs() <= 0.2));
        assert!(state.rates.iter().any(|r| *r != 0.0));
        assert!(!state.bounce, "this nugget does not enable bouncing");
        let rates = state.rates;
        // Another application adds force but replaces the angular rates.
        world.create_ocl("kick", 1);
        assert!((world.physics[&1].1.snapshot().acceleration[2] - 8.0).abs() < 0.0001);
        assert_ne!(world.physics[&1].1.snapshot().rates, rates);
        world.step(|_| {});
        world.step(|_| {});
        assert!(
            world.object(1).unwrap().position[2] > 0.0,
            "impulse wakes physics"
        );
        // Missing primary and primary without physics are source DEBUG_CRASH no-ops.
        world.physics.remove(&1);
        world.create_ocl("kick", 1);
        world.create_ocl("kick", 999);
        assert!(world.boundaries().is_empty());
    }
}

#[cfg(test)]
mod fade_tests {
    use super::*;
    use crate::objects::bonus::tests::world;

    /// Source-derived Drawable::fadeIn/fadeOut from an OCL's FadeIn/FadeOut (the Rebel
    /// Ambush's 3000 ms FadeTime): the opacity is the elapsed share of FadeTime fading
    /// in, the remaining share fading out; a finished fade in is opaque again and a
    /// finished fade out stays transparent.
    #[test]
    fn ocl_fade_sets_the_drawable_opacity_over_fade_time() {
        let unit = ThingTemplate {
            name: "rebel".into(),
            ..Default::default()
        };
        let sphere = crate::partition::Geometry {
            shape: crate::partition::Shape::Sphere,
            small: false,
            major: 5.0,
            minor: 5.0,
        };
        let mut w = world(vec![unit], &[sphere], &[("rebel", [50.0, 50.0, 0.0])]);
        let index = w.index(1).unwrap();
        let o = w.objects[index].as_mut().unwrap();
        o.drawable_fade = Some((10, 90, true));
        assert_eq!(o.drawable_opacity(10), Some(0.0));
        assert_eq!(o.drawable_opacity(55), Some(0.5));
        assert_eq!(o.drawable_opacity(100), Some(1.0));
        assert_eq!(o.drawable_opacity(101), None);
        o.drawable_fade = Some((10, 90, false));
        assert_eq!(o.drawable_opacity(10), Some(1.0));
        assert_eq!(o.drawable_opacity(101), Some(0.0));
    }
}
