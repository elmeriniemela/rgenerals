//! World integration of ProductionUpdate: MSG_QUEUE_UNIT_CREATE / MSG_CANCEL_UNIT_CREATE,
//! the per-frame queue update and SupplyCenterProductionExitUpdate. See docs/PRODUCTION.md.
use super::*;
use crate::production::{self as prod, Entry, Queue};

impl World {
    pub fn production_report(&self) -> Option<&prod::System> {
        self.production.as_ref()
    }
    /// Prepare producers once after movement, supply and construction. `specs` is
    /// indexed by template; a producer template without one has no ProductionUpdate
    /// interface the commands can use.
    pub fn enable_production(
        &mut self,
        specs: Vec<Option<prod::Spec>>,
        rally_surfaces: u32,
    ) -> Result<(), String> {
        if self.production.is_some()
            || self.tick != 0
            || !self.movement_enabled
            || self.construction.is_none()
            || specs.len() != self.templates.len()
            || specs.iter().flatten().any(|s| {
                s.max_queue == 0
                    || s.create_point
                        .iter()
                        .chain(&s.natural_rally)
                        .any(|v| !v.is_finite())
            })
        {
            return Err("production requires a fresh world with movement and construction".into());
        }
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"production-v1");
        identity.update(&serde_json::to_vec(&(&specs, rally_surfaces)).map_err(|e| e.to_string())?);
        self.config_crc = identity.value();
        let mut queues = BTreeMap::new();
        for o in self.objects() {
            if specs[o.template].is_some() {
                queues.insert(o.actor.id, Queue::default());
            }
        }
        self.production = Some(prod::System {
            specs: specs.into(),
            queues,
            rally_surfaces,
        });
        Ok(())
    }
    /// The ProductionUpdate module of a producer, once production is prepared.
    pub(super) fn is_production_module(&self, object: u32, slot: usize) -> bool {
        self.production
            .as_ref()
            .is_some_and(|p| p.queues.contains_key(&object))
            && matches!(&self.object(object).unwrap().modules[slot],
                ModuleData::Stub { name, .. } if name == "ProductionUpdate")
    }
    /// Player::canBuildMoreOfType: living objects of the type plus, for mobile types,
    /// queued entries of every living producer of that player.
    fn can_build_more_of_type(&self, player: u32, template: usize) -> bool {
        let c = self.construction.as_ref().unwrap();
        let maximum = c.specs[template].maximum;
        if maximum == 0 {
            return true;
        }
        let queued = !self.templates[template].is_kind_of("STRUCTURE");
        let mut count = 0;
        for o in self.objects().filter(|o| o.actor.player == player) {
            if o.actor.health <= 0.0 {
                continue;
            }
            if o.template == template {
                count += 1;
            }
            if queued && let Some(q) = self.production.as_ref().unwrap().queues.get(&o.actor.id) {
                count += q
                    .entries
                    .iter()
                    .filter(|e| e.upgrade.is_none() && e.template == template)
                    .count();
            }
        }
        count < maximum as usize
    }
    /// MSG_QUEUE_UNIT_CREATE for the single selected producer: ProductionUpdate::
    /// queueCreateUnit behind BuildAssistant::canMakeUnit.
    pub(super) fn queue_unit(&mut self, producer: u32, unit: &str, production_id: u32) {
        let Some(system) = &self.production else {
            self.boundary(producer, "production: setup unavailable");
            return;
        };
        let Some(o) = self.object(producer) else {
            return;
        };
        let (player, ptemplate) = (o.actor.player, o.template);
        let constructing = o.conditions.constructing || o.actor.health <= 0.0;
        let Some(spec) = &system.specs[ptemplate] else {
            return; // getProductionUpdateInterface() is NULL
        };
        let Some(template) = self.templates.iter().position(|t| t.name == unit) else {
            self.boundary(producer, "production: template unavailable");
            return;
        };
        let c = self.construction.as_ref().unwrap();
        if constructing
            || self.templates[template].is_kind_of("STRUCTURE")
            || self.retained.move_specs[template].is_none()
            || !c.report.players.contains_key(&player)
            || c.report
                .sites
                .get(&producer)
                .is_some_and(|s| s.under_construction)
        {
            self.boundary(producer, "production: unsupported producer or product");
            return;
        }
        // A runway aircraft needs ParkingPlaceBehavior's parking spaces and doors.
        if matches!(spec.exit, prod::Exit::Helipad(..))
            && !self.templates[template].is_kind_of("PRODUCED_AT_HELIPAD")
        {
            self.boundary(producer, "production: runway aircraft parking not ported");
            return;
        }
        // canMakeUnit: player cap, command set + canBuild, queue room, money.
        let u = &c.specs[template];
        if !self.can_build_more_of_type(player, template)
            || !c.specs[ptemplate].allowed.iter().any(|n| n == unit)
            || !u.buildable
            || !self.prerequisites_met(player, template)
            || system.queues[&producer].entries.len() >= spec.max_queue as usize
            || u.cost as u32 > c.report.players[&player].money
        {
            return;
        }
        // Quantity modifiers (the producer's data) apply to equivalent templates.
        let total = spec
            .quantity
            .iter()
            .find(|(name, _)| name == unit)
            .map_or(1, |(_, n)| *n);
        let cost = u.cost as u32;
        self.construction
            .as_mut()
            .unwrap()
            .report
            .players
            .get_mut(&player)
            .unwrap()
            .money -= cost;
        self.production
            .as_mut()
            .unwrap()
            .queues
            .get_mut(&producer)
            .unwrap()
            .entries
            .push(Entry {
                id: production_id,
                template,
                percent: 0.0,
                frames: 0,
                total,
                produced: 0,
                upgrade: None,
            });
    }
    /// MSG_CANCEL_UNIT_CREATE: the first entry with the ID is refunded and removed.
    pub(super) fn cancel_unit(&mut self, player: u32, producer: u32, production_id: u32) {
        let Some(o) = self.object(producer) else {
            return;
        };
        if o.actor.player != player {
            return;
        }
        let Some(q) = self
            .production
            .as_mut()
            .and_then(|s| s.queues.get_mut(&producer))
        else {
            return;
        };
        let Some(at) = q
            .entries
            .iter()
            .position(|e| e.upgrade.is_none() && e.id == production_id)
        else {
            return;
        };
        let e = q.entries.remove(at);
        self.refund(player, e.template);
    }
    /// Money::deposit of calcCostToBuild; the unsigned deposit wraps.
    fn refund(&mut self, player: u32, template: usize) {
        let c = self.construction.as_mut().unwrap();
        let cost = c.specs[template].cost as u32;
        let p = c.report.players.get_mut(&player).unwrap();
        p.money = p.money.wrapping_add(cost);
    }
    /// ProductionUpdate::onDie: cancelAndRefundAllProduction.
    pub(super) fn cancel_all_production(&mut self, producer: u32) {
        let Some(player) = self.object(producer).map(|o| o.actor.player) else {
            return;
        };
        let Some(q) = self
            .production
            .as_mut()
            .and_then(|s| s.queues.get_mut(&producer))
        else {
            return;
        };
        let entries = std::mem::take(&mut q.entries);
        for e in entries {
            match e.upgrade {
                Some(name) => self.refund_upgrade(player, &name),
                None => self.refund(player, e.template),
            }
        }
    }
    /// ProductionUpdate::updateDoors for DOOR_1 (model-condition flags are presentation).
    fn update_doors(&mut self, producer: u32, doors: prod::Doors) {
        let now = self.tick;
        let door = &mut self.queue_mut(producer).door;
        if door[0] != 0 {
            if now - door[0] > doors.opening {
                door[0] = 0;
                door[1] = now;
            }
        } else if door[1] != 0 {
            // m_holdOpen is never set: nothing ported holds a producer door open.
            if now - door[1] > doors.wait_open {
                door[1] = 0;
                door[2] = now;
            }
        } else if door[2] != 0 && now - door[2] > doors.closing {
            door[2] = 0;
        }
    }
    /// ProductionUpdate::update; always UPDATE_SLEEP_NONE.
    pub(super) fn update_production(&mut self, index: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let (producer, player, ptemplate) = (o.actor.id, o.actor.player, o.template);
        let now = self.tick;
        let sold = self.objects[index].as_ref().unwrap().sold;
        let Some(system) = &mut self.production else {
            return SLEEP_FOREVER;
        };
        let Some(spec) = system.specs[ptemplate].clone() else {
            return SLEEP_FOREVER;
        };
        system.queues.entry(producer).or_default();
        if let Some(doors) = spec.doors {
            self.update_doors(producer, doors);
        }
        let q = self
            .production
            .as_mut()
            .unwrap()
            .queues
            .get_mut(&producer)
            .unwrap();
        // Leave the "construction complete" condition when its time is up.
        if q.complete_frame != 0 && now - q.complete_frame > spec.complete_frames {
            q.complete_frame = 0;
        }
        let Some(head) = q.entries.first_mut() else {
            return SLEEP_NONE;
        };
        // A sold producer's queue is frozen (everything was refunded at sell time).
        if sold {
            return SLEEP_NONE;
        }
        head.frames += 1;
        if let Some(name) = head.upgrade.clone() {
            // UpgradeTemplate::calcTimeToBuild: BuildTime in frames, no power penalty.
            let seconds = self.retained.upgrades.get(&name).map_or(0.0, |u| u.seconds);
            let total = (seconds * 30.0) as i32;
            head.percent = head.frames as f32 / total as f32 * 100.0;
            if head.percent >= 100.0 {
                q.entries.remove(0);
                self.complete_upgrade(player, &name);
            }
            return SLEEP_NONE;
        }
        let c = self.construction.as_ref().unwrap();
        let Some(money) = c.report.players.get(&player) else {
            q.entries.remove(0);
            return SLEEP_NONE;
        };
        let total = crate::construction::frames(c.specs[head.template].seconds, money, &c.rules);
        head.percent = head.frames as f32 / total as f32 * 100.0;
        if head.percent < 100.0 {
            return SLEEP_NONE;
        }
        // Exit as many as the exit interface lets through. The single door is always
        // reservable; with a door animation the unit waits for the open door, and the
        // finished entry keeps "overbuilding" until then.
        let (template, remaining) = (head.template, head.remaining());
        for _ in 0..remaining {
            if spec.doors.is_some() {
                let door = &mut self.queue_mut(producer).door;
                if door[0] == 0 && door[1] == 0 && door[2] == 0 {
                    door[0] = now;
                } else if door[1] != 0 {
                    door[1] = now;
                } else if door[2] != 0 {
                    door[1] = now;
                    door[2] = 0;
                }
            }
            let q = self.queue_mut(producer);
            if q.complete_frame == 0 {
                q.complete_frame = now;
            }
            if spec.doors.is_some() && q.door[1] == 0 {
                continue;
            }
            self.exit_unit(producer, template, &spec);
            self.queue_mut(producer).entries[0].produced += 1;
        }
        let q = self.queue_mut(producer);
        if q.entries[0].remaining() == 0 {
            q.entries.remove(0);
        }
        SLEEP_NONE
    }
    fn queue_mut(&mut self, producer: u32) -> &mut Queue {
        self.production
            .as_mut()
            .unwrap()
            .queues
            .get_mut(&producer)
            .unwrap()
    }
    /// MSG_SET_RALLY_POINT: `doSetRallyPoint` needs a quick path for a BasicHumanLocomotor
    /// unit from the producer; then the exit interface remembers the point.
    pub(super) fn set_rally_point(&mut self, producer: u32, position: [f32; 3]) {
        let (Some(system), Some(o)) = (&self.production, self.object(producer)) else {
            return;
        };
        let surfaces = system.rally_surfaces;
        let from = o.position;
        let Some(finder) = &self.pathfinder else {
            return;
        };
        if position
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 100_000.0)
            || !finder.quick_does_path_exist(surfaces, from, position)
        {
            return;
        }
        if let Some(q) = self
            .production
            .as_mut()
            .and_then(|s| s.queues.get_mut(&producer))
        {
            q.rally = Some(position);
        }
    }
    /// newObject + the exit module's exitObjectViaDoor (SupplyCenter or Default) + the
    /// producer-side callbacks of ProductionUpdate::update.
    fn exit_unit(&mut self, producer: u32, template: usize, spec: &prod::Spec) {
        if let prod::Exit::Helipad(bone, rotation) = spec.exit {
            return self.exit_helipad(producer, template, bone, rotation);
        }
        let o = self.object(producer).unwrap();
        let (position, player) = (o.position, o.actor.player);
        let angle = self
            .partition
            .as_ref()
            .unwrap()
            .entry(producer)
            .unwrap()
            .angle;
        let mut at = crate::supply::to_world(position, angle, spec.create_point);
        at[2] = self
            .terrain
            .as_ref()
            .unwrap()
            .sample(at[0], at[1])
            .expect("exit point on the map")
            .height;
        let setup = Setup {
            id: None,
            player,
            unit: self.templates[template].name.clone(),
            position: at,
            angle,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
        };
        let id = self
            .new_object(&setup)
            .expect("validated production template");
        self.register_spawned(id)
            .expect("validated production registration");
        // The natural rally point, then the player's rally point when set.
        let mut natural = spec.natural_rally;
        if spec.exit == prod::Exit::Default {
            // getNaturalRallyPoint(offset = TRUE): two cells further along its direction.
            let length2 =
                natural[0] * natural[0] + natural[1] * natural[1] + natural[2] * natural[2];
            if length2 != 0.0 {
                let inverse = crate::terrain::inv_sqrt(length2);
                let offset = natural.map(|v| v * inverse * (2.0 * crate::pathfinding::CELL_SIZE));
                natural = [
                    natural[0] + offset[0],
                    natural[1] + offset[1],
                    natural[2] + offset[2],
                ];
            }
        }
        let mut path = vec![crate::supply::to_world(position, angle, natural)];
        let index = self.index(id).unwrap();
        let mover = self.mover(index);
        if let Some(mut rally) = self.queue_mut(producer).rally {
            match spec.exit {
                prod::Exit::None | prod::Exit::Helipad(..) => {}
                prod::Exit::SupplyCenter => path.push(rally),
                prod::Exit::Default => {
                    if let Some(mover) = mover.filter(|m| !m.airborne) {
                        let (adjusted, _) = self.with_motion(index, false, |_, ctx| {
                            ctx.is_some_and(|ctx| {
                                ctx.finder.adjust_destination(
                                    &mover,
                                    ctx.units,
                                    ctx.position,
                                    &mut rally,
                                    None,
                                )
                            })
                        });
                        if adjusted {
                            path.push(rally);
                        }
                    }
                }
            }
        }
        let mobile = self.retained.move_specs[template].is_some();
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.follow_exit_path(view, id, rng, effects, ctx, path, producer, mobile, true)
        });
        // SupplyTruckAIInterface::setForceWantingState(true).
        if let Some(truck) = self.objects[index]
            .as_mut()
            .unwrap()
            .ai
            .as_mut()
            .and_then(Ai::truck_mut)
        {
            truck.force_wanting = true;
        }
        self.boundary(
            id,
            "production: upgrade/script/stat/audio/create-module callbacks not ported",
        );
    }
    /// `ParkingPlaceBehavior::exitObjectViaDoor` for a PRODUCED_AT_HELIPAD unit
    /// (DOOR_NONE_NEEDED): created at the HeliPark01 bone, then told to move to the
    /// rally point, else to the bone itself (its JetAIUpdate allows air locomotion at
    /// once since it holds no parking space, so it lifts off).
    fn exit_helipad(&mut self, producer: u32, template: usize, bone: [f32; 3], rotation: f32) {
        let o = self.object(producer).unwrap();
        let (position, player) = (o.position, o.actor.player);
        let angle = self
            .partition
            .as_ref()
            .unwrap()
            .entry(producer)
            .unwrap()
            .angle;
        let at = crate::supply::to_world(position, angle, bone);
        let setup = Setup {
            id: None,
            player,
            unit: self.templates[template].name.clone(),
            position: at,
            angle: crate::locomotor::normalize(angle + rotation),
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
        };
        let id = self
            .new_object(&setup)
            .expect("validated production template");
        self.register_spawned(id)
            .expect("validated production registration");
        let goal = self.queue_mut(producer).rally.unwrap_or(at);
        let mobile = !self.templates[template].is_kind_of("IMMOBILE");
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.move_to_position(
                view,
                id,
                rng,
                effects,
                ctx,
                goal,
                mobile,
                false,
                CommandSource::Ai,
            )
        });
        self.boundary(
            id,
            "production: upgrade/script/stat/audio/create-module callbacks not ported",
        );
    }
    /// ThingFactory/GameLogic registration of an object created during play, in the
    /// order the setup path registers each subsystem.
    pub(super) fn register_spawned(&mut self, id: u32) -> Result<(), String> {
        let index = self.index(id).unwrap();
        let o = self.objects[index].as_ref().unwrap();
        let (template, position, angle) = (o.template, o.position, o.angle);
        let immobile = self.templates[template].is_kind_of("IMMOBILE");
        self.partition.as_mut().unwrap().register(
            id,
            position,
            angle,
            self.retained.geometries[template],
            immobile,
        )?;
        let o = self.objects[index].as_ref().unwrap();
        let physics = o.handles.iter().copied().find(|&h| {
            matches!(&o.modules[self.module_refs[h].slot],
                ModuleData::Stub { name, .. } if name == "PhysicsBehavior")
        });
        if let Some(handle) = physics {
            let d = self.retained.physics_defs[template]
                .clone()
                .ok_or("missing physics definition")?;
            self.physics
                .insert(id, (handle, crate::physics::Physics::new(d)?));
        }
        let mut finder = self.pathfinder.take().unwrap();
        if let Some(fp) = self.footprint(index)
            && let Err(note) = finder.classify_object_footprint(&fp, true, self.tick)
        {
            self.boundary(id, note);
        }
        let move_specs = self.retained.move_specs.clone();
        let o = self.objects[index].as_ref().unwrap();
        let attached = match &move_specs[template] {
            Some(spec) if o.ai.is_some() && self.physics.contains_key(&id) => {
                self.attach_mover(&mut finder, index, spec)
            }
            _ => Ok(()),
        };
        self.pathfinder = Some(finder);
        attached?;
        if let Some(spec) = self.retained.truck_specs.get(template).copied().flatten() {
            self.attach_truck(index, spec)?;
        }
        Ok(())
    }
}
