//! World integration of the supply economy: dock modules, manager registration,
//! the MSG_DOCK command, PartitionManager::findPositionAround and money deposits.
//! See docs/PRODUCTION.md.
use super::*;
use crate::partition::{Geometry, Shape};
use crate::supply::{Dock, DockSpec, FindOptions, TruckSpec};

impl World {
    /// Prepare the supply economy once after movement, partition and construction
    /// (the player's money). `docks`/`trucks` are indexed by template.
    pub fn enable_supply(
        &mut self,
        docks: &[Option<Arc<DockSpec>>],
        trucks: &[Option<TruckSpec>],
        box_value: u32,
    ) -> Result<(), String> {
        if self.supply_enabled
            || self.tick != 0
            || !self.movement_enabled
            || self.construction.is_none()
            || docks.len() != self.templates.len()
            || trucks.len() != self.templates.len()
        {
            return Err("supply requires a fresh world with movement and construction".into());
        }
        let mut hub = crate::supply::Hub {
            box_value,
            ..Default::default()
        };
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"supply-v1");
        identity.update(&box_value.to_le_bytes());
        for index in 0..self.objects.len() {
            let Some(o) = &self.objects[index] else {
                continue;
            };
            if let Some(spec) = &docks[o.template] {
                let spec = spec.clone();
                let (id, dock) = self.make_dock(index, &spec)?;
                hub.docks.insert(id, dock);
                let o = self.objects[index].as_ref().unwrap();
                match spec.kind {
                    // SupplyWarehouseCreate::onCreate: warehouses are never built.
                    crate::supply::DockKind::Warehouse => hub.warehouses.push(id),
                    // SupplyCenterCreate::onBuildComplete, called for placed objects.
                    crate::supply::DockKind::Center if !o.conditions.constructing => {
                        hub.centers.push(id)
                    }
                    crate::supply::DockKind::Center
                    | crate::supply::DockKind::Repair
                    | crate::supply::DockKind::Railed => {}
                }
            }
        }
        // Players are walked from the highest index down in the original; all
        // managers receive identical lists, so the object order is the order.
        for index in 0..self.objects.len() {
            let Some(o) = &self.objects[index] else {
                continue;
            };
            let Some(spec) = trucks[o.template] else {
                continue;
            };
            self.attach_truck(index, spec)?;
        }
        identity.update(
            &serde_json::to_vec(&(
                docks.iter().map(|d| d.as_deref()).collect::<Vec<_>>(),
                trucks,
            ))
            .map_err(|e| e.to_string())?,
        );
        self.config_crc = identity.value();
        self.hub = std::cell::RefCell::new(hub);
        self.supply_enabled = true;
        self.retained.truck_specs = trucks.into();
        self.retained.dock_specs = docks.to_vec().into();
        Ok(())
    }
    /// The dock state of a DockUpdate-bearing object (position and yaw as placed).
    fn make_dock(&self, index: usize, spec: &Arc<DockSpec>) -> Result<(u32, Dock), String> {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let handle = o
            .handles
            .iter()
            .copied()
            .find(|&h| {
                matches!(o.modules[self.module_refs[h].slot],
                    ModuleData::Dock { dock, .. } if dock == spec.kind)
            })
            .ok_or("dock template without its dock update module")?;
        let angle = self.partition.as_ref().unwrap().entry(id).unwrap().angle;
        Ok((
            id,
            Dock::new(spec.clone(), o.position, angle, o.actor.player, handle),
        ))
    }
    /// A supply center built during play: its dock exists from creation; it joins the
    /// player's supply managers only when construction completes (`onBuildComplete`).
    pub(super) fn attach_dock(&mut self, index: usize) -> Result<(), String> {
        let template = self.objects[index].as_ref().unwrap().template;
        let Some(spec) = self.retained.dock_specs.get(template).cloned().flatten() else {
            return Ok(());
        };
        let (id, dock) = self.make_dock(index, &spec)?;
        self.hub.get_mut().docks.insert(id, dock);
        Ok(())
    }
    /// SupplyCenterCreate::onBuildComplete.
    pub(super) fn supply_build_complete(&mut self, id: u32) {
        let hub = self.hub.get_mut();
        if hub
            .docks
            .get(&id)
            .is_some_and(|d| d.spec.kind == crate::supply::DockKind::Center)
        {
            hub.centers.push(id);
        }
    }
    /// SupplyTruckAIUpdate's carried state and its quietly initialized machine.
    pub(super) fn attach_truck(&mut self, index: usize, spec: TruckSpec) -> Result<(), String> {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if self.objects[index].as_ref().unwrap().ai.is_none() {
            return Err("supply truck template without an AI module".into());
        }
        let mut module = self.objects[index].as_mut().unwrap().ai.take().unwrap();
        module.set_truck(crate::supply::Truck::new(spec));
        let mut rng = self.random.logic.clone();
        module.init_truck(&View(self), id, &mut rng);
        self.random.logic = rng;
        self.objects[index].as_mut().unwrap().ai = Some(module);
        Ok(())
    }
    pub fn supply_enabled(&self) -> bool {
        self.supply_enabled
    }
    /// Boxes stored in a warehouse, for scenario expectations.
    pub fn warehouse_boxes(&self, id: u32) -> Option<i32> {
        self.hub.borrow().docks.get(&id).map(|d| d.boxes)
    }
    /// A warehouse's StartingBoxes and m_boxesStored, which
    /// `updateDrawableSupplyStatus` hands its W3DSupplyDraw.
    pub fn warehouse_supply(&self, id: u32) -> Option<(i32, i32)> {
        let hub = self.hub.borrow();
        let dock = hub.docks.get(&id)?;
        (dock.spec.kind == crate::supply::DockKind::Warehouse)
            .then_some((dock.spec.starting_boxes, dock.boxes))
    }
    /// Remaining cash in a supply warehouse, using GameData ValuePerSupplyBox.
    /// Supply centers are delivery points and have no remaining-supply value.
    pub fn warehouse_cash(&self, id: u32) -> Option<u64> {
        let hub = self.hub.borrow();
        let dock = hub.docks.get(&id)?;
        (dock.spec.kind == crate::supply::DockKind::Warehouse)
            .then(|| dock.boxes.max(0) as u64 * u64::from(hub.box_value))
    }
    /// `DockUpdate::update` of a supply source: its active docker, when a Worker
    /// (DOZER and HARVESTER) at DOCKING_BEGINNING, has its drawable's MOVING cleared.
    pub fn dock_clears_moving(&self, id: u32) -> bool {
        let Some(o) = self.object(id) else {
            return false;
        };
        let t = &self.templates[o.template];
        if !t.is_kind_of("DOZER") || !t.is_kind_of("HARVESTER") {
            return false;
        }
        let hub = self.hub.borrow();
        hub.stages.get(&id) == Some(&crate::supply::DockStage::Beginning)
            && hub.docks.iter().any(|(&dock, d)| {
                d.is_clear_to_enter(id)
                    && self
                        .object(dock)
                        .is_some_and(|w| self.templates[w.template].is_kind_of("SUPPLY_SOURCE"))
            })
    }
    /// The logic-set model conditions without a dedicated client input: DockUpdate's
    /// DOCKING_* stages, updateDrawableSupplyStatus's CARRYING, AIAttackState's
    /// ATTACKING, AIInternalMoveToState's CLIMBING and the flung corpse's EXPLODED_*.
    pub fn model_flags(&self, id: u32) -> Vec<&str> {
        let mut flags = vec![];
        let hub = self.hub.borrow();
        if let Some(stage) = hub.stages.get(&id) {
            flags.extend(stage.flags());
        }
        let carrying = match hub.docks.get(&id) {
            Some(d) => d.spec.kind == crate::supply::DockKind::Warehouse && d.boxes > 0,
            None => self.truck_boxes(id).is_some_and(|b| b > 0),
        };
        drop(hub);
        if carrying {
            flags.push("CARRYING");
        }
        let Some(o) = self.object(id) else {
            return flags;
        };
        if o.conditions.attacking {
            flags.push("ATTACKING");
        }
        if o.ai.as_ref().is_some_and(Ai::turret_rotating) {
            flags.push("TURRET_ROTATE");
        }
        // TechBuildingBehavior::update: owned by a playable side.
        // A neutral or civilian map side without a playable record is not.
        let playable = if o.actor.player < MAP_PLAYER_BASE {
            self.playable_side(o.actor.player)
        } else {
            self.players
                .as_ref()
                .and_then(|r| r.player(o.actor.player))
                .is_some_and(|p| p.playable)
        };
        if playable
            && o.modules
                .iter()
                .any(|m| matches!(m, ModuleData::TechBuilding { .. }))
        {
            flags.push("CAPTURED");
        }
        // SalvageCrateCollide's armor model conditions, set with the armor set flags.
        for flag in Self::salvage_armor_flags(o) {
            flags.push(flag);
        }
        // WaveGuideUpdate::doDamage's MODELCONDITION_FLOODED on a wet victim.
        if o.wet {
            flags.push("FLOODED");
        }
        flags.extend(Self::continuous_fire_flag(o));
        flags.extend(super::deploy::flag(o.deploy.0));
        // SlavedUpdate's repair arm.
        flags.extend(Self::slave_arm_flag(o));
        // AIInternalMoveToState: a climber backing down shows RAPPELLING instead.
        if o.ai()
            .and_then(|ai| ai.motion())
            .is_some_and(|m| m.snapshot().climbing)
        {
            let backing = self
                .locomotors
                .get(&id)
                .is_some_and(|l| l.moving_backwards());
            flags.push(if backing { "RAPPELLING" } else { "CLIMBING" });
        }
        match o.conditions.exploded {
            Some(false) => flags.push("EXPLODED_FLAILING"),
            Some(true) => flags.push("EXPLODED_BOUNCING"),
            None => {}
        }
        flags.extend(o.upgrade_conditions.iter().map(String::as_str));
        if let Some(done) = o.radar_extend {
            flags.push(if self.tick > done {
                "RADAR_UPGRADED"
            } else {
                "RADAR_EXTENDING"
            });
        }
        if let Some(flag) = self.launcher_door(id).and_then(launcher::Door::flag) {
            flags.push(flag);
        }
        if o.conditions.launch_door_open {
            flags.push("DOOR_1_OPENING");
        }
        if o.conditions.dock_moving {
            flags.push("MOVING");
        }
        flags.extend(Self::tensile_flags(o));
        // FlightDeckBehavior's catapult ramps.
        flags.extend(self.deck_flags(id));
        if let Some(flag) = o
            .checkpoint
            .as_ref()
            .and_then(super::checkpoint::Checkpoint::flag)
        {
            flags.push(flag);
        }
        if let Some(turn) = o.steering.anim {
            flags.push(turn.flag());
        }
        if o.enemy_near.is_some_and(|e| e.near) {
            flags.push("ENEMYNEAR");
        }
        if self.missile(id).is_some_and(|m| m.jammed) {
            flags.push("JAMMED");
        }
        flags
    }
    /// Boxes a supply truck carries.
    pub fn truck_boxes(&self, id: u32) -> Option<i32> {
        self.object(id)?.ai.as_ref()?.truck().map(|t| t.boxes)
    }
    /// `WorkerAIUpdate::newTask` and `exitingSupplyTruckState`: a dozer task forgets the
    /// favorite dock and pulls a gathering Worker back into AS_DOZER.
    pub(super) fn exit_supply_truck_state(&mut self, id: u32) {
        let Some(index) = self.index(id) else {
            return;
        };
        let Some(truck) = self.objects[index]
            .as_mut()
            .and_then(|o| o.ai.as_mut())
            .and_then(Ai::truck_mut)
            .filter(|t| t.spec.worker)
        else {
            return;
        };
        truck.preferred_dock = crate::supply::NONE;
        truck.force_wanting = false;
        if std::mem::take(&mut truck.acting_as_truck) {
            self.build_idle(id);
        }
    }
    /// DockUpdate::update, run every frame by the dock's update module.
    pub(super) fn update_dock(&mut self, id: u32) -> u32 {
        let railed = self
            .hub
            .get_mut()
            .docks
            .get(&id)
            .is_some_and(|d| d.spec.kind == crate::supply::DockKind::Railed);
        if railed {
            self.update_railed_dock(id);
        } else if let Some(dock) = self.hub.get_mut().docks.get_mut(&id) {
            dock.update();
        }
        SLEEP_NONE
    }
    pub(super) fn is_dock_module(&self, object: u32, handle: Handle) -> bool {
        self.supply_enabled
            && self
                .hub
                .borrow()
                .docks
                .get(&object)
                .is_some_and(|d| d.handle == handle)
    }
    /// Money and destruction requested by supply code during an AI callback.
    pub(super) fn apply_supply_effects(&mut self, effects: &mut ai::Effects) {
        if let Some((_, docker, angle)) = effects.railed_docking.take() {
            self.railed_take_docker(docker, angle);
        }
        for (player, amount) in effects.deposits.drain(..) {
            if let Some(p) = self
                .construction
                .as_mut()
                .and_then(|c| c.report.players.get_mut(&player))
            {
                // Money::deposit, then ScoreKeeper::addMoneyEarned.
                p.money = p.money.wrapping_add(amount);
                p.earned = p.earned.wrapping_add(amount);
            }
            if amount > 0 {
                self.academy_income(player);
            }
        }
        // The floating text stands on the ground under the docker.
        for (dock, at, player, amount) in effects.cash.drain(..) {
            let z = self.ground_height(at[0], at[1]);
            self.notices.push(Notice::Cash {
                object: dock,
                player,
                amount: amount as i32,
                position: [at[0], at[1], z],
                scatter: None,
                stealth: true,
                color: None,
                lose: false,
            });
        }
        for id in effects.destroy.drain(..) {
            self.queue_destroy(id);
        }
        for (center, docker, frames) in effects.stealth_grants.drain(..) {
            self.grant_temporary_stealth(center, docker, frames);
        }
        for (id, amount, source) in effects.heals.drain(..) {
            if let Some(index) = self.index(id) {
                self.heal(index, amount, source);
            }
        }
    }
    /// MSG_DOCK: the selected group docks with `target` (AIGroup::groupDock).
    pub(super) fn group_dock(&mut self, members: &[u32], target: u32) {
        if self.object(target).is_none() {
            return;
        }
        let railed_dock = self
            .hub
            .get_mut()
            .docks
            .get(&target)
            .is_some_and(|d| d.spec.kind == crate::supply::DockKind::Railed);
        for &id in members {
            let t = &self.templates[self.object(id).unwrap().template];
            let railed = railed_dock && (t.is_kind_of("VEHICLE") || t.is_kind_of("INFANTRY"));
            self.command(
                id,
                CommandSource::Player,
                |ai, view, rng, effects, data, ctx| {
                    let ModuleData::AiUpdate {
                        forbid_player_commands,
                        ..
                    } = *data
                    else {
                        unreachable!()
                    };
                    // ActionManager::canDockAt: a supply truck, or a vehicle or
                    // infantry at a railed transport.
                    if ai.truck().is_none() && !railed {
                        return false;
                    }
                    let allowed = !forbid_player_commands;
                    allowed
                        && ai.dock_command(
                            view,
                            id,
                            rng,
                            effects,
                            ctx,
                            target,
                            CommandSource::Player,
                        )
                },
            );
        }
    }
    /// `ActionManager::canGetRepairedAt`: a damaged ground vehicle at a REPAIR_PAD, or a
    /// damaged airborne aircraft at an FS_AIRFIELD, in sight of a human player
    /// (MSG_GET_REPAIRED is CMD_FROM_PLAYER).
    pub fn can_get_repaired_at(&self, id: u32, depot: u32) -> bool {
        let (Some(o), Some(d)) = (self.object(id), self.object(depot)) else {
            return false;
        };
        if self.shrouded_for_action(id, depot, CommandSource::Player) {
            return false;
        }
        let (ot, dt) = (&self.templates[o.template], &self.templates[d.template]);
        self.allied(o, d)
            && !Self::effectively_dead(o)
            && o.ai.is_some()
            && !ot.is_kind_of("IMMOBILE")
            && !o.held
            && !self.under_construction(id)
            && !self.under_construction(depot)
            && !d.sold
            && ot.is_kind_of("VEHICLE")
            && if ot.is_kind_of("AIRCRAFT") {
                self.height_above_terrain(o) > 0.0 && dt.is_kind_of("FS_AIRFIELD")
            } else {
                dt.is_kind_of("REPAIR_PAD")
            }
            && o.actor.health != o.max_health
    }
    /// MSG_GET_REPAIRED: `AIGroup::groupGetRepaired`; `privateGetRepaired` docks each
    /// member that can be repaired there.
    pub(super) fn group_get_repaired(&mut self, members: &[u32], depot: u32) {
        for &id in members {
            // JetAIUpdate: aiDoCommand's gate, then privateGetRepaired lands it.
            if self.object(id).is_some_and(|o| o.jet.is_some()) {
                self.jet_land_command(id, depot, true);
                continue;
            }
            if !self.can_get_repaired_at(id, depot) {
                continue;
            }
            if self
                .object(id)
                .unwrap()
                .ai
                .as_ref()
                .is_some_and(|a| a.is_chinook())
            {
                self.command(
                    id,
                    CommandSource::Player,
                    |ai, view, rng, effects, _, ctx| {
                        ai.chinook_get_repaired_command(
                            view,
                            id,
                            rng,
                            effects,
                            ctx,
                            depot,
                            CommandSource::Player,
                        )
                    },
                );
                continue;
            }
            // Any other aircraft docks like a vehicle; an airfield has no DockUpdate, so
            // AIDockState::onEnter fails and it goes idle.
            self.command(
                id,
                CommandSource::Player,
                |ai, view, rng, effects, _, ctx| {
                    ai.dock_command(view, id, rng, effects, ctx, depot, CommandSource::Player)
                },
            );
        }
    }
    pub(super) fn object_facts(&self, id: u32) -> Option<ai::Facts> {
        let o = self.object(id)?;
        let radius = self.partition.as_ref()?.entry(id).map_or(0.0, |e| {
            let g = e.geometry;
            if g.shape == crate::partition::Shape::Box {
                (g.major * g.major + g.minor * g.minor).sqrt()
            } else {
                g.major
            }
        });
        Some(ai::Facts {
            position: o.position,
            player: o.actor.player,
            dead: World::effectively_dead(o),
            constructing: self.under_construction_site(id),
            bounding_radius: radius,
            health: o.actor.health,
            max_health: o.max_health,
        })
    }
    /// Player::findClosestByKindOf over the querying object's player.
    pub(super) fn closest_of_kind(&self, id: u32, kind: &str) -> Option<u32> {
        let me = self.object(id)?;
        let mut best = None;
        let mut best_distance = f32::MAX;
        for o in self.objects() {
            if o.actor.player != me.actor.player || !self.templates[o.template].is_kind_of(kind) {
                continue;
            }
            let (dx, dy) = (
                o.position[0] - me.position[0],
                o.position[1] - me.position[1],
            );
            let distance = dx * dx + dy * dy;
            if distance < best_distance {
                best = Some(o.actor.id);
                best_distance = distance;
            }
        }
        best
    }
    /// PartitionManager::findPositionAround / tryPosition for a small ground probe.
    pub(super) fn find_position_around(
        &self,
        center: [f32; 3],
        options: &FindOptions,
        rng: &mut rgenerals_compat::random::Random,
        finder: &Pathfinder,
    ) -> Option<[f32; 3]> {
        self.find_position_around_with_start(
            center,
            options,
            finder,
            rng.real(0.0, 2.0 * std::f32::consts::PI),
        )
    }
    pub(super) fn find_position_around_with_start(
        &self,
        center: [f32; 3],
        options: &FindOptions,
        finder: &Pathfinder,
        start: f32,
    ) -> Option<[f32; 3]> {
        let terrain = self.terrain.as_ref()?;
        let extent = terrain.info().maximum_pathfind_extent;
        // A goal off the map is a scripted setup: use the center.
        if center[0] < extent.lo[0]
            || center[1] < extent.lo[1]
            || center[0] > extent.hi[0]
            || center[1] > extent.hi[1]
        {
            return Some(center);
        }
        use std::f32::consts::PI;
        let two_pi = 2.0 * PI;
        let source = self
            .object(options.source_to_path)
            .and_then(|_| self.index(options.source_to_path))
            .and_then(|i| self.mover(i));
        let source_position = self.object(options.source_to_path).map(|o| o.position);
        let mut dist = options.min_radius;
        while dist <= options.max_radius {
            let spacing = if dist == options.min_radius {
                two_pi
            } else {
                (5.0 / (dist + 1.0)) * (two_pi / 6.0)
            };
            let samples = ((two_pi / spacing) / 2.0).ceil() as i32;
            for i in 0..samples {
                for side in [1.0_f32, -1.0] {
                    if i == 0 && side < 0.0 {
                        continue;
                    }
                    let angle = if side > 0.0 {
                        start + spacing * i as f32
                    } else {
                        start - spacing * i as f32
                    };
                    let (x, y) = (
                        dist * rgenerals_compat::numeric::cos(angle) + center[0],
                        dist * rgenerals_compat::numeric::sin(angle) + center[1],
                    );
                    let Ok(s) = terrain.sample(x, y) else {
                        continue;
                    };
                    let pos = [x, y, s.height];
                    if (pos[2] - center[2]).abs() > options.max_z_delta || s.cliff {
                        continue;
                    }
                    let cell =
                        finder.cell_kind((x / 10.0).floor() as i32, (y / 10.0).floor() as i32);
                    if cell.is_none_or(|(k, _)| {
                        matches!(
                            k,
                            crate::pathfinding::CELL_IMPASSABLE | crate::pathfinding::CELL_WATER
                        ) || (options.clear_cells_only && k != crate::pathfinding::CELL_CLEAR)
                    }) {
                        continue;
                    }
                    let probe = Geometry {
                        shape: Shape::Sphere,
                        small: true,
                        major: 5.0,
                        minor: 5.0,
                    };
                    let me = self.object(options.ally_units_of);
                    if self.objects().any(|o| {
                        o.actor.id != options.ignore
                            && o.actor.id != options.source_to_path
                            && !me.is_some_and(|me| {
                                !self.player_enemies(me.actor.player, o.actor.player)
                                    && ["INFANTRY", "VEHICLE"]
                                        .iter()
                                        .any(|k| self.templates[o.template].is_kind_of(k))
                            })
                            && self.build_collision(pos, probe, 5.0, angle, o)
                    }) {
                        continue;
                    }
                    if let (Some(m), Some(from)) = (source, source_position)
                        && !finder.quick_does_path_exist(m.surfaces, from, pos)
                    {
                        continue;
                    }
                    return Some(pos);
                }
            }
            dist += 5.0;
        }
        None
    }
    /// The SupplyWarehouseCripplingBehavior module slots of an object.
    fn warehouse_crippling(&self, index: usize) -> Vec<(usize, u32)> {
        self.objects[index]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .enumerate()
            .filter_map(|(slot, m)| match m {
                ModuleData::WarehouseCrippling { suppression, .. } => Some((slot, *suppression)),
                _ => None,
            })
            .collect()
    }
    /// `SupplyWarehouseCripplingBehavior::onDamage`: any hit holds off the self-heal
    /// for SelfHealSupression, sleeping until then.
    pub(super) fn warehouse_crippling_on_damage(&mut self, index: usize) {
        for (slot, suppression) in self.warehouse_crippling(index) {
            if let Some(h) = self.module_handle(index, slot) {
                self.scheduler.set_wake_delay(h, self.tick, suppression);
            }
        }
    }
    /// `SupplyWarehouseCripplingBehavior::update`: heal SelfHealAmount, again every
    /// SelfHealDelay until whole.
    pub(super) fn update_warehouse_crippling(&mut self, index: usize, slot: usize) -> u32 {
        let ModuleData::WarehouseCrippling { delay, amount, .. } =
            self.objects[index].as_ref().unwrap().modules[slot]
        else {
            unreachable!()
        };
        self.heal(index, amount, 0);
        let o = self.objects[index].as_ref().unwrap();
        if o.actor.health == o.max_health {
            return SLEEP_FOREVER;
        }
        delay.min(SLEEP_FOREVER)
    }
    /// `onBodyDamageStateChange`: entering BODY_REALLYDAMAGED cripples the dock
    /// (`startCrippledEffects`), leaving it restores it. Crippling kills a docker
    /// inside unless it uses an airborne locomotor; one still between approach and
    /// enter goes idle and wants to dock again (SupplyWarehouseDockUpdate).
    pub(super) fn warehouse_crippling_state_changed(
        &mut self,
        index: usize,
        old: body::BodyDamage,
        new: body::BodyDamage,
    ) {
        use body::BodyDamage::ReallyDamaged;
        if self.warehouse_crippling(index).is_empty()
            || (new != ReallyDamaged && old != ReallyDamaged)
        {
            return;
        }
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let crippled = new == ReallyDamaged;
        let victim = self
            .hub
            .borrow_mut()
            .docks
            .get_mut(&id)
            .and_then(|d| d.set_crippled(crippled));
        let Some((victim, inside)) = victim.filter(|_| crippled) else {
            return;
        };
        let Some(v) = self.index(victim) else {
            return;
        };
        if inside {
            let airborne = self
                .mover(v)
                .is_some_and(|m| m.surfaces & crate::pathfinding::LOCOMOTORSURFACE_AIR != 0);
            if !airborne {
                self.kill_object(victim);
            }
        } else if self.objects[v]
            .as_ref()
            .unwrap()
            .ai
            .as_ref()
            .and_then(Ai::truck)
            .is_some()
        {
            self.idle_object(victim);
            if let Some(truck) = self.objects[v]
                .as_mut()
                .unwrap()
                .ai
                .as_mut()
                .and_then(Ai::truck_mut)
            {
                truck.force_wanting = true;
            }
        }
    }
}
