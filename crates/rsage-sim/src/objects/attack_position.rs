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
                ai.attack_object(
                    view,
                    id,
                    rng,
                    effects,
                    ctx,
                    target,
                    forced,
                    forbid_player_commands,
                    CommandSource::Player,
                )
            },
        );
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
    pub(super) fn attack_position_order(
        &mut self,
        id: u32,
        position: [f32; 3],
        source: CommandSource,
    ) {
        if self.object(id).is_none() {
            return;
        }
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
    }

    /// AIGroup::groupAttackPosition: forward to firing passengers before the
    /// container. aiDoCommand handles runway takeoff and Hacker packing.
    pub(super) fn group_attack_position(
        &mut self,
        members: &[u32],
        position: [f32; 3],
        source: CommandSource,
    ) {
        for &id in members {
            let Some(o) = self.object(id) else { continue };
            if o.held || self.under_construction_site(id) {
                continue;
            }
            for rider in self.riders(id) {
                if self.passenger_can_attack_position(rider, position) {
                    self.attack_position_order(rider, position, source);
                }
            }
            self.order_slaves(id, mob::SlaveOrder::AttackPosition(position), source);
            if self.jet_gate(id, source, JetCommand::AttackPosition(position))
                || self.hack_gate(id, source, JetCommand::AttackPosition(position))
            {
                continue;
            }
            self.attack_position_order(id, position, source);
        }
    }
}
