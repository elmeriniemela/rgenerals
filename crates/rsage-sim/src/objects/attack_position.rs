//! Ground-position attacks: MSG_DO_FORCE_ATTACK_GROUND -> groupAttackPosition ->
//! privateAttackPosition -> AI_ATTACK_POSITION. See docs/ATTACK.md.
use super::*;

impl World {
    /// WeaponSet::chooseBestWeaponForTarget(NULL): respect a lock, else primary.
    pub(super) fn choose_position_weapon(&self, id: u32) -> Option<usize> {
        let o = self.object(id)?;
        let slot = o.weapon_lock.map_or(0, |(slot, _)| slot);
        o.weapons(&self.templates)?.slot(slot)?;
        o.current_slot.set(slot);
        Some(slot)
    }

    pub(super) fn position_in_range(&self, id: u32, position: [f32; 3]) -> bool {
        let Some(o) = self.object(id) else {
            return false;
        };
        let Some(range) = self.current_range(o) else {
            return false;
        };
        let (squared, _) =
            geometry::boundary_distance(o.position, position, range.bounding_circle_radius, 0.0);
        geometry::within_range(
            squared,
            range.attack_range * self.range_bonus(id),
            range.minimum_range,
        )
    }

    pub(super) fn position_attack_target(
        &self,
        id: u32,
        position: [f32; 3],
    ) -> Option<motion::AttackTarget> {
        self.attack_target(id, 0)?;
        self.any_position_attack_target(id, position)
    }
    pub(super) fn any_position_attack_target(
        &self,
        id: u32,
        position: [f32; 3],
    ) -> Option<motion::AttackTarget> {
        let o = self.object(id)?;
        let range = self.current_range(o)?;
        let mut target = self.any_attack_target(id, 0)?;
        target.exists = true;
        target.center = position;
        target.query.victim_pos = position;
        target.query.attack_range =
            geometry::effective_range(range.attack_range * self.range_bonus(id));
        target.query.minimum_range = geometry::effective_range(range.minimum_range);
        target.query.shooter_radius = range.bounding_circle_radius;
        target.within_range = self.position_in_range(id, position);
        target.orientation = self
            .partition
            .as_ref()?
            .entry(id)
            .map_or(o.angle, |e| e.angle);
        Some(target)
    }

    pub(super) fn position_attack_inputs(&self, id: u32, position: [f32; 3]) -> attack::Inputs {
        let o = self.object(id).unwrap();
        let mut inputs = self.attack_inputs(id, 0);
        let mobile = self.movers.get(o.template).copied().unwrap_or(false)
            && self.physics.contains_key(&id)
            && !o.held;
        let fixed = !self.movers.get(o.template).copied().unwrap_or(false);
        inputs.victim_alive = mobile || fixed || self.position_in_range(id, position);
        // A held rider, out of the partition, turns its stored orientation.
        if (mobile || o.held) && self.locomotors.contains_key(&id) {
            let yaw = self
                .partition
                .as_ref()
                .unwrap()
                .entry(id)
                .map_or(o.angle, |e| e.angle);
            inputs.relative_angle = relative_angle_2d(
                position[0] - o.position[0],
                position[1] - o.position[1],
                yaw,
            );
            inputs.aim_delta = o
                .weapons(&self.templates)
                .and_then(|d| d.slot(o.current_slot.get()))
                .map_or(0.0, |w| w.aim_delta);
            inputs.orientation = Some(yaw);
        }
        inputs
    }

    pub(super) fn position_turret_inputs(
        &self,
        id: u32,
        position: [f32; 3],
    ) -> Option<crate::turret::Inputs> {
        let o = self.object(id)?;
        let yaw = self
            .partition
            .as_ref()?
            .entry(id)
            .map_or(o.angle, |e| e.angle);
        let dx = position[0] - o.position[0];
        let dy = position[1] - o.position[1];
        let half_height = self.attack_geometry.get(o.template).map_or(0.0, |g| g.0) / 2.0;
        Some(crate::turret::Inputs {
            relative_angle: relative_angle_2d(dx, dy, yaw),
            victim_alive: true,
            in_range: self.position_in_range(id, position),
            preventing_aim: o.aim.preventing_aim,
            weapon_ready: self.tick >= Self::ready_at(o) && !Self::packed(o),
            pre_attack: self.tick < o.pre_attack_finished(),
            pitch_vector: [dx, dy, position[2] - o.position[2] - half_height],
            ground_target: true,
            attack_range: self.current_range(o)?.attack_range * self.range_bonus(id),
            slot: o.current_slot.get(),
        })
    }

