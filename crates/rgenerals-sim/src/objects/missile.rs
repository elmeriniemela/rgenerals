//! World integration of `MissileAIUpdate`: launch (`projectileFireAtObjectOrPosition`),
//! the per-frame missile states, the projectile's AI_MOVE_TO/AI_IDLE machine and
//! `doLocomotor`, collisions and detonation. See docs/PROJECTILE.md.
use super::projectile::Blast;
use super::*;
use crate::missile::{AiState, BIGNUM, Missile, NEVER, State};
use crate::thrust;

/// AIStates.cpp `IDLE_COUNTDOWN_DELAY` (AIIdleState::onEnter's sleep offset draw).
const IDLE_COUNTDOWN_DELAY: i32 = ai::IDLE_COUNTDOWN_DELAY as i32;

impl World {
    pub fn missile(&self, id: u32) -> Option<&Missile> {
        self.projectiles.as_ref()?.missiles.get(&id)
    }
    /// The object that launched a flying shell or missile.
    pub fn projectile_launcher(&self, id: u32) -> Option<u32> {
        let p = self.projectiles.as_ref()?;
        p.missiles
            .get(&id)
            .map(|m| m.launcher)
            .or_else(|| p.flights.get(&id).map(|f| f.launcher))
    }
    /// The projectiles that detonated with their weapon during the last step and
    /// where (handleProjectileDetonation): presentation reads them for the
    /// weapon's ProjectileDetonationFX.
    pub fn detonations(&self) -> &[(u32, [f32; 3])] {
        self.projectiles
            .as_ref()
            .map_or(&[], |p| p.detonations.as_slice())
    }
    pub(super) fn missile_mut(&mut self, id: u32) -> &mut Missile {
        self.projectiles
            .as_mut()
            .unwrap()
            .missiles
            .get_mut(&id)
            .expect("flying missile")
    }
    pub(super) fn missile_data(&self, index: usize) -> Option<crate::missile::Data> {
        self.objects[index]
            .as_ref()?
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::Missile { data, .. } => Some(data.clone()),
                _ => None,
            })
    }
    /// `Locomotor::setMaxAcceleration` / `setMaxTurnRate`.
    fn missile_limits(&mut self, id: u32, accel: f32, turn: f32) {
        if let Some(t) = self
            .locomotors
            .get_mut(&id)
            .and_then(|l| l.thrust_state_mut())
        {
            t.max_accel = accel;
            t.max_turn_rate = turn;
        }
    }
    /// `projectileLaunchAtObjectOrPosition` after `positionProjectileForLaunch`: the
    /// missile `id` sits at the launch bone with `heading` as its transform's X vector.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn missile_fire(
        &mut self,
        id: u32,
        launcher: u32,
        victim: Option<u32>,
        victim_position: [f32; 3],
        heading: [f32; 3],
        blast: Blast,
    ) {
        let now = self.tick;
        let index = self.index(id).unwrap();
        let data = self.missile_data(index).expect("missile module");
        let position = self.objects[index].as_ref().unwrap().position;
        // AIUpdateInterface's constructor chose the THRUST locomotor. A shell on an
        // inert locomotor (no speed, acceleration, braking, turn or lift) has none: only
        // its launch velocity and physics move it.
        if let Some(locomotor) =
            self.retained.missile_locomotors[self.objects[index].as_ref().unwrap().template].clone()
        {
            let locomotor = crate::locomotor::Locomotor::new(locomotor, &mut self.random.logic)
                .expect("validated missile locomotor");
            self.locomotors.insert(id, locomotor);
        }
        let mut missile = Missile::new(data.clone(), now, [0.0; 3]);
        missile.launcher = launcher;
        missile.weapon = Some(blast.weapon.clone());
        missile.damage = blast.damage;
        missile.damage_type = blast.damage_type;
        missile.death_type = blast.death_type.clone();
        missile.launcher_player = blast.player;
        missile.bonus_flags = blast.bonus_flags;
        missile.bonus_set = blast.bonus_set.clone();
        let mut initial_velocity = data.initial_velocity;
        if data.use_weapon_speed {
            let speed = blast.weapon.speed;
            initial_velocity = speed;
            missile.max_accel = speed;
            if let Some(t) = self
                .locomotors
                .get_mut(&id)
                .and_then(|l| l.thrust_state_mut())
            {
                t.max_speed = speed;
                t.max_accel = speed;
            }
        }
        let delta_z = victim_position[2] - position[2];
        let dx = victim_position[0] - position[0];
        let dy = victim_position[1] - position[1];
        let mut xy = (dx * dx + dy * dy).sqrt();
        if xy < 1.0 {
            xy = 1.0;
        }
        let z_factor = if delta_z > 0.0 { delta_z / xy } else { 0.0 };
        let mut dir = thrust::normalize(heading);
        dir[2] += 2.0 * z_factor;
        let dir = thrust::normalize(dir);
        if initial_velocity > 0.0
            && let Some((_, physics)) = self.physics.get_mut(&id)
        {
            let magnitude = physics.definition().mass * initial_velocity;
            let force = [magnitude * dir[0], magnitude * dir[1], magnitude * dir[2]];
            let (_, yaw) = thrust::oriented(heading);
            physics
                .apply_motive_force(
                    force,
                    [
                        rgenerals_compat::numeric::cos(yaw),
                        rgenerals_compat::numeric::sin(yaw),
                    ],
                    now,
                )
                .expect("bounded launch force");
        }
        let yaw = match self.locomotors.get_mut(&id) {
            Some(l) => l.set_heading(dir),
            None => thrust::oriented(dir).1,
        };
        self.set_orientation(id, yaw).expect("launch orientation");
        missile.switch_to(State::Launch, now);
        missile.tracking = false;
        self.projectiles
            .as_mut()
            .unwrap()
            .missiles
            .insert(id, missile);
        match victim.filter(|_| data.try_to_follow_target) {
            Some(v) => {
                let victim_position = self.object(v).expect("live victim").position;
                self.missile_mut(id).ai.goal_position = victim_position;
                self.missile_move_to(id, Some(v), victim_position);
                let m = self.missile_mut(id);
                m.original_target = victim_position;
                m.tracking = true;
                m.victim = Some(v);
            }
            None => {
                let mut initial = victim_position;
                if data.lock_distance > 0.0 {
                    initial[2] += crate::missile::APPROACH_HEIGHT;
                }
                let m = self.missile_mut(id);
                m.original_target = victim_position;
                m.victim = None;
                self.missile_move_to(id, None, initial);
            }
        }
        self.missile_mut(id).prev_position = self.object(id).unwrap().position;
    }
    /// `privateMoveToObject` / `privateMoveToPosition` (CMD_FROM_AI) for a missile:
    /// clear the machine, set its goal and enter AI_MOVE_TO.
    fn missile_move_to(&mut self, id: u32, goal: Option<u32>, position: [f32; 3]) {
        let m = self.missile(id).unwrap();
        if m.ai.dead {
            return;
        }
        if goal.is_none() && m.ai.state != AiState::Idle {
            // privateMoveToPosition from a busy AI: the AI_MOVE_TO state (the same
            // instance) runs as a 20-second temporary state; the machine is not cleared.
            let now = self.tick;
            let m = self.missile_mut(id);
            m.ai.goal_position = position;
            if m.ai.temporary.is_some() {
                // The previous temporary state's onExit.
                m.ai.movement_complete = true;
            }
            m.ai.temporary = Some(now + 20 * 30);
            self.missile_enter_move(id);
            return;
        }
        let m = self.missile_mut(id);
        // StateMachine::clear: the current state's onExit, then internalClear.
        if matches!(m.ai.state, AiState::MoveTo | AiState::FollowPath) {
            m.ai.movement_complete = true;
        }
        m.ai.goal_object = goal;
        // setGoalObject copies the object's position; setGoalPositionClipped clips
        // only player commands, so the AI's missile goal stays where it is.
        m.ai.goal_position = position;
        m.ai.state = AiState::MoveTo;
        self.missile_enter_move(id);
    }
    /// `AIMoveToState::onEnter` and `AIInternalMoveToState::onEnter`.
    fn missile_enter_move(&mut self, id: u32) {
        let position = self.object(id).unwrap().position;
        let goal = self.missile_goal_object(id);
        let m = self.missile(id).unwrap();
        let move_goal = match goal {
            Some((g, half)) => {
                let mut p = g;
                p[2] += half;
                if g[2] < p[2] {
                    p[2] += half;
                }
                p
            }
            None => m.ai.goal_position,
        };
        let m = self.missile_mut(id);
        m.ai.move_goal = move_goal;
        m.ai.movement_complete = false;
        // computePath -> requestPath -> computeQuickPath (flying projectiles).
        m.ai.waiting = true;
        crate::missile::quick_path(&mut m.ai.path, position, m.layer, move_goal);
        m.ai.desired_speed = crate::motion::FAST_AS_POSSIBLE;
    }
    /// The machine goal object's position and half its `getMaxHeightAbovePosition`.
    fn missile_goal_object(&self, id: u32) -> Option<([f32; 3], f32)> {
        let goal = self.missile(id)?.ai.goal_object?;
        let o = self.object(goal)?;
        let above = self.projectiles.as_ref()?.bounds[o.template].above;
        Some((o.position, above / 2.0))
    }
    /// `MissileAIUpdate::update` for the missile at `index`.
    pub(super) fn update_missile(&mut self, index: usize, emit: &mut impl FnMut(Event)) -> u32 {
        let now = self.tick;
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if self.missile(id).is_none() {
            // Never launched: the AI idles and the locomotor is absent.
            return SLEEP_NONE;
        }
        let position = self.objects[index].as_ref().unwrap().position;
        let m = self.missile_mut(id);
        if m.no_turn_left > 0.0 && m.state >= State::Ignition {
            let p = m.prev_position;
            let (dx, dy, dz) = (position[0] - p[0], position[1] - p[1], position[2] - p[2]);
            m.no_turn_left -= (dx * dx + dy * dy + dz * dz).sqrt();
            m.prev_position = position;
        }
        // Marked to divert to countermeasures: when the timer expires, chase the
        // victim's newest flare; the missile deals no damage either way.
        let m = self.missile_mut(id);
        if m.decoy_frame != 0 && m.decoy_frame <= now {
            m.decoy_frame = 0;
            m.no_damage = true;
            let flare = m
                .victim
                .filter(|&v| self.object(v).is_some())
                .and_then(|v| self.countermeasure_to_divert_to(v));
            if let Some(flare) = flare {
                let at = self.object(flare).unwrap().position;
                self.missile_mut(id).ai.goal_position = at;
                self.missile_move_to(id, Some(flare), at);
                let m = self.missile_mut(id);
                m.original_target = at;
                m.tracking = true;
                m.victim = Some(flare);
            }
        }
        if position[2] < 0.0 {
            self.queue_destroy(id);
            return SLEEP_FOREVER;
        }
        let state = self.missile(id).unwrap().state;
        match state {
            State::Prelaunch | State::Dead => self.missile_limits(id, 0.0, 0.0),
            State::Launch => {
                self.missile_limits(id, 0.0, 0.0);
                let m = self.missile_mut(id);
                if now.wrapping_sub(m.state_timestamp) >= m.data.ignition_delay {
                    m.switch_to(State::Ignition, now);
                }
                if self.missile(id).unwrap().state == State::Ignition {
                    self.missile_ignition(id);
                }
            }
            State::Ignition => self.missile_ignition(id),
            State::AttackNoTurn => self.missile_attack(id, false, emit),
            State::Attack => self.missile_attack(id, true, emit),
            State::Kill => self.missile_kill(id, emit),
            State::KillSelf => self.missile_kill_self(id),
        }
        if self.object(id).is_some() && self.missile(id).is_some() {
            self.missile_ai_update(id);
            self.missile_bridge_layer(id, emit);
        }
        SLEEP_NONE
    }
    /// The end of `MissileAIUpdate::update`: the missile takes the highest layer at
    /// or below it. An armed missile that drops from a bridge layer to the ground
    /// while still over that bridge went through the deck: it moves 2 above the deck
    /// and detonates there.
    fn missile_bridge_layer(&mut self, id: u32, emit: &mut impl FnMut(Event)) {
        let Some(terrain) = self.terrain.as_ref() else {
            return;
        };
        let position = self.object(id).unwrap().position;
        let new = terrain.highest_layer_for_destination(position);
        let above = [position[0], position[1], 9999.0];
        let test = terrain.highest_layer_for_destination(above);
        let deck = terrain.layer_height(position[0], position[1], test);
        let m = self.missile_mut(id);
        let (old, armed) = (m.layer, m.armed);
        m.layer = new;
        let ground = crate::route::LAYER_GROUND;
        if armed && old != ground && new == ground && test == old {
            const FUDGE: f32 = 2.0;
            let _ = self.set_position(id, [position[0], position[1], deck + FUDGE]);
            self.missile_detonate(id, emit);
        }
    }
    fn missile_ignition(&mut self, id: u32) {
        let now = self.tick;
        let accel = self.missile(id).unwrap().max_accel;
        self.missile_limits(id, accel, 0.0);
        // IgnitionFX and the exhaust particle system are client presentation.
        let m = self.missile_mut(id);
        m.armed = true;
        m.fuel_expiration = if m.data.fuel_lifetime != 0 {
            now + m.data.fuel_lifetime
        } else {
            NEVER
        };
        m.switch_to(State::AttackNoTurn, now);
    }
    /// The goal object while it exists (`getGoalObject`).
    fn missile_goal(&self, id: u32) -> Option<u32> {
        self.missile(id)?
            .ai
            .goal_object
            .filter(|&g| self.object(g).is_some())
    }
    fn center_distance_2d(&self, id: u32, to: [f32; 3]) -> f32 {
        let p = self.object(id).unwrap().position;
        let (dx, dy) = (to[0] - p[0], to[1] - p[1]);
        dx * dx + dy * dy
    }
    /// `doAttackState`.
    fn missile_attack(&mut self, id: u32, turn_ok: bool, emit: &mut impl FnMut(Event)) {
        let now = self.tick;
        let m = self.missile(id).unwrap();
        let (data, max_accel) = (m.data.clone(), m.max_accel);
        if now >= m.fuel_expiration {
            if data.detonate_on_no_fuel {
                self.missile_detonate(id, emit);
                return;
            }
            self.missile_limits(id, 0.0, 0.0);
        } else {
            self.missile_limits(id, max_accel, if turn_ok { BIGNUM } else { 0.0 });
        }
        if data.lock_distance > 0.0 {
            let m = self.missile(id).unwrap();
            let tracking = m.tracking;
            let to = match self.missile_goal(id).filter(|_| tracking) {
                Some(goal) => self.object(goal).unwrap().position,
                None => m.ai.goal_position,
            };
            let distance_squared = self.center_distance_2d(id, to);
            let mut lock = data.lock_distance;
            if !tracking {
                lock *= 0.5;
            }
            lock *= lock;
            if distance_squared < lock {
                if !tracking {
                    let target = self.missile(id).unwrap().original_target;
                    self.missile_move_to(id, None, target);
                }
                self.missile_mut(id).switch_to(State::Kill, now);
                return;
            }
        }
        let preferred = self
            .locomotors
            .get(&id)
            .and_then(|l| l.definition().thrust.as_ref())
            .map_or(0.0, |t| t.preferred_height);
        if preferred > 0.0 {
            let goal = self.missile(id).unwrap().ai.goal_position;
            let distance_squared = self.center_distance_2d(id, goal);
            let dive = data.dive_distance * data.dive_distance;
            if distance_squared < dive
                && let Some(t) = self
                    .locomotors
                    .get_mut(&id)
                    .and_then(|l| l.thrust_state_mut())
            {
                t.precise_z = true;
            }
        }
        if self.missile(id).unwrap().no_turn_left <= 0.0 {
            self.missile_mut(id).switch_to(State::Attack, now);
        }
        if self.missile(id).unwrap().tracking && self.missile_goal(id).is_none() {
            self.missile_target_gone(id);
        }
    }
    /// `MissileAIUpdate::projectileNowJammed` (ActiveBody::onSubdualChange of a
    /// subdued projectile): JAMMED, then a move to the tracked goal object's position
    /// (else the goal position) scattered by up to DistanceScatterWhenJammed along
    /// each axis, on the ground of its highest layer. The missile stops tracking and
    /// forgets its victim. `m_isJammed` is never set, so every new subdual repeats it.
    pub(super) fn missile_jammed(&mut self, id: u32) {
        let Some(m) = self.missile(id) else {
            return;
        };
        let scatter = m.data.jammed_scatter;
        let goal = m.ai.goal_object.and_then(|g| self.object(g));
        let mut target = match goal {
            Some(g) if m.tracking => g.position,
            _ => m.ai.goal_position,
        };
        target[0] += self.random.logic.real(-scatter, scatter);
        target[1] += self.random.logic.real(-scatter, scatter);
        if let Some(t) = self.terrain.as_ref() {
            let layer = t.highest_layer_for_destination(target);
            target[2] = t.layer_height(target[0], target[1], layer);
        }
        let m = self.missile_mut(id);
        m.jammed = true;
        m.ai.goal_object = None;
        self.missile_move_to(id, None, target);
        let m = self.missile_mut(id);
        m.tracking = false;
        m.original_target = target;
        m.victim = None;
    }
    /// `airborneTargetGone`.
    fn missile_target_gone(&mut self, id: u32) {
        let now = self.tick;
        let m = self.missile_mut(id);
        m.fuel_expiration = now;
        m.switch_to(State::KillSelf, now);
    }
    /// `doKillState`: the BRAKING cheat flies straight at the target.
    fn missile_kill(&mut self, id: u32, emit: &mut impl FnMut(Event)) {
        let now = self.tick;
        let m = self.missile(id).unwrap();
        if now >= m.fuel_expiration {
            if m.data.detonate_on_no_fuel {
                self.missile_detonate(id, emit);
            } else {
                self.missile_target_gone(id);
            }
            return;
        }
        let max_accel = m.max_accel;
        self.physics
            .get_mut(&id)
            .unwrap()
            .1
            .set_locomotor_braking(true);
        self.missile_limits(id, max_accel, BIGNUM);
        if self.missile(id).unwrap().ai.state == AiState::Idle {
            match self.missile_goal(id) {
                Some(goal) => {
                    let close = self
                        .locomotors
                        .get(&id)
                        .map_or(1.0, |l| l.thrust_max_speed(self.movement_damaged(id)));
                    if self.sphere_distance_squared(id, goal) < close * close {
                        let at = self.object(goal).unwrap().position;
                        self.set_position(id, at).expect("bounded goal position");
                        self.missile_detonate(id, emit);
                    } else {
                        let at = self.object(goal).unwrap().position;
                        self.missile_move_to(id, Some(goal), at);
                    }
                }
                None => self.missile_detonate(id, emit),
            }
        }
        if self.missile(id).is_some_and(|m| m.tracking) && self.missile_goal(id).is_none() {
            self.missile_target_gone(id);
        }
    }
    /// `distCalcProc_BoundaryAndBoundary_3D` between two objects.
    fn sphere_distance_squared(&self, a: u32, b: u32) -> f32 {
        let bounds = &self.projectiles.as_ref().unwrap().bounds;
        let (oa, ob) = (self.object(a).unwrap(), self.object(b).unwrap());
        let (ga, gb) = (bounds[oa.template], bounds[ob.template]);
        let dx = ob.position[0] - oa.position[0];
        let dy = ob.position[1] - oa.position[1];
        let dz = (ob.position[2] + gb.center) - (oa.position[2] + ga.center);
        let actual = dx * dx + dy * dy + dz * dz;
        let total = ga.sphere + gb.sphere;
        if total > 0.0 {
            let shrunk = actual.sqrt() - total;
            if shrunk <= 0.0 { 0.0 } else { shrunk * shrunk }
        } else {
            actual
        }
    }
    /// `doKillSelfState`.
    fn missile_kill_self(&mut self, id: u32) {
        let now = self.tick;
        let m = self.missile(id).unwrap();
        if m.state_timestamp > now.wrapping_sub(m.data.kill_self_delay) {
            return;
        }
        if m.weapon.is_some() {
            if m.data.detonate_calls_kill {
                self.kill_object(id);
            } else {
                self.queue_destroy(id);
            }
        }
        self.missile_mut(id).switch_to(State::Dead, now);
    }
    /// `MissileAIUpdate::detonate`.
    fn missile_detonate(&mut self, id: u32, emit: &mut impl FnMut(Event)) {
        let now = self.tick;
        let m = self.missile(id).unwrap();
        if m.weapon.is_some() {
            let position = self.object(id).unwrap().position;
            let system = self.projectiles.as_mut().unwrap();
            system.detonations.push((id, position));
        }
        let m = self.missile(id).unwrap();
        match &m.weapon {
            // handleProjectileDetonation without inflicting damage: only the OCL.
            Some(weapon) if m.no_damage => {
                if let Some(ocl) = weapon.detonation_ocl.clone() {
                    let (launcher, position) = (m.launcher, self.object(id).unwrap().position);
                    self.create_ocl_at(&ocl, launcher, position, position, 0.0);
                }
            }
            None if m.no_damage => {}
            Some(weapon) => {
                let blast = Blast {
                    source: id,
                    launcher: m.launcher,
                    player: m.launcher_player,
                    weapon: weapon.clone(),
                    damage: m.damage,
                    damage_type: m.damage_type,
                    death_type: m.death_type.clone(),
                    bonus_flags: m.bonus_flags,
                    bonus_set: m.bonus_set.clone(),
                    primary: None,
                    orphan: false,
                };
                let position = self.object(id).unwrap().position;
                // handleProjectileDetonation: the weapon fires from the missile.
                self.blast_damage(&blast, position, emit);
                // getDieOnDetonate: UNRESISTABLE damage of the missile's maximum health,
                // DETONATED, so its die modules run.
                if blast.weapon.calls_on_die {
                    self.kill_object_as(
                        id,
                        crate::damage_types::DamageType::Unresistable,
                        "DETONATED",
                    );
                }
            }
            None => {
                if let Some(index) = self.index(id) {
                    self.detonate_without_weapon(index);
                }
            }
        }
        if let Some(m) = self.projectiles.as_mut().unwrap().missiles.get_mut(&id) {
            m.hidden = true;
            m.switch_to(State::KillSelf, now);
        }
    }
    /// `MissileAIUpdate::projectileHandleCollision`.
    pub(super) fn missile_collide(
        &mut self,
        id: u32,
        other: Option<u32>,
        emit: &mut impl FnMut(Event),
    ) {
        let Some(m) = self.missile(id) else { return };
        if !m.armed {
            return;
        }
        match other {
            None => {
                let goal = m.ai.goal_position;
                let p = self.object(id).unwrap().position;
                let d = [p[0] - goal[0], p[1] - goal[1], p[2] - goal[2]];
                let cell = crate::pathfinding::CELL_SIZE;
                if d[2] > cell && (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() > 3.0 * cell {
                    return;
                }
            }
            Some(other) => {
                let (victim, launcher, player) = (m.victim, m.launcher, m.launcher_player);
                let mask = m.weapon.as_ref().map_or(0, |w| w.collide_mask);
                let garrison = m.data.garrison_hit_kill.clone();
                let damage_type = m.damage_type;
                if !self.should_collide_with(victim, launcher, player, mask, damage_type, other) {
                    return;
                }
                // Garrisonable buildings subvert the normal process: no explosion.
                if let Some(spec) = garrison
                    && self.garrison_hit_kill(launcher, other, &spec)
                {
                    self.queue_destroy(id);
                    if let Some(m) = self.projectiles.as_mut().unwrap().missiles.get_mut(&id) {
                        m.no_collisions = true;
                    }
                    return;
                }
            }
        }
        self.missile_detonate(id, emit);
        if let Some(m) = self.projectiles.as_mut().unwrap().missiles.get_mut(&id) {
            m.no_collisions = true;
        }
    }
    /// `AIUpdateInterface::update` for a missile: AIMoveToState / AIIdleState, the
    /// movement-complete cleanup, AI_DEAD and `doLocomotor`.
    fn missile_ai_update(&mut self, id: u32) {
        let now = self.tick;
        // AIStateMachine::updateStateMachine: a temporary state runs alone until
        // it finishes or times out; then the main state updates in the same frame.
        if let Some(end) = self.missile(id).unwrap().ai.temporary {
            let done = self.missile_update_move(id) || end < now;
            if !done {
                self.missile_after_machine(id);
                return;
            }
            let m = self.missile_mut(id);
            m.ai.movement_complete = true;
            m.ai.temporary = None;
        }
        if self.missile(id).unwrap().ai.state == AiState::FollowPath {
            self.missile_update_follow(id);
        } else if self.missile(id).unwrap().ai.state == AiState::MoveTo {
            let done = self.missile_update_move(id);
            if done {
                // AIInternalMoveToState::onExit, then AIIdleState::onEnter.
                let offset = self.random.logic.int(0, IDLE_COUNTDOWN_DELAY) as u32;
                let m = self.missile_mut(id);
                m.ai.movement_complete = true;
                m.ai.state = AiState::Idle;
                m.ai.idle_offset = offset;
            }
        }
        self.missile_after_machine(id);
    }
    /// `privateFollowWaypointPath(CMD_FROM_SCRIPT)` for a missile: clear the machine
    /// (the move state's onExit), then AIFollowWaypointPathState::onEnter from
    /// `waypoint` (its goal position, computeGoal and AIInternalMoveToState::onEnter).
    /// A projectile on the path's last segment uses precise Z ("urg. hacky"), which
    /// the state's onExit turns off again.
    pub(super) fn missile_follow_path(&mut self, id: u32, waypoint: usize) {
        let goal = self.waypoint_location(waypoint);
        let m = self.missile_mut(id);
        if m.ai.dead {
            return;
        }
        let following = m.ai.state == AiState::FollowPath;
        if matches!(m.ai.state, AiState::MoveTo | AiState::FollowPath) || m.ai.temporary.is_some() {
            m.ai.movement_complete = true;
        }
        if following {
            self.missile_path_exit(id);
        }
        let m = self.missile_mut(id);
        m.ai.temporary = None;
        m.ai.goal_object = None;
        m.ai.state = AiState::FollowPath;
        m.ai.waypoint = Some(waypoint);
        m.ai.prior_waypoint = None;
        m.ai.goal_position = goal;
        self.missile_enter_move(id);
        self.missile_last_leg(id, waypoint, None);
    }
    /// `computeGoal` and onEnter's `hasNextWaypoint` test: on the last segment a
    /// KINDOF_PROJECTILE's locomotor turns on precise Z.
    fn missile_last_leg(&mut self, id: u32, current: usize, prior: Option<usize>) {
        let links = self
            .waypoints
            .get(current)
            .map_or(&[][..], |w| w.links.as_slice());
        let has_next = match links {
            [] => false,
            [only] => prior != Some(*only),
            _ => true,
        };
        if !has_next
            && let Some(t) = self
                .locomotors
                .get_mut(&id)
                .and_then(|l| l.thrust_state_mut())
        {
            t.precise_z = true;
        }
    }
    /// AIFollowWaypointPathState::onExit: precise Z and ultra-accuracy off.
    fn missile_path_exit(&mut self, id: u32) {
        if let Some(l) = self.locomotors.get_mut(&id) {
            l.set_ultra_accurate_only(false);
            if let Some(t) = l.thrust_state_mut() {
                t.precise_z = false;
            }
        }
    }
    /// AIFollowWaypointPathState::update: the machine goal is the current waypoint;
    /// when the move to it finishes, getNextWaypoint draws a link (never straight
    /// back) and the move restarts, or the path is done and the AI idles.
    fn missile_update_follow(&mut self, id: u32) {
        let Some(current) = self.missile(id).unwrap().ai.waypoint else {
            return;
        };
        let here = self.waypoint_location(current);
        self.missile_mut(id).ai.goal_position = here;
        if !self.missile_update_move(id) {
            return;
        }
        let prior = self.missile(id).unwrap().ai.prior_waypoint;
        let links = self
            .waypoints
            .get(current)
            .map_or(vec![], |w| w.links.clone());
        let has_next = match links.as_slice() {
            [] => false,
            [only] => prior != Some(*only),
            _ => true,
        };
        let next = has_next.then(|| {
            let n = links.len() as i32;
            let which = match links.iter().position(|&l| Some(l) == prior) {
                Some(skip) => {
                    let which = self.random.logic.int(0, n - 2);
                    if which == skip as i32 { n - 1 } else { which }
                }
                None => self.random.logic.int(0, n - 1),
            };
            links[which as usize]
        });
        self.missile_mut(id).ai.prior_waypoint = Some(current);
        match next {
            Some(w) => {
                let goal = self.waypoint_location(w);
                let m = self.missile_mut(id);
                m.ai.waypoint = Some(w);
                m.ai.goal_position = goal;
                self.missile_enter_move(id);
                self.missile_last_leg(id, w, Some(current));
            }
            None => {
                self.missile_path_exit(id);
                // STATE_SUCCESS: AIInternalMoveToState::onExit, then AIIdleState.
                let offset = self.random.logic.int(0, IDLE_COUNTDOWN_DELAY) as u32;
                let m = self.missile_mut(id);
                m.ai.movement_complete = true;
                m.ai.state = AiState::Idle;
                m.ai.waypoint = None;
                m.ai.idle_offset = offset;
            }
        }
    }
    /// The rest of `AIUpdateInterface::update` after the state machine.
    fn missile_after_machine(&mut self, id: u32) {
        let now = self.tick;
        let m = self.missile_mut(id);
        if m.ai.movement_complete {
            m.ai.path = None;
            m.ai.on_path = false;
            m.ai.movement_complete = false;
        }
        if m.ai.dead && m.ai.state != AiState::Dead {
            if matches!(m.ai.state, AiState::MoveTo | AiState::FollowPath) {
                m.ai.movement_complete = true;
            }
            m.ai.state = AiState::Dead;
        }
        if m.ai.dead {
            // The THRUST locomotor does not work when dead.
            return;
        }
        let position = self.object(id).unwrap().position;
        // getSurfaceHtAtPt: the water table where the ground is under it.
        let surface = Self::surface_height(
            self.terrain.as_deref(),
            self.pathfinder.as_ref(),
            position[0],
            position[1],
        );
        let m = self.missile_mut(id);
        let command = if m.ai.on_path {
            let path = m.ai.path.as_mut().expect("on-path goal has a path");
            let (distance, goal) = path.flight_distance_to_goal(position);
            Some((goal, distance, m.ai.desired_speed))
        } else {
            None
        };
        let damaged = self.movement_damaged(id);
        let Some(locomotor) = self.locomotors.get_mut(&id) else {
            return;
        };
        let (_, physics) = self.physics.get_mut(&id).unwrap();
        let result = match command {
            Some((goal, path_distance, desired)) => {
                let max = locomotor.thrust_max_speed(damaged);
                let speed = if desired == crate::motion::FAST_AS_POSSIBLE || desired > max {
                    max
                } else {
                    desired
                };
                locomotor.step_thrust(
                    now,
                    position,
                    physics,
                    crate::locomotor::ThrustInput {
                        goal,
                        path_distance,
                        desired_speed: speed,
                        surface,
                    },
                    damaged,
                )
            }
            None => locomotor.maintain_thrust(now, position, physics, surface, damaged),
        };
        self.set_position(id, result.position)
            .expect("bounded missile position");
        self.set_orientation(id, result.angle)
            .expect("missile orientation");
        let index = self.index(id).unwrap();
        self.update_airborne_target(index);
    }
    /// `AIMoveToState::update` and `AIInternalMoveToState::update`; true when the
    /// state finished (success or failure both lead to AI_IDLE).
    fn missile_update_move(&mut self, id: u32) -> bool {
        let now = self.tick;
        let position = self.object(id).unwrap().position;
        let goal = self.missile_goal(id);
        let mut move_goal;
        match goal {
            Some(g) => {
                let (goal_position, half) = self.missile_goal_object(id).unwrap();
                move_goal = goal_position;
                move_goal[2] += half;
                let z_delta = move_goal[2] - position[2];
                if z_delta > 0.0 {
                    move_goal[2] += z_delta;
                }
                let target = self.object(g).unwrap();
                let immobile = self.templates[target.template].is_kind_of("IMMOBILE");
                let goal_speed = self.physics.get(&g).map(|(_, p)| {
                    let v = p.snapshot().velocity;
                    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
                });
                if let (Some(goal_speed), false) = (goal_speed, immobile) {
                    // Lead a moving target along its facing (ground units do not pitch).
                    let v = self.physics[&id].1.snapshot().velocity;
                    let mut my_speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                    if my_speed < 5.0 {
                        my_speed = 5.0;
                    }
                    let d = [
                        move_goal[0] - position[0],
                        move_goal[1] - position[1],
                        move_goal[2] - position[2],
                    ];
                    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                    let lead = ((0.5 * f64::from(length)) * f64::from(goal_speed)
                        / f64::from(my_speed)) as f32;
                    // getOrientation; an object out of the partition (contained)
                    // keeps its stored heading.
                    let angle = self
                        .partition
                        .as_ref()
                        .and_then(|p| p.entry(g))
                        .map_or(self.object(g).unwrap().angle, |e| e.angle);
                    move_goal[0] += rgenerals_compat::numeric::cos(angle) * lead;
                    move_goal[1] += rgenerals_compat::numeric::sin(angle) * lead;
                }
            }
            None => {
                move_goal = self.missile(id).unwrap().ai.goal_position;
                let z_delta = move_goal[2] - position[2];
                if z_delta > 0.0 {
                    move_goal[2] += z_delta;
                }
            }
        }
        let close_enough = self.missile(id).unwrap().data.close_enough;
        let m = self.missile_mut(id);
        m.ai.move_goal = move_goal;
        if m.ai.waiting {
            m.ai.path_timestamp = now;
            if m.ai.path.is_none() {
                return true;
            }
            m.ai.waiting = false;
            m.ai.path_goal = move_goal;
        }
        // A projectile that can compute quick paths repaths every frame.
        m.ai.path_timestamp = 0;
        if m.ai.path.is_some() {
            m.ai.on_path = true;
        }
        m.ai.waiting = true;
        crate::missile::quick_path(&mut m.ai.path, position, m.layer, move_goal);
        m.ai.movement_complete = false;
        m.ai.on_path = true;
        // getLocomotorDistanceToGoal: FROM_CENTER_3D to the path's last node.
        let last = m.ai.path.as_ref().unwrap().last().pos;
        let d = [
            last[0] - position[0],
            last[1] - position[1],
            last[2] - position[2],
        ];
        let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if distance < close_enough {
            m.ai.on_path = false;
            return true;
        }
        false
    }
    /// InstantDeathBehavior's AI check and AIUpdateInterface::markAsDead.
    pub(super) fn missile_mark_dead(&mut self, id: u32) -> bool {
        let Some(m) = self
            .projectiles
            .as_mut()
            .and_then(|p| p.missiles.get_mut(&id))
        else {
            return false;
        };
        let was = m.ai.dead;
        m.ai.dead = true;
        was
    }
}
