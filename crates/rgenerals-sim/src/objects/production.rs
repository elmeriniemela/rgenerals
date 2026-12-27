//! World integration of ProductionUpdate: MSG_QUEUE_UNIT_CREATE / MSG_CANCEL_UNIT_CREATE,
//! the per-frame queue update and SupplyCenterProductionExitUpdate. See docs/PRODUCTION.md.
use super::*;
use crate::production::{self as prod, Entry, Queue};

/// ParkingPlaceBehavior.cpp `HEAL_RATE_FRAMES` (LOGICFRAMES_PER_SECOND / 5).
const HEAL_RATE_FRAMES: u32 = 6;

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
            parking: Default::default(),
            specs: specs.into(),
            queues,
            rally_surfaces,
        });
        Ok(())
    }
    /// The ProductionUpdate module of a producer, once production is prepared.
    pub(super) fn is_production_module(&self, object: u32) -> bool {
        self.production
            .as_ref()
            .is_some_and(|p| p.queues.contains_key(&object))
    }
    /// Player::canBuildMoreOfType: living objects of the type plus, for mobile types,
    /// queued entries of every living producer of that player.
    /// `countExisting`'s match: an equivalent template, or one sharing its
    /// `MaxSimultaneousLinkKey`.
    pub(super) fn same_type(&self, template: usize, other: usize) -> bool {
        let specs = &self.construction.as_ref().unwrap().specs;
        self.equivalent(template, other)
            || specs[template]
                .link
                .as_ref()
                .is_some_and(|key| specs[other].link.as_ref() == Some(key))
    }
    pub(super) fn can_build_more_of_type(&self, player: u32, template: usize) -> bool {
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
            if self.same_type(template, o.template) {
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
    /// A product with a move spec, or whose BuildVariations (the Technical's chassis,
    /// one of which `newObject` builds) all have one.
    fn movable_product(&self, template: usize) -> bool {
        let variations = &self.templates[template].build_variations;
        self.retained.move_specs[template].is_some()
            || (!variations.is_empty()
                && variations.iter().all(|v| {
                    self.templates
                        .iter()
                        .position(|t| &t.name == v)
                        .is_some_and(|i| self.retained.move_specs[i].is_some())
                }))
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
            || !self.movable_product(template)
            || !c.report.players.contains_key(&player)
            || c.report
                .sites
                .get(&producer)
                .is_some_and(|s| s.under_construction)
        {
            self.boundary(producer, "production: unsupported producer or product");
            return;
        }
        let parking = matches!(spec.exit, prod::Exit::Parking(_));
        let helipad = self.templates[template].is_kind_of("PRODUCED_AT_HELIPAD");
        // canMakeUnit: player cap, command set + canBuild, queue room, money.
        if !self.can_build_more_of_type(player, template)
            || !c.specs[ptemplate].allowed.iter().any(|n| n == unit)
            || !self.can_build_status(player, template)
            || !self.prerequisites_met(player, template)
            || system.queues[&producer].entries.len() >= spec.max_queue as usize
            || self.build_cost(player, template) > c.report.players[&player].money
        {
            return;
        }
        // canQueueCreateUnit / queueCreateUnit: a runway aircraft reserves its parking
        // space's door when queued (ParkingPlaceBehavior::shouldReserveDoorWhenQueued).
        let mut exit_door = prod::DOOR_NONE_AVAILABLE;
        if parking && !helipad {
            exit_door = self.reserve_door_for_exit(producer, template);
            if exit_door == prod::DOOR_NONE_AVAILABLE {
                return;
            }
        }
        let system = self.production.as_ref().unwrap();
        let spec = system.specs[ptemplate].as_ref().unwrap();
        // Quantity modifiers (the producer's data) apply to equivalent templates.
        let total = spec
            .quantity
            .iter()
            .find(|(name, _)| {
                self.template_index(name)
                    .is_some_and(|t| self.equivalent(t, template))
            })
            .map_or(1, |(_, n)| *n);
        let cost = self.build_cost(player, template);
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
                exit_door,
            });
    }
    /// ProductionUpdate::queueCreateUnit called by a module (FlightDeckBehavior's
    /// replacements): no cost and no build checks; requestUniqueUnitID numbers it.
    pub(super) fn queue_unit_for_free(&mut self, producer: u32, template: usize) -> bool {
        let exit_door = self.reserve_door_for_exit(producer, template);
        let Some(q) = self
            .production
            .as_mut()
            .and_then(|s| s.queues.get_mut(&producer))
        else {
            return false;
        };
        let id = q
            .entries
            .iter()
            .map(|e| e.id.wrapping_add(1))
            .max()
            .unwrap_or(1);
        q.entries.push(Entry {
            id,
            template,
            percent: 0.0,
            frames: 0,
            total: 1,
            produced: 0,
            upgrade: None,
            exit_door,
        });
        true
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
        self.unreserve_door_for_exit(producer, e.exit_door);
        self.refund(player, e.template);
    }
    /// Money::deposit of calcCostToBuild; the unsigned deposit wraps.
    fn refund(&mut self, player: u32, template: usize) {
        let cost = self.build_cost(player, template);
        let c = self.construction.as_mut().unwrap();
        let p = c.report.players.get_mut(&player).unwrap();
        p.money = p.money.wrapping_add(cost);
        if cost > 0 {
            self.academy_income(player);
        }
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
                None => {
                    self.unreserve_door_for_exit(producer, e.exit_door);
                    self.refund(player, e.template)
                }
            }
        }
    }
    /// ProductionUpdate::updateDoors (model-condition flags are presentation).
    fn update_doors(&mut self, producer: u32, doors: prod::Doors) {
        let now = self.tick;
        for door in &mut self.queue_mut(producer).doors {
            if door.opened != 0 {
                if now - door.opened > doors.opening {
                    door.opened = 0;
                    door.wait_open = now;
                }
            } else if door.wait_open != 0 {
                if now - door.wait_open > doors.wait_open && !door.hold_open {
                    door.wait_open = 0;
                    door.closed = now;
                }
            } else if door.closed != 0 && !door.hold_open && now - door.closed > doors.closing {
                door.closed = 0;
            }
        }
    }
    /// ProductionUpdate::setHoldDoorOpen.
    pub(super) fn set_hold_door_open(&mut self, producer: u32, door: i32, hold: bool) {
        let now = self.tick;
        if !(0..prod::DOOR_COUNT as i32).contains(&door) {
            return;
        }
        let Some(q) = self
            .production
            .as_mut()
            .and_then(|s| s.queues.get_mut(&producer))
        else {
            return;
        };
        let d = &mut q.doors[door as usize];
        d.hold_open = hold;
        if hold && d.opened == 0 && d.wait_open == 0 && d.closed == 0 {
            d.opened = now;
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
        let q = system.queues.entry(producer).or_default();
        if let prod::Exit::Queue(queue) = spec.exit {
            // QueueProductionExitUpdate::update (after ProductionUpdate, so here for the
            // previous frame): a free exit clears the delay, otherwise it counts down.
            if queue_free(q, queue) {
                q.exit_delay = 0;
            } else {
                q.exit_delay -= 1;
            }
        }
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
        // Original dirty flags publish after updateDoors/complete expiry but before
        // this frame's queue progress can request another door or finish a unit.
        q.phase = prod::Phase {
            active: !q.entries.is_empty(),
            complete: q.complete_frame != 0,
            doors: q.doors,
        };
        let Some(head) = q.entries.first_mut() else {
            return SLEEP_NONE;
        };
        // A sold producer's queue is frozen (everything was refunded at sell time).
        if sold {
            return SLEEP_NONE;
        }
        // A unit a script no longer allows is cancelled and refunded (dozers stay).
        if head.upgrade.is_none() {
            let (template, id) = (head.template, head.id);
            if !self.allowed_to_build(player, template)
                && !self.templates[template].is_kind_of("DOZER")
            {
                self.cancel_unit(player, producer, id);
                return SLEEP_NONE;
            }
        }
        let q = self
            .production
            .as_mut()
            .unwrap()
            .queues
            .get_mut(&producer)
            .unwrap();
        let head = q.entries.first_mut().unwrap();
        head.frames += 1;
        if let Some(name) = head.upgrade.clone() {
            // UpgradeTemplate::calcTimeToBuild: BuildTime in frames, no power penalty.
            let seconds = self.retained.upgrades.get(&name).map_or(0.0, |u| u.seconds);
            let total = (seconds * 30.0) as i32;
            head.percent = head.frames as f32 / total as f32 * 100.0;
            if head.percent >= 100.0 {
                q.entries.remove(0);
                // ScriptEngine::notifyOfCompletedUpgrade.
                if let Some(engine) = self.scripts.as_mut() {
                    engine
                        .completed_upgrades
                        .push((player, name.clone(), producer));
                }
                self.notices.push(Notice::UpgradeComplete {
                    object: producer,
                    upgrade: name.clone(),
                });
                self.complete_upgrade(player, producer, &name);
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
        // A spawn-point exit only takes SpawnBehavior's spawns here.
        if matches!(spec.exit, prod::Exit::None | prod::Exit::SpawnPoint(_)) {
            return SLEEP_NONE;
        }
        for _ in 0..remaining {
            let mut exit_door = self.queue_mut(producer).entries[0].exit_door;
            if exit_door == prod::DOOR_NONE_AVAILABLE {
                exit_door = match spec.exit {
                    prod::Exit::Parking(_) => self.reserve_door_for_exit(producer, template),
                    // QueueProductionExitUpdate::reserveDoorForExit.
                    prod::Exit::Queue(queue) => {
                        if queue_free(self.queue_mut(producer), queue) {
                            0
                        } else {
                            prod::DOOR_NONE_AVAILABLE
                        }
                    }
                    // Default/SupplyCenter exits always offer DOOR_1.
                    _ => 0,
                };
                self.queue_mut(producer).entries[0].exit_door = exit_door;
            }
            if exit_door == prod::DOOR_NONE_AVAILABLE {
                continue;
            }
            // DOOR_NONE_NEEDED has no door to animate.
            let door = (exit_door >= 0).then_some(exit_door as usize);
            if let (Some(_), Some(i)) = (spec.doors.filter(|d| d.count > 0), door) {
                let d = &mut self.queue_mut(producer).doors[i];
                if d.opened == 0 && d.wait_open == 0 && d.closed == 0 {
                    d.opened = now;
                } else if d.wait_open != 0 {
                    d.wait_open = now;
                } else if d.closed != 0 {
                    d.wait_open = now;
                    d.closed = 0;
                }
            }
            let q = self.queue_mut(producer);
            if q.complete_frame == 0 {
                q.complete_frame = now;
            }
            let open = match (spec.doors.filter(|d| d.count > 0), door) {
                (Some(_), Some(i)) => q.doors[i].wait_open != 0,
                _ => true,
            };
            if !open {
                continue;
            }
            self.exit_unit(producer, template, &spec, exit_door);
            // The new object (the newest of this template, or a build variation of
            // it, the producer made).
            let first = self.queue_mut(producer).entries[0].produced == 0;
            let object = self
                .objects()
                .filter(|o| o.producer == producer && self.equivalent(o.template, template))
                .map(|o| o.actor.id)
                .max();
            if let Some(object) = object {
                self.notices.push(Notice::Produced { object, first });
            }
            let e = &mut self.queue_mut(producer).entries[0];
            e.exit_door = prod::DOOR_NONE_AVAILABLE;
            e.produced += 1;
        }
        let q = self.queue_mut(producer);
        if q.entries[0].remaining() == 0 {
            q.entries.remove(0);
        }
        SLEEP_NONE
    }
    pub(super) fn queue_mut(&mut self, producer: u32) -> &mut Queue {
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
        let set = !position
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 100_000.0)
            && finder.quick_does_path_exist(surfaces, from, position);
        self.notices.push(Notice::RallyPoint {
            object: producer,
            position,
            set,
        });
        if !set {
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
    fn exit_unit(&mut self, producer: u32, template: usize, spec: &prod::Spec, door: i32) {
        self.exit_unit_notified(producer, template, spec, door, false);
    }
    /// SpawnBehavior notifies the player before exit; ProductionUpdate does so after.
    pub(super) fn exit_unit_notified(
        &mut self,
        producer: u32,
        template: usize,
        spec: &prod::Spec,
        door: i32,
        before_exit: bool,
    ) -> Option<u32> {
        if let prod::Exit::Parking(p) = &spec.exit {
            if door == prod::DOOR_NONE_NEEDED {
                let Some((bone, rotation)) = p.heli_park else {
                    self.boundary(producer, "production: airfield without a HeliPark01 bone");
                    return None;
                };
                self.exit_helipad(producer, template, bone, rotation);
                return None;
            }
            if p.deck.is_some() {
                self.exit_deck(producer, template);
            } else {
                self.exit_parking(producer, template, door);
            }
            return None;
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
        let ground = self
            .terrain
            .as_ref()
            .unwrap()
            .sample(at[0], at[1])
            .expect("exit point on the map")
            .height;
        // Only an AllowAirborneCreation queue exit keeps a create point off the ground
        // (the producer's own velocity is not passed on: producers do not move).
        if !matches!(spec.exit, prod::Exit::Queue(q) if q.airborne) {
            at[2] = ground;
        }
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
            team: if before_exit {
                o.team
                    .and_then(|t| self.players.as_ref().map(|r| r.teams[t].name.clone()))
            } else {
                None
            },
        };
        let id = self
            .new_object(&setup)
            .expect("validated production template");
        self.register_spawned(id)
            .expect("validated production registration");
        let created_index = self.index(id).unwrap();
        self.objects[created_index].as_mut().unwrap().producer = producer;
        if before_exit {
            self.ai_unit_produced(producer, id);
        }
        self.follow_production_exit(producer, id, spec, position, angle);
        if let prod::Exit::Queue(queue) = spec.exit {
            let q = self.queue_mut(producer);
            q.exit_delay = queue.delay;
            if q.bursts_used < queue.initial_burst {
                q.bursts_used += 1;
            }
        }
        // SupplyCenterProductionExitUpdate's setForceWantingState(true); other exits
        // leave a supply AI idle at the rally point.
        if spec.exit == prod::Exit::SupplyCenter
            && let Some(truck) = self.objects[created_index]
                .as_mut()
                .unwrap()
                .ai
                .as_mut()
                .and_then(Ai::truck_mut)
        {
            truck.force_wanting = true;
        }
        // SupplyCenterProductionExitUpdate's GrantTemporaryStealth.
        self.grant_temporary_stealth(producer, id, spec.grant_stealth);
        if !before_exit {
            self.ai_unit_produced(producer, id);
        }
        self.score_built(id, true);
        self.academy_unit_produced(producer, id);
        Some(id)
    }
    /// `ParachuteContain::onRemoving`'s spawn rally point: a landed rider whose
    /// transport's producer has a UseSpawnRallyPoint exit (the Reinforcement Pad)
    /// leaves by that exit's `exitObjectViaDoor`. False when there is none.
    pub(super) fn exit_via_spawn_rally(&mut self, rider: u32) -> bool {
        let producer = self
            .object(rider)
            .and_then(|o| self.object(o.producer))
            .and_then(|t| self.object(t.producer));
        let Some((pad, template, position, layer)) =
            producer.map(|p| (p.actor.id, p.template, p.position, Self::object_layer(p)))
        else {
            return false;
        };
        let Some(spec) = self
            .production
            .as_ref()
            .and_then(|s| s.specs[template].clone())
            .filter(|s| s.spawn_rally)
        else {
            return false;
        };
        let angle = self.partition.as_ref().unwrap().entry(pad).unwrap().angle;
        let mut at = crate::supply::to_world(position, angle, spec.create_point);
        at[2] = self
            .terrain
            .as_ref()
            .map_or(0.0, |t| t.layer_height(at[0], at[1], layer));
        let _ = self.set_position(rider, at);
        let _ = self.set_orientation(rider, angle);
        let ri = self.index(rider).unwrap();
        self.set_object_layer(ri, layer);
        self.follow_production_exit(pad, rider, &spec, position, angle);
        true
    }
    /// The exit path of `exitObjectViaDoor`: the natural rally point, then the
    /// player's rally point when set, followed by `aiFollowExitProductionPath`.
    fn follow_production_exit(
        &mut self,
        producer: u32,
        id: u32,
        spec: &prod::Spec,
        position: [f32; 3],
        angle: f32,
    ) {
        let template = self.object(id).unwrap().template;
        let mut natural = spec.natural_rally;
        let default_like = matches!(spec.exit, prod::Exit::Default | prod::Exit::Queue(_));
        if default_like {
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
                prod::Exit::None | prod::Exit::Parking(_) | prod::Exit::SpawnPoint(_) => {}
                prod::Exit::SupplyCenter => path.push(rally),
                prod::Exit::Default | prod::Exit::Queue(_) => {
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
        // QueueProductionExitUpdate: without a rally point the natural point is the
        // path's end too.
        if matches!(spec.exit, prod::Exit::Queue(_)) && self.queue_mut(producer).rally.is_none() {
            path.push(path[0]);
        }
        let mobile = self.retained.move_specs[template].is_some();
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.follow_exit_path(view, id, rng, effects, ctx, path, producer, mobile, true)
        });
    }
    /// The parking spec of an airfield producer.
    pub(super) fn parking_spec(&self, producer: u32) -> Option<&prod::ParkingSpec> {
        let o = self.object(producer)?;
        match &self.production.as_ref()?.specs[o.template].as_ref()?.exit {
            prod::Exit::Parking(p) => Some(p),
            _ => None,
        }
    }
    /// `ParkingPlaceBehavior::buildInfo` (lazily, once built) and `purgeDead`.
    pub(super) fn parking_state(&mut self, producer: u32) -> Option<&mut prod::Parking> {
        let spec = self.parking_spec(producer)?.clone();
        let o = self.object(producer)?;
        let building = o.conditions.constructing || o.sold;
        let dead: Vec<u32> = self
            .production
            .as_ref()?
            .parking
            .get(&producer)
            .map(|p| {
                p.spaces
                    .iter()
                    .map(|s| s.0)
                    .chain(p.runways.iter().flat_map(|r| [r.0, r.1]))
                    .filter(|&id| id != 0)
                    .filter(|&id| self.object(id).is_none_or(Self::effectively_dead))
                    .collect()
            })
            .unwrap_or_default();
        let dead_healees: Vec<u32> = self
            .production
            .as_ref()?
            .parking
            .get(&producer)
            .map(|p| {
                p.healing
                    .iter()
                    .copied()
                    .filter(|&id| self.object(id).is_none_or(Self::effectively_dead))
                    .collect()
            })
            .unwrap_or_default();
        let system = self.production.as_mut()?;
        if let Some(p) = system.parking.get_mut(&producer) {
            p.healing.retain(|id| !dead_healees.contains(id));
        }
        let mut built = false;
        if let std::collections::btree_map::Entry::Vacant(e) = system.parking.entry(producer) {
            if building {
                return None;
            }
            // FlightDeckBehavior::buildInfo: deck spaces and runways, then the payload.
            let (spaces, runways) = match &spec.deck {
                Some(d) => (d.spaces.len(), d.runways.len()),
                None => (spec.spaces.len(), spec.runways.len()),
            };
            e.insert(prod::Parking {
                spaces: vec![(0, false); spaces],
                runways: vec![(0, 0, false); runways],
                healing: vec![],
                next_heal_frame: u32::MAX,
                deck: spec.deck.as_ref().map(|_| {
                    Box::new(prod::Deck {
                        started_production: u32::MAX,
                        next_launch_wave: vec![0; runways],
                        ramp_up_frame: vec![0; runways],
                        catapult_frame: vec![0; runways],
                        lower_ramp_frame: vec![0; runways],
                        ramp_up: vec![false; runways],
                        ramp_door: vec![None; runways],
                        ..Default::default()
                    })
                }),
            });
            built = spec.deck.is_some();
        }
        if built {
            self.deck_build_payload(producer);
        }
        let system = self.production.as_mut()?;
        let mut released = vec![];
        let p = system.parking.get_mut(&producer)?;
        for (door, space) in p.spaces.iter_mut().enumerate() {
            if space.0 != 0 && dead.contains(&space.0) {
                *space = (0, false);
                released.push(door as i32);
            }
        }
        for r in &mut p.runways {
            if r.0 != 0 && dead.contains(&r.0) {
                r.0 = 0;
                r.2 = false;
            }
            if r.1 != 0 && dead.contains(&r.1) {
                r.1 = 0;
            }
        }
        if spec.deck.is_none() {
            for door in released {
                self.set_hold_door_open(producer, door, false);
            }
        }
        self.production.as_mut()?.parking.get_mut(&producer)
    }
    /// `ParkingPlaceBehavior::setHealee`.
    pub(super) fn set_healee(&mut self, producer: u32, healee: u32, add: bool) {
        let now = self.tick;
        let Some(p) = self.parking_state(producer) else {
            return;
        };
        let listed = p.healing.contains(&healee);
        if add && !listed {
            p.healing.push(healee);
        } else if !add && listed {
            p.healing.retain(|&id| id != healee);
        } else {
            return;
        }
        // resetWakeFrame.
        p.next_heal_frame = if p.healing.is_empty() {
            u32::MAX
        } else {
            now + HEAL_RATE_FRAMES
        };
    }
    /// `ParkingPlaceBehavior::update`: buildInfo, purgeDead, then every HEAL_RATE_FRAMES
    /// each listed aircraft gets HealAmountPerSecond's share of healing.
    pub(super) fn update_parking(&mut self, producer: u32) {
        let now = self.tick;
        let Some(heal_amount) = self.parking_spec(producer).map(|s| s.heal_amount) else {
            return;
        };
        let Some(p) = self.parking_state(producer) else {
            return;
        };
        if now < p.next_heal_frame {
            return;
        }
        p.next_heal_frame = now + HEAL_RATE_FRAMES;
        let healees = p.healing.clone();
        let amount = HEAL_RATE_FRAMES as f32 * heal_amount * (1.0 / 30.0);
        for healee in healees {
            match self.index(healee) {
                Some(index) if !Self::effectively_dead(self.objects[index].as_ref().unwrap()) => {
                    self.heal(index, amount, producer);
                }
                _ => {
                    let p = self
                        .production
                        .as_mut()
                        .unwrap()
                        .parking
                        .get_mut(&producer)
                        .unwrap();
                    p.healing.retain(|&id| id != healee);
                }
            }
        }
    }
    /// `ParkingPlaceBehavior::reserveDoorForExit` for a runway aircraft: the first
    /// empty space, reserved for exit (helipad aircraft need no door).
    pub(super) fn reserve_door_for_exit(&mut self, producer: u32, template: usize) -> i32 {
        // FlightDeckBehavior uses DOOR_1 for all production.
        if self.deck_spec(producer).is_some() {
            return 0;
        }
        if self.templates[template].is_kind_of("PRODUCED_AT_HELIPAD") {
            return prod::DOOR_NONE_NEEDED;
        }
        let Some(p) = self.parking_state(producer) else {
            return prod::DOOR_NONE_AVAILABLE;
        };
        match p.spaces.iter().position(|s| s.0 == 0 && !s.1) {
            Some(i) => {
                p.spaces[i] = (0, true);
                i as i32
            }
            None => prod::DOOR_NONE_AVAILABLE,
        }
    }
    /// `ParkingPlaceBehavior::unreserveDoorForExit`.
    pub(super) fn unreserve_door_for_exit(&mut self, producer: u32, door: i32) {
        if door < 0 || self.parking_spec(producer).is_none() || self.deck_spec(producer).is_some() {
            return;
        }
        if let Some(p) = self
            .production
            .as_mut()
            .and_then(|s| s.parking.get_mut(&producer))
            && let Some(space) = p.spaces.get_mut(door as usize)
        {
            *space = (0, false);
        }
    }
    /// Whether `reserveSpace` would succeed (after `purgeDead`): the object's own space
    /// or a free one not reserved for an exit.
    pub(super) fn can_reserve_space(&self, producer: u32, id: u32) -> bool {
        let Some(spec) = self.parking_spec(producer) else {
            return false;
        };
        let Some(p) = self
            .production
            .as_ref()
            .and_then(|s| s.parking.get(&producer))
        else {
            let o = self.object(producer);
            let spaces = spec
                .deck
                .as_ref()
                .map_or(spec.spaces.len(), |d| d.spaces.len());
            return o.is_some_and(|o| !o.conditions.constructing && !o.sold) && spaces != 0;
        };
        let free = |occupant: u32| {
            occupant == 0 || self.object(occupant).is_none_or(Self::effectively_dead)
        };
        // A deck reserves no spaces for exits.
        let deck = spec.deck.is_some();
        p.spaces.iter().any(|s| s.0 == id)
            || p.spaces
                .iter()
                .any(|s| free(s.0) && (deck || s.0 != 0 || !s.1))
    }
    /// `ParkingPlaceBehavior::hasReservedSpace`.
    pub(super) fn has_reserved_space(&self, producer: u32, id: u32) -> bool {
        self.production
            .as_ref()
            .and_then(|s| s.parking.get(&producer))
            .is_some_and(|p| p.spaces.iter().any(|s| s.0 == id))
    }
    /// `ParkingPlaceBehavior::reserveSpace` with `calcPPInfo` (world space, the
    /// parking offset along the space's orientation); holds the space's door open.
    pub(super) fn reserve_space(
        &mut self,
        producer: u32,
        id: u32,
        offset: f32,
    ) -> Option<prod::PpInfo> {
        let deck = self
            .deck_spec(producer)
            .map(|d| (d.deck_offset, d.spaces.clone()));
        let p = self.parking_state(producer)?;
        let i = match p.spaces.iter().position(|s| s.0 == id) {
            Some(i) => i,
            None => p
                .spaces
                .iter()
                .position(|s| s.0 == 0 && (deck.is_some() || !s.1))?,
        };
        p.spaces[i] = (id, false);
        // FlightDeckBehavior::reserveSpace: DECK_HEIGHT_OFFSET, no doors.
        if let Some((deck_offset, spaces)) = deck {
            if deck_offset != 0.0
                && let Some(index) = self.index(id)
            {
                self.objects[index].as_mut().unwrap().on_deck = true;
            }
            let mut info = self.deck_pp_info(producer, id)?;
            let angle = self.deck_transform_angle(producer) + spaces[i].angle;
            if offset != 0.0 {
                info.parking_space[0] += offset * rgenerals_compat::numeric::cos(angle);
                info.parking_space[1] += offset * rgenerals_compat::numeric::sin(angle);
            }
            return Some(info);
        }
        let mut info = self.pp_info(producer, id)?;
        let angle = self.space_world(producer, i).1;
        if offset != 0.0 {
            info.parking_space[0] += offset * rgenerals_compat::numeric::cos(angle);
            info.parking_space[1] += offset * rgenerals_compat::numeric::sin(angle);
        }
        self.set_hold_door_open(producer, i as i32, true);
        Some(info)
    }
    /// `ParkingPlaceBehavior::reserveRunway`: the runway of the object's space; when
    /// busy, a taking-off jet queues as next in line.
    pub(super) fn reserve_runway(&mut self, producer: u32, id: u32, landing: bool) -> bool {
        if self.deck_spec(producer).is_some() {
            return self.deck_reserve_runway(producer, id, landing);
        }
        let Some(p) = self.parking_state(producer) else {
            return false;
        };
        let Some(space) = p.spaces.iter().position(|s| s.0 == id) else {
            return false;
        };
        let runway = self.parking_spec(producer).unwrap().spaces[space].runway;
        let p = self
            .production
            .as_mut()
            .unwrap()
            .parking
            .get_mut(&producer)
            .unwrap();
        let Some(r) = p.runways.get_mut(runway) else {
            return false;
        };
        if r.0 == id {
            true
        } else if r.0 == 0 {
            r.0 = id;
            if r.1 == id {
                r.1 = 0;
                r.2 = true;
            } else {
                r.2 = false;
            }
            true
        } else {
            if !landing && r.1 == 0 {
                r.1 = id;
            }
            false
        }
    }
    /// What `reserveRunway` would answer, without its side effects.
    pub(super) fn runway_available(&self, producer: u32, id: u32) -> bool {
        let (Some(spec), Some(p)) = (
            self.parking_spec(producer),
            self.production
                .as_ref()
                .and_then(|s| s.parking.get(&producer)),
        ) else {
            return false;
        };
        let Some(space) = p.spaces.iter().position(|s| s.0 == id) else {
            return false;
        };
        p.runways
            .get(spec.spaces[space].runway)
            .is_some_and(|r| r.0 == id || r.0 == 0)
    }
    /// `transferRunwayReservationToNextInLineForTakeoff`.
    pub(super) fn transfer_runway(&mut self, producer: u32, id: u32) {
        // The aircraft carrier controls this with an iron fist.
        if self.deck_spec(producer).is_some() {
            return;
        }
        let Some(p) = self.parking_state(producer) else {
            return;
        };
        for r in &mut p.runways {
            if r.0 == id && r.1 != 0 {
                r.0 = r.1;
                r.2 = true;
                r.1 = 0;
            }
        }
    }
    /// `releaseRunway`.
    pub(super) fn release_runway(&mut self, producer: u32, id: u32) {
        let Some(p) = self.parking_state(producer) else {
            return;
        };
        for r in &mut p.runways {
            if r.0 == id {
                r.0 = 0;
                r.2 = false;
            }
            if r.1 == id {
                r.1 = 0;
            }
        }
    }
    /// `ParkingPlaceBehavior::releaseSpace`.
    pub(super) fn release_space(&mut self, producer: u32, id: u32) {
        let deck = self.deck_spec(producer).is_some();
        let Some(p) = self.parking_state(producer) else {
            return;
        };
        if deck {
            for s in &mut p.spaces {
                if s.0 == id {
                    s.0 = 0;
                }
            }
            if let Some(index) = self.index(id) {
                self.objects[index].as_mut().unwrap().on_deck = false;
            }
            return;
        }
        let mut doors = vec![];
        for (i, s) in p.spaces.iter_mut().enumerate() {
            if s.0 == id {
                *s = (0, false);
                doors.push(i as i32);
            }
        }
        for door in doors {
            self.set_hold_door_open(producer, door, false);
        }
    }
    /// The world position and Z rotation of space `i`'s parking location.
    fn space_world(&self, producer: u32, i: usize) -> ([f32; 3], f32) {
        let o = self.object(producer).unwrap();
        let angle = self
            .partition
            .as_ref()
            .unwrap()
            .entry(producer)
            .map_or(o.angle, |e| e.angle);
        let space = &self.parking_spec(producer).unwrap().spaces[i];
        (
            crate::supply::to_world(o.position, angle, space.location),
            angle + space.angle,
        )
    }
    /// `ParkingPlaceBehavior::calcPPInfo` for the space `id` holds.
    pub(super) fn pp_info(&self, producer: u32, id: u32) -> Option<prod::PpInfo> {
        let spec = self.parking_spec(producer)?;
        if spec.deck.is_some() {
            return self.deck_pp_info(producer, id);
        }
        let p = self.production.as_ref()?.parking.get(&producer)?;
        let i = p.spaces.iter().position(|s| s.0 == id)?;
        let o = self.object(producer)?;
        let angle = self
            .partition
            .as_ref()?
            .entry(producer)
            .map_or(o.angle, |e| e.angle);
        let world = |v: [f32; 3]| crate::supply::to_world(o.position, angle, v);
        let space = &spec.spaces[i];
        let (start, end) = spec.runways.get(space.runway).copied()?;
        let (start, end) = (world(start), world(end));
        const APPROACH_DIST: f32 = 0.75;
        let mut approach = end;
        approach[0] += (end[0] - start[0]) * APPROACH_DIST;
        approach[1] += (end[1] - start[1]) * APPROACH_DIST;
        approach[2] = end[2] + spec.approach_height;
        let d = [start[0] - end[0], start[1] - end[1], start[2] - end[2]];
        let mut info = prod::PpInfo {
            parking_space: world(if spec.park_in_hangars {
                space.hangar
            } else {
                space.location
            }),
            parking_orientation: angle
                + if spec.park_in_hangars {
                    space.hangar_angle
                } else {
                    space.angle
                },
            runway_prep: world(space.prep),
            runway_start: start,
            runway_end: end,
            runway_approach: approach,
            runway_exit: approach,
            runway_landing_start: end,
            runway_landing_end: start,
            hangar_internal: world(space.hangar),
            hangar_internal_orient: angle + space.hangar_angle,
            runway_takeoff_dist: (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt(),
        };
        if p.runways.iter().any(|r| r.0 == id && r.2) {
            info.runway_start = info.runway_prep;
        }
        Some(info)
    }
    /// `ParkingPlaceBehavior::exitObjectViaDoor` for a runway aircraft: it takes the
    /// space reserved for this door, appears in its hangar and taxis to the space.
    fn exit_parking(&mut self, producer: u32, template: usize, door: i32) {
        let player = self.object(producer).unwrap().actor.player;
        let setup = Setup {
            id: None,
            player,
            unit: self.templates[template].name.clone(),
            position: self.object(producer).unwrap().position,
            angle: 0.0,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        };
        let id = self
            .new_object(&setup)
            .expect("validated production template");
        let index = self.index(id).unwrap();
        self.objects[index].as_mut().unwrap().producer = producer;
        if let Some(p) = self.parking_state(producer)
            && let Some(space) = p.spaces.get_mut(door as usize)
            && space.0 == 0
            && space.1
        {
            *space = (id, false);
        }
        let offset = self.jet_data(index).map_or(0.0, |j| j.parking_offset);
        let info = self.reserve_space(producer, id, offset).unwrap_or_default();
        self.set_position(id, info.hangar_internal).ok();
        self.set_orientation(id, info.hangar_internal_orient).ok();
        self.register_spawned(id)
            .expect("validated production registration");
        // aiFollowExitProductionPath([parkingSpace]) -> JetAIUpdate::privateFollowPath.
        let goal = info.parking_space;
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.jet_taxi_from_hangar(view, id, rng, effects, ctx, producer, goal)
        });
        self.ai_unit_produced(producer, id);
        self.score_built(id, true);
        self.academy_unit_produced(producer, id);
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
            team: None,
        };
        let id = self
            .new_object(&setup)
            .expect("validated production template");
        let index = self.index(id).unwrap();
        self.objects[index].as_mut().unwrap().producer = producer;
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
        self.ai_unit_produced(producer, id);
        self.score_built(id, true);
        self.academy_unit_produced(producer, id);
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
            matches!(
                o.modules[self.module_refs[h].slot],
                ModuleData::Physics { .. }
            )
        });
        if let Some(handle) = physics {
            let d = self.retained.physics_defs[template]
                .clone()
                .ok_or("missing physics definition")?;
            self.physics
                .insert(id, (handle, crate::physics::Physics::new(d)?));
        }
        let mut finder = self.pathfinder.take().unwrap();
        if let Some(fp) = self.footprint(index) {
            finder.classify_object_footprint(&fp, true, self.tick);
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

/// `QueueProductionExitUpdate::isFreeToExit`: still bursting, or the delay is over.
pub(super) fn queue_free(q: &Queue, queue: prod::QueueExit) -> bool {
    q.bursts_used < queue.initial_burst || q.exit_delay == 0
}