    /// The player's aiAttackObject / aiForceAttackObject for one object.
    pub(super) fn attack_object_order(&mut self, id: u32, target: u32, forced: bool) {
        self.attack_object_from(id, target, forced, CommandSource::Player);
    }
    /// ChinookAIUpdate::privateAttackObject, privateForceAttackObject and
    /// privateAttackPosition: a Chinook without KINDOF_CAN_ATTACK ignores the order
    /// (`Err`); a player or script order first goes to each infantry rider allowed to
    /// fire. TransportAIUpdate's versions pass a player or script order to every
    /// rider with an AI when its contain lets passengers fire, except a disabled
    /// portable structure. Any other object passes with no riders to order.
    pub(super) fn chinook_attack_riders(
        &self,
        id: u32,
        source: CommandSource,
    ) -> Result<Vec<u32>, ()> {
        let Some(o) = self.object(id) else {
            return Ok(vec![]);
        };
        if self.transport_ai(o) {
            if !matches!(source, CommandSource::Player | CommandSource::Script)
                || !self.contain_allows_fire(id)
            {
                return Ok(vec![]);
            }
            let now = self.tick;
            return Ok(self
                .riders(id)
                .into_iter()
                .filter(|&r| {
                    self.object(r).is_some_and(|r| {
                        let d = r.disabled_types(now);
                        let disabled = d.hacked || d.emp || d.subdued || d.paralyzed;
                        r.ai.is_some()
                            && !(self.templates[r.template].is_kind_of("PORTABLE_STRUCTURE")
                                && disabled)
                    })
                })
                .collect());
        }
        if !o.ai.as_ref().is_some_and(Ai::is_chinook) {
            return Ok(vec![]);
        }
        if !self.templates[o.template].is_kind_of("CAN_ATTACK") {
            return Err(());
        }
        if !matches!(source, CommandSource::Player | CommandSource::Script) {
            return Ok(vec![]);
        }
        Ok(self
            .riders(id)
            .into_iter()
            .filter(|&r| {
                self.passenger_may_fire(r)
                    && self
                        .object(r)
                        .is_some_and(|o| self.templates[o.template].is_kind_of("INFANTRY"))
            })
            .collect())
    }
    /// The object's AI module is a TransportAIUpdate.
    fn transport_ai(&self, o: &Object) -> bool {
        o.modules.iter().any(|m| {
            matches!(
                m,
                ModuleData::AiUpdate {
                    transport: true,
                    ..
                }
            )
        })
    }
    /// The container's `isPassengerAllowedToFire()` without a passenger: an Overlord
    /// never while contained, a transport riding an Overlord or Helix asks its
    /// carrier, otherwise PassengersAllowedToFire or its upgrade, and then any
    /// container holding it must allow it too (OpenContain).
    fn contain_allows_fire(&self, id: u32) -> bool {
        let Some(c) = self.object(id) else {
            return false;
        };
        let Some(data) = Self::transport_data_of(c) else {
            return false;
        };
        if data.overlord.is_some() && c.contained_by.is_some() {
            return false;
        }
        if !data.helix
            && data.overlord.is_none()
            && let Some(carrier) = c.contained_by
            && self
                .object(carrier)
                .and_then(Self::transport_data_of)
                .is_some_and(|d| d.overlord.is_some() || d.helix)
        {
            return self.contain_allows_fire(carrier);
        }
        (data.passengers_fire || c.passengers_fire_upgrade)
            && c.contained_by
                .is_none_or(|carrier| self.contain_allows_fire(carrier))
    }
    /// ChinookAIUpdate::update every tenth frame: the passengers of a Chinook whose
    /// passengers may fire, attacking nothing, take on its victim (999 shots,
    /// CMD_FROM_AI).
    pub(super) fn chinook_share_victim(&mut self, index: usize) {
        if self.tick % 10 != 1 {
            return;
        }
        let o = self.objects[index].as_ref().unwrap();
        let Some(victim) =
            o.ai.as_ref()
                .filter(|a| a.is_chinook())
                .and_then(Ai::current_victim)
        else {
            return;
        };
        let allowed = o.contained_by.is_none()
            && (o.passengers_fire_upgrade
                || self
                    .transport_data(index)
                    .is_some_and(|d| d.passengers_fire));
        if !allowed || self.object(victim).is_none() {
            return;
        }
        for rider in self.riders(o.actor.id) {
            let idle = self
                .object(rider)
                .and_then(|r| r.ai.as_ref())
                .is_some_and(|a| a.current_victim().is_none());
            if idle {
                self.attack_object_from(rider, victim, false, CommandSource::Ai);
                self.set_max_shots_for_group(&[rider], 999);
            }
        }
    }
    /// aiAttackObject / aiForceAttackObject without a shot limit from `source`.
    pub(super) fn attack_object_from(
        &mut self,
        id: u32,
        target: u32,
        forced: bool,
        source: CommandSource,
    ) {
        let Ok(riders) = self.chinook_attack_riders(id, source) else {
            return;
        };
        for rider in riders {
            self.attack_object_from(rider, target, forced, source);
        }
        self.command(id, source, |ai, view, rng, effects, data, ctx| {
            let ModuleData::AiUpdate {
                forbid_player_commands,
                ..
            } = *data
            else {
                unreachable!()
            };
            ai.attack_object(
                view,
                id,
                rng,
                effects,
                ctx,
                target,
                forced,
                forbid_player_commands,
                source,
            )
        });
    }
    /// AIGroup::groupAttackObjectPrivate without a shot limit: members sorted near to
    /// far from the victim (stable merge sort). A container whose passengers may fire
    /// first orders each rider able to attack the victim (ATTACKRESULT_POSSIBLE or
    /// _AFTER_MOVING), a hive orders its slaves, then the member attacks.
    pub(super) fn group_attack_object(
        &mut self,
        members: &[u32],
        target: u32,
        forced: bool,
        source: CommandSource,
    ) {
        let Some(victim) = self.object(target).map(|o| o.position) else {
            return;
        };
        let mut ordered: Vec<(f32, u32)> = members
            .iter()
            .filter_map(|&id| self.object(id))
            .map(|o| {
                let (dx, dy) = (o.position[0] - victim[0], o.position[1] - victim[1]);
                (dx * dx + dy * dy, o.actor.id)
            })
            .collect();
        ordered.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, id) in ordered {
            for rider in self.riders(id) {
                let able = self.passenger_may_fire(rider)
                    && match (self.object(rider), self.object(target)) {
                        (Some(r), Some(v)) => self.able_to_attack(r, v, forced, source).possible(),
                        _ => false,
                    };
                if able {
                    self.attack_object_from(rider, target, forced, source);
                }
            }
            self.order_slaves(id, mob::SlaveOrder::Attack(target), source);
            if id == target
                || self.jet_gate(id, source, JetCommand::Attack(target))
                || self.hack_gate(id, source, JetCommand::Attack(target))
            {
                continue;
            }
            self.attack_object_from(id, target, forced, source);
        }
    }

    /// `setGoalPositionClipped` for a CMD_FROM_PLAYER goal: half a partition cell
    /// inside the map extent; an airborne aircraft stays its locomotor's preferred
    /// height away from the edges.
    pub(super) fn clip_goal_position(&self, id: u32, position: [f32; 3]) -> [f32; 3] {
        let (Some(o), Some(t)) = (self.object(id), &self.terrain) else {
            return position;
        };
        let e = t.info().extent;
        let mut margin = self.partition_cell_size * 0.5;
        if self.templates[o.template].is_kind_of("AIRCRAFT")
            && o.airborne_target
            && let Some(loco) = self.locomotors.get(&id)
        {
            margin = margin.max(
                loco.definition()
                    .air
                    .as_ref()
                    .map_or(0.0, |a| a.preferred_height),
            );
        }
        let mut goal = position;
        for (axis, coordinate) in goal[..2].iter_mut().enumerate() {
            *coordinate = coordinate.clamp(e.lo[axis] + margin, e.hi[axis] - margin);
        }
        goal
    }
    /// privateGuardPosition's clip for a player's guard point: outside the map
    /// extent, `findClosestEdgePoint`.
    pub(super) fn guard_point_on_map(&self, position: [f32; 3]) -> [f32; 3] {
        let Some(t) = &self.terrain else {
            return position;
        };
        let e = t.info().extent;
        let inside = (0..2).all(|i| e.lo[i] < position[i] && position[i] < e.hi[i]);
        if inside {
            position
        } else {
            self.closest_edge_point(position)
        }
    }
    /// aiAttackPosition with at most `max_shots` shots: privateAttackPosition sends a
    /// weapon with a ContinueAttackRange after the closest object it may attack
    /// near the position, or limits it to one shot there.
    pub(super) fn attack_position_order(
        &mut self,
        id: u32,
        position: [f32; 3],
        source: CommandSource,
        max_shots: i32,
    ) {
        if self.object(id).is_none() {
            return;
        }
        let Ok(riders) = self.chinook_attack_riders(id, source) else {
            return;
        };
        for rider in riders {
            self.attack_position_order(rider, position, source, max_shots);
        }
        let max_shots = match self.attack_position_victim(id, position, source) {
            Some(Some(victim)) => {
                self.attack_object_from(id, victim, false, source);
                if max_shots != ai::NO_MAX_SHOTS_LIMIT {
                    self.set_max_shots_for_group(&[id], max_shots);
                }
                return;
            }
            Some(None) => 1,
            None => max_shots,
        };
        let position = self.contact_attack_spot(id, position);
        let goal = match source {
            CommandSource::Player => self.clip_goal_position(id, position),
            _ => position,
        };
        self.command(id, source, |ai, view, rng, effects, data, ctx| {
            let ModuleData::AiUpdate {
                forbid_player_commands,
                ..
            } = *data
            else {
                unreachable!()
            };
            ai.attack_position(
                view,
                id,
                rng,
                effects,
                ctx,
                goal,
                forbid_player_commands,
                source,
            )
        });
        if max_shots != ai::NO_MAX_SHOTS_LIMIT {
            self.set_max_shots_for_group(&[id], max_shots);
        }
    }

    /// privateAttackPosition: a contact weapon (attack range under a cell) that has no
    /// quick path to the position attacks a spot within 100 it can reach instead
    /// (`findPositionAround` for the attacker), so a mine-clearing dozer does not drive
    /// through a building to its center point.
    fn contact_attack_spot(&mut self, id: u32, position: [f32; 3]) -> [f32; 3] {
        let Some(index) = self.index(id) else {
            return position;
        };
        let o = self.objects[index].as_ref().unwrap();
        let contact = self
            .current_range(o)
            .is_some_and(|r| r.attack_range < crate::pathfinding::CELL_SIZE);
        let from = o.position;
        let (Some(mover), Some(finder)) = (self.mover(index), self.pathfinder.as_ref()) else {
            return position;
        };
        if !contact || finder.quick_does_path_exist(mover.surfaces, from, position) {
            return position;
        }
        let options = crate::supply::FindOptions {
            min_radius: 0.0,
            max_radius: 100.0,
            ignore: 0,
            source_to_path: id,
            max_z_delta: 1e10,
            ally_units_of: 0,
            clear_cells_only: false,
        };
        let mut rng = self.random.logic.clone();
        let spot = self.find_position_around(position, &options, &mut rng, finder);
        self.random.logic = rng;
        spot.unwrap_or(position)
    }
    /// AIGroup::groupAttackPosition: forward to firing passengers before the
    /// container. aiDoCommand handles runway takeoff and Hacker packing. Without a
    /// position each member attacks its own location (MSG_DO_WEAPON).
    pub(super) fn group_attack_position(
        &mut self,
        members: &[u32],
        position: Option<[f32; 3]>,
        source: CommandSource,
        max_shots: i32,
    ) {
        for &id in members {
            let Some(o) = self.object(id) else { continue };
            let position = position.unwrap_or(o.position);
            if o.held || self.under_construction_site(id) {
                continue;
            }
            for rider in self.riders(id) {
                if self.passenger_can_attack_position(rider, position) {
                    self.attack_position_order(rider, position, source, max_shots);
                }
            }
            self.order_slaves(id, mob::SlaveOrder::AttackPosition(position), source);
            if self.jet_gate(id, source, JetCommand::AttackPosition(position))
                || self.hack_gate(id, source, JetCommand::AttackPosition(position))
            {
                continue;
            }
            self.attack_position_order(id, position, source, max_shots);
        }
    }
}
