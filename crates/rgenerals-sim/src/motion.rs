//! AIUpdateInterface ground movement for AI_MOVE_TO: path requests and the
//! pathfind queue (`requestPath`, `doPathfind`, `computePath`), `doLocomotor`
//! path following, and move/follow-path/tighten states. Original source
//! copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
//!
//! Explicit boundaries: aircraft paths, bridges,
//! ultra-accurate locomotors and move sounds are recorded, never approximated.
use crate::route::{AttackQuery, LAYER_GROUND, Mover, Path, Pathfinder, Units};
use rgenerals_compat::checksum::Crc;
use serde::Serialize;

/// AIUpdate.h FAST_AS_POSSIBLE.
pub const FAST_AS_POSSIBLE: f32 = 999999.0;
/// AIStateMachine.h MIN_REPATH_TIME.
const MIN_REPATH_TIME: u32 = 10;
const LOGICFRAMES_PER_SECOND: u32 = 30;
const CELL: f32 = crate::pathfinding::CELL_SIZE;

/// Movement services lent to one AI callback chain.
pub struct Ctx<'a> {
    pub finder: &'a mut Pathfinder,
    pub units: &'a dyn Units,
    pub position: [f32; 3],
    pub now: u32,
    /// Inside AIUpdateInterface::update (m_isInUpdate).
    pub in_update: bool,
    /// obj->setPosition requested by idle-state settling.
    pub set_position: Option<[f32; 3]>,
    /// setQueueForPathTime's setWakeFrame outside an update.
    pub wake_after: Option<u32>,
    /// wakeUpNow outside an update.
    pub wake_now: bool,
    pub boundaries: Vec<&'static str>,
    /// Allies moveAllies tells to aiMoveAwayFromUnit, in order, once the chain ends.
    pub move_away: Vec<u32>,
    /// m_moveAlliesDepth of the chain: 1 inside a move-away an outer moveAllies asked for.
    pub allies_depth: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalType {
    None,
    OnPath,
    /// ANGLE (`setLocomotorGoalOrientation`).
    Angle,
    /// POSITION_EXPLICIT: a direct 3D locomotor goal, without a path.
    Explicit,
}

/// What doLocomotor asks the current locomotor to do this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LocoCommand {
    /// locoUpdate_moveTowardsPosition(goal, distance, speed, &blocked).
    Move {
        goal: [f32; 3],
        path_distance: f32,
        speed: f32,
        blocked: bool,
        /// Locomotor NO_SLOW_DOWN_AS_APPROACHING_DEST.
        no_slow_down: bool,
    },
    /// locoUpdate_maintainCurrentPosition (TWO_LEGS: no constant calling).
    Maintain,
    /// POSITION_ON_PATH while waiting for the path: UPDATE_SLEEP_FOREVER.
    Wait,
    /// Dead AI with a locomotor that does not work when dead: no call.
    Nothing,
    /// locoUpdate_moveTowardsAngle(angle).
    Turn { angle: f32 },
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub goal_type: GoalType,
    pub waiting_for_path: bool,
    pub path_nodes: usize,
    pub path_last: Option<[f32; 3]>,
    pub requested_destination: [f32; 3],
    pub attack_path: bool,
    pub moving: bool,
    pub model_moving: bool,
    /// CLIMBING: the last unblocked move update stood on an unpinched cliff cell.
    pub climbing: bool,
    pub path_timestamp: u32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Motion {
    pub mover: Mover,
    /// The frame of the last `Locomotor::startMove` (AIInternalMoveToState::onEnter),
    /// which resets a wheeled locomotor's donut timer.
    #[serde(default)]
    pub move_started: u32,
    /// m_locomotorGoalData.x for an ANGLE goal.
    goal_angle: f32,
    /// The current locomotor's `LocomotorWorksWhenDead`.
    pub works_when_dead: bool,
    /// Locomotor CloseEnoughDist, optionally measured directly in 3D.
    close_enough: f32,
    close_enough_3d: bool,
    max_speed: f32,
    path: Option<Path>,
    waiting_for_path: bool,
    requested_destination: [f32; 3],
    final_goal: bool,
    path_timestamp: u32,
    queue_for_path_frame: u32,
    movement_complete: bool,
    moving: bool,
    blocked_frames: u32,
    blocked: bool,
    blocked_and_stuck: bool,
    goal_type: GoalType,
    desired_speed: f32,
    path_extra_distance: f32,
    retry_path: bool,
    bump_speed_limit: f32,
    cur_max_blocked_speed: f32,
    /// `m_ignoreCollisionsUntil`: processCollision does nothing before this frame.
    ignore_collisions_until: u32,
    model_moving: bool,
    /// MODELCONDITION_CLIMBING (presentation only, not hashed).
    climbing: bool,
    is_attack_path: bool,
    requested_victim: u32,
    is_approach_path: bool,
    /// m_isSafePath with m_repulsor1/m_repulsor2 and the repulsor radius
    /// (`getVisionRange() + RepulsedDistance` when requested).
    #[serde(default)]
    is_safe_path: bool,
    #[serde(default)]
    repulsors: [u32; 2],
    #[serde(default)]
    safe_radius: f32,
    precise_air_movement: bool,
    /// The current locomotor's UltraAccurate alone (an opened parachute's landing).
    ultra_accurate: bool,
    /// The current locomotor's NO_SLOW_DOWN_AS_APPROACHING_DEST (contact attack paths).
    no_slow_down: bool,
    /// The current locomotor's `setAllowInvalidPosition(true)` alone (leaving the map).
    #[serde(default)]
    allow_invalid: bool,
    /// OBJECT_STATUS_RIDER8 (ChinookHeadOffMapState): moves never adjust their
    /// destinations.
    #[serde(default)]
    pub rider8: bool,
    /// OBJECT_STATUS_IMMOBILE (a stopped scuttling Combat Bike): moves fail at once.
    #[serde(default)]
    pub immobile: bool,
    /// The AI is in AI_FOLLOW_EXITPRODUCTION_PATH (computePath's exit-factory case).
    #[serde(default)]
    exit_production: bool,
    /// AIInternalMoveToState::onEnter's startMoveSound calls (presentation only).
    move_sounds: u32,
}

impl Motion {
    /// AllowInvalidPosition + UltraAccurate: no airborne destination adjustment.
    pub fn set_precise_air_movement(&mut self, on: bool) {
        self.precise_air_movement = on;
    }
    /// `Locomotor::setUltraAccurate` on the current locomotor: a move started now
    /// does not adjust its destination. A newly chosen locomotor clears it.
    pub fn set_ultra_accurate(&mut self, on: bool) {
        self.ultra_accurate = on;
    }
    pub fn allows_invalid_position(&self) -> bool {
        self.precise_air_movement || self.allow_invalid
    }
    /// `Locomotor::setAllowInvalidPosition` on the current locomotor.
    pub fn set_allow_invalid_position(&mut self, on: bool) {
        self.allow_invalid = on;
    }
    pub fn new(mover: Mover, close_enough: f32, max_speed: f32) -> Self {
        Self {
            mover,
            move_started: 0,
            goal_angle: 0.0,
            works_when_dead: false,
            close_enough,
            close_enough_3d: false,
            max_speed,
            path: None,
            waiting_for_path: false,
            requested_destination: [0.0; 3],
            final_goal: false,
            path_timestamp: 0,
            queue_for_path_frame: 0,
            movement_complete: false,
            moving: false,
            blocked_frames: 0,
            blocked: false,
            blocked_and_stuck: false,
            goal_type: GoalType::None,
            desired_speed: FAST_AS_POSSIBLE,
            path_extra_distance: 0.0,
            retry_path: false,
            bump_speed_limit: FAST_AS_POSSIBLE,
            cur_max_blocked_speed: 0.0,
            ignore_collisions_until: 0,
            model_moving: false,
            climbing: false,
            is_attack_path: false,
            move_sounds: 0,
            requested_victim: 0,
            is_approach_path: false,
            is_safe_path: false,
            repulsors: [0; 2],
            safe_radius: 0.0,
            precise_air_movement: false,
            allow_invalid: false,
            rider8: false,
            immobile: false,
            exit_production: false,
            ultra_accurate: false,
            no_slow_down: false,
        }
    }
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            goal_type: self.goal_type,
            waiting_for_path: self.waiting_for_path,
            path_nodes: self.path.as_ref().map_or(0, |p| p.nodes.len()),
            path_last: self.path.as_ref().map(|p| p.last().pos),
            requested_destination: self.requested_destination,
            attack_path: self.is_attack_path,
            moving: self.moving,
            model_moving: self.model_moving,
            climbing: self.climbing,
            path_timestamp: self.path_timestamp,
        }
    }
    pub fn path(&self) -> Option<&Path> {
        self.path.as_ref()
    }
    /// AIFollowWaypointPathState's off-map goal: once the path has come back, the
    /// goal is appended to it (`appendNode`, on the ground). Whether it was.
    pub fn append_goal(&mut self, goal: [f32; 3]) -> bool {
        if self.waiting_for_path {
            return false;
        }
        let Some(path) = &mut self.path else {
            return false;
        };
        path.append_node(goal, crate::route::LAYER_GROUND);
        true
    }
    /// processCollision's `m_isBlocked = TRUE` with `m_curMaxBlockedSpeed` lowered to
    /// `max_speed` (doLocomotor reads both next frame).
    pub fn set_blocked(&mut self, max_speed: f32) {
        self.blocked = true;
        if max_speed < self.cur_max_blocked_speed {
            self.cur_max_blocked_speed = max_speed;
        }
    }
    /// `m_isBlocked` (set by a collision this frame).
    pub fn blocked(&self) -> bool {
        self.blocked
    }
    pub fn cur_max_blocked_speed(&self) -> f32 {
        self.cur_max_blocked_speed
    }
    pub fn set_blocked_and_stuck(&mut self) {
        self.blocked_and_stuck = true;
    }
    pub fn blocked_and_stuck(&self) -> bool {
        self.blocked_and_stuck
    }
    /// `getNumFramesBlocked`.
    pub fn blocked_frames(&self) -> u32 {
        self.blocked_frames
    }
    /// processCollision's `if (m_blockedFrames == 0) m_blockedFrames = 1` and the
    /// rotating reset to 1.
    pub fn set_blocked_frames(&mut self, frames: u32) {
        self.blocked_frames = frames;
    }
    /// privateMoveToPosition's `m_blockedFrames = 0; m_isBlocked = m_isBlockedAndStuck
    /// = FALSE`.
    pub fn clear_blocked(&mut self) {
        self.blocked_frames = 0;
        self.blocked = false;
        self.blocked_and_stuck = false;
    }
    /// `setIgnoreCollisionTime(frames)`.
    pub fn set_ignore_collision_time(&mut self, now: u32, frames: u32) {
        self.ignore_collisions_until = now + frames;
    }
    pub fn ignoring_collisions(&self, now: u32) -> bool {
        self.ignore_collisions_until > now
    }
    /// doLocomotor after `locoUpdate_moveTowardsPosition` reported `blocked`.
    pub fn after_move(&mut self, blocked: bool) {
        if !blocked && self.blocked_frames > 1 {
            self.blocked_frames = 1;
        }
    }
    pub fn hash_state(&self, crc: &mut Crc) {
        if self.precise_air_movement {
            crc.update(b"precise-air-movement");
        }
        if self.ultra_accurate {
            crc.update(b"ultra-accurate");
        }
        crc.update(&[u8::from(self.close_enough_3d)]);
        let mut word = |v: u32| crc.update(&v.to_le_bytes());
        if self.is_approach_path {
            word(0x61707072);
        }
        word(self.goal_type as u32);
        if self.goal_type == GoalType::Angle {
            word(self.goal_angle.to_bits());
        }
        for v in [
            self.waiting_for_path,
            self.final_goal,
            self.movement_complete,
            self.moving,
            self.blocked,
            self.blocked_and_stuck,
            self.retry_path,
            self.model_moving,
            self.is_attack_path,
        ] {
            word(v as u32);
        }
        for v in [
            self.path_timestamp,
            self.queue_for_path_frame,
            self.blocked_frames,
            self.ignore_collisions_until,
            self.requested_victim,
        ] {
            word(v);
        }
        for v in [
            self.desired_speed,
            self.path_extra_distance,
            self.bump_speed_limit,
            self.cur_max_blocked_speed,
        ] {
            word(v.to_bits());
        }
        self.requested_destination
            .iter()
            .for_each(|v| word(v.to_bits()));
        word(
            self.path
                .as_ref()
                .map_or(u32::MAX, |p| p.nodes.len() as u32),
        );
        if let Some(p) = &self.path {
            for n in &p.nodes {
                n.pos.iter().for_each(|v| word(v.to_bits()));
                word(n.next_optimized.map_or(u32::MAX, |v| v as u32));
                word(n.can_optimize as u32);
            }
            word(p.blocked_by_ally as u32);
        }
    }

    // ---- AIUpdateInterface helpers ----------------------------------------
    pub(crate) fn destroy_path(&mut self) {
        self.path = None;
        self.waiting_for_path = false;
        self.goal_type = GoalType::None;
    }
    fn starting_move(&mut self) {
        self.movement_complete = false;
        self.moving = true;
        self.blocked_frames = 0;
        self.blocked_and_stuck = false;
    }
    /// `setLocomotorGoalNone` and the cleared MOVING model condition.
    /// `chooseLocomotorSet`: the new current locomotor's movement inputs.
    pub fn set_locomotor(
        &mut self,
        surfaces: u32,
        downhill_only: bool,
        close_enough: f32,
        max_speed: f32,
        works_when_dead: bool,
    ) {
        self.mover.surfaces = surfaces;
        self.close_enough = close_enough;
        self.max_speed = max_speed;
        self.locomotor_changed(downhill_only, works_when_dead);
    }
    /// chooseGoodLocomotorFromCurrentSet's switch within a set: the new locomotor's
    /// own flags, with no-slow-down and ultra-accurate movement dropped.
    pub fn locomotor_changed(&mut self, downhill_only: bool, works_when_dead: bool) {
        self.mover.downhill_only = downhill_only;
        self.works_when_dead = works_when_dead;
        self.no_slow_down = false;
        self.ultra_accurate = false;
        self.allow_invalid = false;
    }
    /// The current locomotor's `getMaxSpeedForCondition`.
    pub fn set_max_speed(&mut self, max_speed: f32) {
        self.max_speed = max_speed;
    }
    /// `Locomotor::setCloseEnoughDist` and `setCloseEnoughDist3D`.
    pub fn set_close_enough(&mut self, distance: f32, three_d: bool) {
        self.close_enough = distance;
        self.close_enough_3d = three_d;
    }
    /// `Locomotor::setCloseEnoughDist` alone.
    pub fn set_close_enough_dist(&mut self, distance: f32) {
        self.close_enough = distance;
    }
    pub fn set_close_enough_3d(&mut self, on: bool) {
        self.close_enough_3d = on;
    }
    /// `setLocomotorGoalOrientation`.
    pub fn set_goal_orientation(&mut self, angle: f32) {
        self.goal_type = GoalType::Angle;
        self.goal_angle = angle;
    }
    pub fn set_goal_position_explicit(&mut self, position: [f32; 3]) {
        self.goal_type = GoalType::Explicit;
        self.requested_destination = position;
        self.movement_complete = false;
    }
    pub fn set_goal_none(&mut self) {
        self.goal_type = GoalType::None;
        self.model_moving = false;
    }
    /// friend_endingMove from an AIInternalMoveToState subclass outside this module.
    pub fn ending_move_from_state(&mut self) {
        self.ending_move();
    }
    fn ending_move(&mut self) {
        self.movement_complete = true;
        self.moving = false;
    }
    pub fn is_moving(&self) -> bool {
        self.moving
    }
    /// How many moves started their move sound (`startMoveSound`), for the client.
    pub fn move_sounds(&self) -> u32 {
        self.move_sounds
    }
    pub fn take_path(&mut self) -> Option<Path> {
        self.path.take()
    }
    /// destroyPath, then `m_path = path` (privateMoveAwayFromUnit).
    pub fn replace_path(&mut self, path: Path) {
        self.destroy_path();
        self.path = Some(path);
    }
    /// m_locomotorGoalType.
    pub fn goal_type(&self) -> GoalType {
        self.goal_type
    }
    /// Pathfinder::moveAllies on the current path, unless the mover is NO_COLLIDE or
    /// the recursion is already two deep.
    pub fn move_allies(&self, ctx: &mut Ctx) {
        if self.mover.no_collide || ctx.allies_depth >= 2 {
            return;
        }
        if let Some(path) = &self.path {
            let allies = ctx.finder.move_allies(&self.mover, ctx.units, path);
            ctx.move_away.extend(allies);
        }
    }
    /// `setPathExtraDistance`.
    pub fn set_path_extra_distance(&mut self, extra: f32) {
        self.path_extra_distance = extra;
    }
    pub fn waiting_for_path(&self) -> bool {
        self.waiting_for_path
    }
    fn set_queue_for_path_time(&mut self, ctx: &mut Ctx, frames: u32) {
        // SLEEPY_AI: outside an update, setWakeFrame(UPDATE_SLEEP(frames)).
        if frames >= 1 && !ctx.in_update {
            ctx.wake_after = Some(frames);
        }
        self.queue_for_path_frame = if frames != 0 { ctx.now + frames } else { 0 };
    }
    /// AIUpdateInterface::requestPath for a land-bound unit (no quick paths).
    fn request_path(&mut self, ctx: &mut Ctx, destination: [f32; 3], final_goal: bool) {
        self.is_approach_path = false;
        self.is_safe_path = false;
        self.requested_destination = destination;
        self.final_goal = final_goal;
        self.is_attack_path = false;
        self.requested_victim = 0;
        if self.mover.airborne {
            // canComputeQuickPath: flying units build their path immediately.
            self.compute_quick_path(ctx, destination);
            return;
        }
        self.waiting_for_path = true;
        if self.path_timestamp > ctx.now.wrapping_sub(3) {
            self.set_queue_for_path_time(ctx, LOGICFRAMES_PER_SECOND);
            if self.path.is_some() && self.blocked_and_stuck {
                self.set_ignore_collision_time(ctx.now, 2 * LOGICFRAMES_PER_SECOND);
                self.blocked_frames = 0;
                self.blocked = false;
                self.blocked_and_stuck = false;
            }
            return;
        }
        ctx.finder.queue_for_path(self.mover.id);
    }
    /// AIUpdateInterface::doPathfind (move and attack requests).
    pub fn do_pathfind(&mut self, ctx: &mut Ctx, target: Option<&AttackTarget>) {
        if !self.waiting_for_path {
            return;
        }
        self.waiting_for_path = false;
        if self.is_safe_path {
            self.destroy_path();
            let at = |id: u32| (id != 0).then(|| ctx.units.position(id)).flatten();
            let first = at(self.repulsors[0]).unwrap_or([-1000.0, -1000.0, 0.0]);
            let second = at(self.repulsors[1]).unwrap_or(first);
            self.path = ctx.finder.find_safe_path(
                &self.mover,
                ctx.units,
                ctx.position,
                [first, second],
                self.safe_radius,
            );
            return;
        }
        if self.is_approach_path {
            self.destroy_path();
            self.path = ctx.finder.find_closest_path(
                &self.mover,
                ctx.units,
                ctx.position,
                &mut self.requested_destination,
                self.blocked_and_stuck,
                0.2,
            );
            if let Some(p) = &self.path {
                ctx.finder
                    .update_goal(&self.mover, p.last().pos, p.last().layer);
            }
            return;
        }
        if self.is_attack_path {
            let victim = target.filter(|t| t.exists && t.victim == self.requested_victim);
            if let Some(t) = victim
                && self.compute_attack_path(ctx, t)
            {
                if let Some(p) = &self.path {
                    let last = p.last();
                    let (pos, layer) = (last.pos, last.layer);
                    ctx.finder.update_goal(&self.mover, pos, layer);
                }
                self.is_attack_path = true;
                return;
            }
            self.is_attack_path = false;
            if let Some(t) = victim
                && let Some(object) = t.query.victim
            {
                // Find a pathable destination near the victim.
                let mut dest = object.position;
                ctx.finder.adjust_to_possible_destination(
                    &self.mover,
                    ctx.units,
                    ctx.position,
                    &mut dest,
                );
                self.requested_destination = dest;
                self.mover.ignored_obstacle = t.victim;
            }
        }
        let destination = self.requested_destination;
        self.compute_path(ctx, destination);
        if self.final_goal
            && let Some(p) = &self.path
        {
            let last = p.last();
            let (pos, layer) = (last.pos, last.layer);
            ctx.finder.update_goal(&self.mover, pos, layer);
        }
        if self.queue_for_path_frame > ctx.now {
            self.waiting_for_path = true;
        }
        if !self.waiting_for_path {
            ctx.wake_now = true;
        }
    }
    /// AIUpdateInterface::computeQuickPath (aircraft paths use getAircraftPath).
    fn compute_quick_path(&mut self, ctx: &mut Ctx, destination: [f32; 3]) -> bool {
        // First, see if our path already goes to the destination.
        if let Some(p) = &self.path {
            let last = p.last();
            let d: [f32; 3] = std::array::from_fn(|i| destination[i] - last.pos[i]);
            if last.next_optimized.is_none() && d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < 0.25 {
                return true;
            }
        }
        self.destroy_path();
        // KINDOF_AIRCRAFT that is not a projectile: getAircraftPath.
        self.path = Some(if self.mover.airborne && self.mover.aircraft {
            ctx.finder
                .aircraft_path(ctx.units, &self.mover, ctx.position, destination)
        } else if self.mover.airborne {
            let mut path = Path::quick(ctx.position, self.mover.layer, destination);
            path.optimized = true;
            path
        } else {
            Path::quick(ctx.position, self.mover.layer, destination)
        });
        self.path_timestamp = ctx.now;
        self.blocked_frames = 0;
        self.blocked_and_stuck = false;
        true
    }
    /// AIUpdateInterface::computePath for a ground unit.
    fn compute_path(&mut self, ctx: &mut Ctx, destination: [f32; 3]) -> bool {
        if !self.blocked_and_stuck {
            self.destroy_path();
        }
        // canComputeQuickPath: a mover that can fly and is not doing ground movement
        // (its current locomotor is an air one) flies straight.
        if self.mover.airborne
            && self.mover.surfaces & crate::pathfinding::LOCOMOTORSURFACE_AIR != 0
        {
            return self.compute_quick_path(ctx, destination);
        }
        self.retry_path = false;
        if !ctx.finder.in_maximum_extent(destination) && !ctx.finder.in_maximum_extent(ctx.position)
        {
            // Starting off the map: no pathfinding, just a straight path.
            return self.compute_quick_path(ctx, destination);
        }
        // Exiting a factory: a straight path out, and the idle allies standing on its
        // line step away (moveAlliesAwayFromDestination). Later legs pathfind normally.
        if self.exit_production
            && self.mover.can_path_through_units
            && self.compute_quick_path(ctx, destination)
        {
            let allies =
                ctx.finder
                    .allies_on_line(&self.mover, ctx.units, ctx.position, destination);
            ctx.move_away.extend(allies);
            self.mover.can_path_through_units = false;
            return true;
        }
        let mover = self.mover;
        ctx.finder.set_ignore_obstacle(mover.ignored_obstacle);
        if !self.final_goal
            && ctx.finder.is_line_passable(
                &mover,
                ctx.units,
                ctx.position,
                destination,
                false,
                true,
            )
        {
            // Leaves the ignored obstacle set, as the original's early return does.
            return self.compute_quick_path(ctx, destination);
        }
        let mut new_path = None;
        let destination_layer = ctx.finder.layer_for_destination(destination);
        if ctx.finder.valid_movement_position_on(
            mover.crusher,
            destination_layer,
            mover.surfaces,
            destination,
        ) {
            new_path = if self.blocked_and_stuck {
                // patchPath(getPath(), m_isBlockedAndStuck): rejoin the old path.
                self.path.as_ref().and_then(|p| {
                    ctx.finder
                        .patch_path(&mover, ctx.units, ctx.position, p, true)
                })
            } else {
                ctx.finder
                    .find_path(&mover, ctx.units, ctx.position, destination)
            };
        }
        if new_path.is_none() && self.path.is_none() {
            // findClosestPath(pathCostFactor 0) moves the requested destination
            // (computePath's &m_requestedDestination) to the closest reachable cell.
            let mut to = destination;
            new_path = ctx.finder.find_closest_path(
                &mover,
                ctx.units,
                ctx.position,
                &mut to,
                self.blocked_and_stuck,
                0.0,
            );
            self.requested_destination = to;
            self.retry_path = true;
        }
        ctx.finder.set_ignore_obstacle(0);
        if let Some(p) = new_path {
            self.destroy_path();
            self.path = Some(p);
            self.goal_type = GoalType::OnPath;
            self.move_allies(ctx);
        } else if self.path.is_some() && self.blocked_and_stuck {
            // Keep using the old path: stop and wait one second. The snapped
            // setFinalPosition also clears m_doFinalPosition, so it has no effect.
            self.destroy_path();
            self.set_queue_for_path_time(ctx, LOGICFRAMES_PER_SECOND);
            self.goal_type = GoalType::None;
            self.blocked_frames = 0;
            self.blocked = false;
            self.blocked_and_stuck = false;
        }
        self.path_timestamp = ctx.now;
        self.blocked_frames = 0;
        self.blocked_and_stuck = false;
        self.path.is_some()
    }
    /// getLocomotorDistanceToGoal for POSITION_ON_PATH ground movement.
    fn distance_to_goal(&mut self, ctx: &mut Ctx) -> f32 {
        match self.goal_type {
            GoalType::None | GoalType::Angle | GoalType::Explicit => 0.0,
            GoalType::OnPath => {
                let Some(path) = self.path.as_mut() else {
                    return 0.0;
                };
                let pos = ctx.position;
                if self.close_enough_3d {
                    return pos
                        .into_iter()
                        .zip(path.last().pos)
                        .map(|(a, b)| (a - b) * (a - b))
                        .sum::<f32>()
                        .sqrt();
                }
                // getTreatAsAircraftForLocoDistToGoal: flying (every ported HOVER
                // locomotor flies) or following a multi-point path (extra distance
                // past PATHFIND_CLOSE_ENOUGH) uses the direct distance, ignoring
                // obstacles.
                if self.mover.airborne || self.path_extra_distance > 1.0 {
                    let (dist, _) = path.flight_distance_to_goal(pos);
                    let goal = path.last().pos;
                    let (dx, dy) = (goal[0] - pos[0], goal[1] - pos[1]);
                    let dist_sqr = dx * dx + dy * dy;
                    return if dist * dist > dist_sqr {
                        dist_sqr.sqrt()
                    } else {
                        dist
                    };
                }
                let info = ctx
                    .finder
                    .compute_point_on_path(path, &self.mover, ctx.units, pos);
                let dist = info.dist_along_path;
                let goal = path.last().pos;
                let (dx, dy) = (goal[0] - pos[0], goal[1] - pos[1]);
                let dist_sqr = dx * dx + dy * dy;
                if dist < CELL || dist * dist < dist_sqr {
                    dist_sqr.sqrt()
                } else {
                    dist
                }
            }
        }
    }

    // ---- AIUpdateInterface::update pieces ----------------------------------
    /// The m_movementComplete block after the state machine update.
    pub fn after_state_machine(&mut self, ctx: &mut Ctx) {
        if self.movement_complete {
            self.set_queue_for_path_time(ctx, 0);
            self.destroy_path();
            self.goal_type = GoalType::None;
            self.model_moving = false;
            if !self.mover.airborne
                && let Some(mut goal) = ctx.finder.goal_position(&self.mover)
            {
                let (dx, dy) = (goal[0] - ctx.position[0], goal[1] - ctx.position[1]);
                if dx * dx + dy * dy >= CELL * CELL {
                    goal = ctx.finder.snap_position(&self.mover, ctx.position);
                }
                // setFinalPosition clears m_doFinalPosition; no final slide happens.
                ctx.finder.update_goal(&self.mover, goal, self.mover.layer);
            }
            self.movement_complete = false;
            // ignoreObstacle(NULL)
            self.mover.ignored_obstacle = 0;
        }
    }
    /// The m_queueForPathFrame block; returns a sleep limit.
    pub fn queue_timing(&mut self, ctx: &mut Ctx) -> Option<u32> {
        if self.queue_for_path_frame == 0 {
            return None;
        }
        if ctx.now >= self.queue_for_path_frame {
            ctx.finder.queue_for_path(self.mover.id);
            self.set_queue_for_path_time(ctx, 0);
            None
        } else {
            Some(self.queue_for_path_frame - ctx.now)
        }
    }
    pub fn set_desired_speed(&mut self, speed: f32) {
        self.desired_speed = speed;
    }
    pub fn desired_speed(&self) -> f32 {
        self.desired_speed
    }
    /// doLocomotor for a ground locomotor.
    /// Returns the command and doLocomotor's sleep (requiresConstantCalling is
    /// false only for TWO_LEGS maintain).
    pub fn locomotor(&mut self, ctx: &mut Ctx, dead: bool) -> (LocoCommand, u32) {
        use crate::scheduler::{SLEEP_FOREVER, SLEEP_NONE};
        if self.blocked {
            self.blocked_frames += 1;
        } else {
            self.blocked_frames = 0;
        }
        self.blocked = false;
        let mut blocked = self.blocked_frames > 0;
        if dead && !self.works_when_dead {
            // Locomotor not WorksWhenDead: no goal processing, constant calling.
            if self.blocked_frames > 1 {
                self.blocked_frames = 1;
            }
            self.cur_max_blocked_speed = FAST_AS_POSSIBLE;
            return (LocoCommand::Nothing, SLEEP_NONE);
        }
        let command = match self.goal_type {
            GoalType::OnPath => {
                if let Some(path) = self.path.as_mut() {
                    let info = if self.mover.airborne {
                        let (dist, goal) = path.flight_distance_to_goal(ctx.position);
                        crate::route::PointOnPath {
                            dist_along_path: dist,
                            pos_on_path: goal,
                            layer: LAYER_GROUND,
                        }
                    } else {
                        let info = ctx.finder.compute_point_on_path(
                            path,
                            &self.mover,
                            ctx.units,
                            ctx.position,
                        );
                        // Pathfinder::updateLayer and Object::setLayer: a bridge
                        // layer on the path holds while the object is on the deck.
                        let layer = ctx
                            .finder
                            .update_layer(&self.mover, ctx.position, info.layer);
                        if layer != self.mover.layer {
                            ctx.finder.remove_pos(&self.mover);
                            self.mover.layer = layer;
                            ctx.finder.update_pos(&self.mover, ctx.position);
                        }
                        info
                    };
                    let mut speed = self.desired_speed;
                    if speed == FAST_AS_POSSIBLE || speed > self.max_speed {
                        speed = self.max_speed;
                    }
                    if blocked && speed > self.cur_max_blocked_speed {
                        speed = self.cur_max_blocked_speed;
                        if self.bump_speed_limit > speed {
                            self.bump_speed_limit = speed;
                        }
                        self.bump_speed_limit *= 0.95;
                        speed = self.bump_speed_limit;
                    } else {
                        blocked = false;
                        if self.bump_speed_limit < FAST_AS_POSSIBLE {
                            if self.bump_speed_limit < speed * 0.2 {
                                self.bump_speed_limit = speed * 0.2;
                            }
                            self.bump_speed_limit *= 1.05;
                        }
                        if speed > self.bump_speed_limit {
                            speed = self.bump_speed_limit;
                        }
                    }
                    LocoCommand::Move {
                        goal: info.pos_on_path,
                        path_distance: info.dist_along_path + self.path_extra_distance,
                        speed,
                        blocked,
                        no_slow_down: self.no_slow_down,
                    }
                } else {
                    if self.waiting_for_path {
                        return (LocoCommand::Wait, SLEEP_FOREVER);
                    }
                    ctx.boundaries.push("move: path goal without a path");
                    LocoCommand::Maintain
                }
            }
            GoalType::Explicit => LocoCommand::Move {
                goal: self.requested_destination,
                path_distance: 0.0,
                speed: self.desired_speed.min(self.max_speed),
                blocked,
                no_slow_down: self.no_slow_down,
            },
            GoalType::None => LocoCommand::Maintain,
            GoalType::Angle => LocoCommand::Turn {
                angle: self.goal_angle,
            },
        };
        // A Move command clamps after the locomotor reports (`after_move`).
        if !matches!(command, LocoCommand::Move { .. }) && !blocked && self.blocked_frames > 1 {
            self.blocked_frames = 1;
        }
        self.cur_max_blocked_speed = FAST_AS_POSSIBLE;
        // HOVER maintain (handleBehaviorZ) requires constant calling.
        let sleep = if self.goal_type == GoalType::None
            && command == LocoCommand::Maintain
            && !self.mover.airborne
        {
            SLEEP_FOREVER
        } else {
            SLEEP_NONE
        };
        (command, sleep)
    }

    // ---- AI_IDLE settling ---------------------------------------------------
    /// AIIdleState::doInitIdleState's ground-movement settling (NO_STOP_AND_SLIDE).
    pub fn settle_idle(&mut self, ctx: &mut Ctx) {
        let mut goal = ctx.position;
        if !self.mover.airborne && (goal[0] != 0.0 || goal[1] != 0.0 || goal[2] != 0.0) {
            ctx.finder.update_goal(&self.mover, goal, self.mover.layer);
            if let Some(g) = ctx.finder.goal_position(&self.mover) {
                goal = g;
                if ctx.now <= 1 {
                    ctx.set_position = Some(goal);
                }
                ctx.finder.update_goal(&self.mover, goal, self.mover.layer);
            }
        }
        self.goal_type = GoalType::None;
    }

    // ---- AIMoveToState -------------------------------------------------------
    /// AIMoveToState::onEnter (no goal object) on the AI_MOVE_TO state instance.
    pub fn enter_move_to(&mut self, st: &mut MoveState, ctx: &mut Ctx, goal: [f32; 3]) -> i32 {
        self.enter_move_with(st, ctx, goal, true)
    }
    /// AIInternalMoveToState::onEnter for a subclass state with its own goal and
    /// setAdjustsDestination choice (dock approach/entry/exit states).
    pub fn enter_move_with(
        &mut self,
        st: &mut MoveState,
        ctx: &mut Ctx,
        goal: [f32; 3],
        adjusts: bool,
    ) -> i32 {
        st.adjusts_destination = adjusts;
        st.goal = goal;
        st.on_enter(self, ctx, &mut PlainRepath)
    }
    /// AIGuardReturnState::onEnter: the goal is adjusted once here and again by the
    /// internal move state's onEnter.
    pub fn enter_guard_return(&mut self, st: &mut MoveState, ctx: &mut Ctx, goal: [f32; 3]) -> i32 {
        let mut adjusted = goal;
        if !self.mover.airborne {
            ctx.finder.adjust_destination(
                &self.mover,
                ctx.units,
                ctx.position,
                &mut adjusted,
                None,
            );
        }
        self.enter_move_with(st, ctx, adjusted, true)
    }
    pub fn update_move_to(&mut self, st: &mut MoveState, ctx: &mut Ctx) -> i32 {
        st.update(self, ctx, &mut PlainRepath)
    }

    // ---- AIFollowWaypointPathState --------------------------------------------
    /// AIFollowWaypointPathState::onEnter after computeGoal: the internal move
    /// state's onEnter, the group speed and extra path distance, then the last
    /// segment's own destination adjustment.
    #[allow(clippy::too_many_arguments)]
    pub fn enter_waypoint(
        &mut self,
        st: &mut MoveState,
        ctx: &mut Ctx,
        goal: [f32; 3],
        adjusts: bool,
        last: bool,
        speed: f32,
        extra: f32,
    ) -> i32 {
        st.goal = goal;
        st.adjusts_destination = adjusts;
        let ret = st.on_enter(self, ctx, &mut PlainRepath);
        self.desired_speed = speed;
        self.path_extra_distance = extra;
        st.adjusts_destination = last && !self.mover.airborne;
        if st.adjusts_destination
            && !self.precise_air_movement
            && !self.ultra_accurate
            && !self.rider8
        {
            let mut goal = st.goal;
            if !ctx
                .finder
                .adjust_destination(&self.mover, ctx.units, ctx.position, &mut goal, None)
            {
                return crate::state_machine::FAILURE;
            }
            st.goal = goal;
            let layer = ctx.finder.layer_for_destination(goal);
            ctx.finder.update_goal(&self.mover, goal, layer);
        }
        ret
    }
    /// AIFollowWaypointPathState::update's move to a new waypoint: computeGoal, the
    /// last segment's destination adjustment, friend_startingMove and computePath.
    pub fn retarget_waypoint(
        &mut self,
        st: &mut MoveState,
        ctx: &mut Ctx,
        goal: [f32; 3],
        adjusts: bool,
        extra: f32,
    ) -> bool {
        st.goal = goal;
        st.adjusts_destination = adjusts;
        self.path_extra_distance = extra;
        if adjusts && !self.mover.airborne {
            let mut goal = st.goal;
            if !ctx
                .finder
                .adjust_destination(&self.mover, ctx.units, ctx.position, &mut goal, None)
            {
                return false;
            }
            st.goal = goal;
        }
        self.starting_move();
        PlainRepath.compute_path(st, self, ctx);
        if adjusts {
            let layer = ctx.finder.layer_for_destination(st.goal);
            ctx.finder.update_goal(&self.mover, st.goal, layer);
        }
        true
    }
    /// AIAttackFollowWaypointPathState's repath after an attack: computeGoal and
    /// computePath.
    pub fn repath_waypoint(
        &mut self,
        st: &mut MoveState,
        ctx: &mut Ctx,
        goal: [f32; 3],
        adjusts: bool,
        extra: f32,
    ) {
        st.goal = goal;
        st.adjusts_destination = adjusts;
        self.path_extra_distance = extra;
        PlainRepath.compute_path(st, self, ctx);
    }

    // ---- AIFollowWaypointPathExactState ---------------------------------------
    /// AIFollowWaypointPathExactState::onEnter: through units, no destination
    /// adjustment, the internal move state's onEnter, then `setPathFromWaypoint`'s
    /// preset path (no longer waiting for one), the locomotor allowed off the map and
    /// the group speed.
    pub fn enter_exact(
        &mut self,
        st: &mut MoveState,
        ctx: &mut Ctx,
        goal: [f32; 3],
        path: Path,
        speed: f32,
    ) -> i32 {
        self.mover.can_path_through_units = true;
        st.adjusts_destination = false;
        st.goal = goal;
        let ret = st.on_enter(self, ctx, &mut PlainRepath);
        self.destroy_path();
        self.path = Some(path);
        self.waiting_for_path = false;
        self.precise_air_movement = true;
        self.desired_speed = speed;
        ret
    }
    /// AIFollowWaypointPathExactState::update.
    pub fn update_exact(&mut self, st: &mut MoveState, ctx: &mut Ctx) -> i32 {
        self.mover.can_path_through_units = true;
        st.update(self, ctx, &mut PlainRepath)
    }
    /// AIFollowWaypointPathExactState::onExit.
    pub fn exit_exact(&mut self, st: &mut MoveState) {
        st.on_exit(self);
        self.mover.can_path_through_units = false;
        self.precise_air_movement = false;
    }

    // ---- AIMoveOutOfTheWayState ----------------------------------------------
    /// `friend_setPath` with a hand-built path, then AIMoveOutOfTheWayState::onEnter:
    /// adjust the destination toward the path's last node and move along the path.
    pub fn enter_out_of_the_way(&mut self, st: &mut MoveState, ctx: &mut Ctx, path: Path) -> i32 {
        self.destroy_path();
        st.goal = path.last().pos;
        self.path = Some(path);
        st.adjusts_destination = true;
        st.on_enter(self, ctx, &mut OutOfTheWayRepath)
    }
    pub fn update_out_of_the_way(&mut self, st: &mut MoveState, ctx: &mut Ctx) -> i32 {
        st.update(self, ctx, &mut OutOfTheWayRepath)
    }
    /// AIMoveOutOfTheWayState::onExit.
    pub fn exit_out_of_the_way(&mut self, st: &mut MoveState) {
        st.on_exit(self);
        self.destroy_path();
        self.mover.can_path_through_units = false;
    }

    // ---- attack paths -------------------------------------------------------
    pub fn is_attack_path(&self) -> bool {
        self.is_attack_path
    }
    /// The victim of a pending attack-path request.
    pub fn requested_victim(&self) -> Option<u32> {
        (self.is_attack_path && self.requested_victim != 0).then_some(self.requested_victim)
    }
    /// AIUpdateInterface::requestAttackPath.
    fn request_attack_path(&mut self, ctx: &mut Ctx, victim: u32, position: [f32; 3]) {
        self.requested_destination = position;
        self.requested_victim = victim;
        self.is_approach_path = false;
        self.is_safe_path = false;
        self.is_attack_path = true;
        self.waiting_for_path = true;
        if self.path_timestamp > ctx.now.wrapping_sub(3) {
            self.set_queue_for_path_time(ctx, 2 * LOGICFRAMES_PER_SECOND);
            self.goal_type = GoalType::None;
            return;
        }
        ctx.finder.queue_for_path(self.mover.id);
    }
    /// AIUpdateInterface::requestSafePath: a path away from `repulsor` and the one
    /// before it.
    fn request_safe_path(&mut self, ctx: &mut Ctx, repulsor: u32, radius: f32) {
        if repulsor != self.repulsors[0] {
            self.repulsors[1] = self.repulsors[0];
        }
        self.repulsors[0] = repulsor;
        self.safe_radius = radius;
        self.final_goal = false;
        self.is_attack_path = false;
        self.requested_victim = 0;
        self.is_approach_path = false;
        self.is_safe_path = true;
        self.waiting_for_path = true;
        if self.path_timestamp > ctx.now.wrapping_sub(3) {
            self.set_queue_for_path_time(ctx, 2 * LOGICFRAMES_PER_SECOND);
            return;
        }
        ctx.finder.queue_for_path(self.mover.id);
    }
    /// AIUpdateInterface::computeAttackPath for a land-bound weapon.
    fn compute_attack_path(&mut self, ctx: &mut Ctx, target: &AttackTarget) -> bool {
        if self.path_timestamp >= ctx.now.wrapping_sub(2)
            && self.path.is_some()
            && self.blocked_and_stuck
        {
            self.set_ignore_collision_time(ctx.now, 2 * LOGICFRAMES_PER_SECOND);
            self.blocked_frames = 0;
            self.blocked = false;
            self.blocked_and_stuck = false;
            return true;
        }
        // Only ground movement checks the view (`isDoingGroundMovement`).
        if target.within_range
            && (self.mover.airborne
                || !target.query.checks_view()
                || !ctx.finder.attack_view_blocked(&target.query, ctx.position))
        {
            self.destroy_path();
            return true;
        }
        if target.query.is_contact() {
            // The approach lets a contact weapon run into its victim's position.
            let goal = target.center;
            self.destroy_path();
            self.no_slow_down = true;
            let ok = self.compute_path(ctx, goal);
            let Some(path) = &mut self.path else {
                return false;
            };
            let last = path.last().pos;
            let (dx, dy) = (goal[0] - last[0], goal[1] - last[1]);
            if dx * dx + dy * dy < (3.0 * CELL) * (3.0 * CELL) {
                path.update_last_node(goal, ctx.finder.layer_for_destination(goal));
            }
            let last = path.last().pos;
            let (dx, dy) = (ctx.position[0] - last[0], ctx.position[1] - last[1]);
            if dx * dx + dy * dy < CELL * CELL {
                // Very short path: the goal cannot be reached.
                self.destroy_path();
                return false;
            }
            return ok;
        }
        // Airborne objects that can fly do not pathfind: a one-leg path to the approach
        // target (every ported flying locomotor is HOVER, which adjusts destinations).
        let above_terrain =
            ctx.position[2] > ctx.finder.ground_height(ctx.position[0], ctx.position[1]);
        if self.mover.airborne && above_terrain {
            // Too close for the minimum range: retreat to the far side, clipped
            // inside the map (computeApproachTarget's clipToTerrainExtent).
            let mut approach = target
                .query
                .approach_target(ctx.position)
                .unwrap_or_else(|| {
                    let mut p = target
                        .query
                        .retreat_target(ctx.position, target.orientation);
                    ctx.finder.clip_to_terrain_extent(&mut p);
                    p
                });
            let mover = self.mover;
            ctx.finder
                .adjust_aircraft_target_destination(&mover, &target.query, &mut approach);
            if let Some(p) = &self.path
                && let Some(close) = p.nodes.first().and_then(|n| n.next_optimized)
                && p.nodes[close].next_optimized.is_none()
            {
                let goal = p.nodes[close].pos;
                let (dx, dy) = (approach[0] - goal[0], approach[1] - goal[1]);
                if dx * dx + dy * dy < 0.25 {
                    return true;
                }
            }
            self.destroy_path();
            self.path = Some(Path::quick(ctx.position, self.mover.layer, approach));
            self.path_timestamp = ctx.now;
            self.blocked_frames = 0;
            self.blocked_and_stuck = false;
            return true;
        }
        self.destroy_path();
        let mover = self.mover;
        ctx.finder.set_ignore_obstacle(mover.ignored_obstacle);
        self.path = ctx
            .finder
            .find_attack_path(&mover, ctx.units, ctx.position, &target.query);
        if let Some(path) = &self.path {
            let goal = path.last().pos;
            if !target.query.goal_within_range(goal) {
                let (dx, dy, dz) = (
                    goal[0] - ctx.position[0],
                    goal[1] - ctx.position[1],
                    goal[2] - ctx.position[2],
                );
                if (dx * dx + dy * dy + dz * dz).sqrt() < 3.0 * CELL {
                    // No firing spot nearby: unstack with a closest path to where we are.
                    self.destroy_path();
                    let mut to = ctx.position;
                    ctx.finder
                        .adjust_destination(&mover, ctx.units, ctx.position, &mut to, None);
                    self.path = ctx.finder.find_closest_path(
                        &mover,
                        ctx.units,
                        ctx.position,
                        &mut to,
                        false,
                        0.2,
                    );
                }
                if self.path.is_none() {
                    return false;
                }
            }
            let path = self.path.as_ref().unwrap();
            let last = path.last();
            let (goal, layer, blocked) = (last.pos, last.layer, path.blocked_by_ally);
            ctx.finder.update_goal(&mover, goal, layer);
            if blocked {
                self.move_allies(ctx);
            }
        }
        // An early `return false` above leaves the ignore ID set, as the original does.
        ctx.finder.set_ignore_obstacle(0);
        self.path_timestamp = ctx.now;
        self.blocked_frames = 0;
        self.blocked_and_stuck = false;
        self.path.is_some()
    }
}

/// The current weapon/victim inputs of attack movement for one callback chain.
#[derive(Debug, Clone, Copy)]
pub struct AttackTarget {
    pub victim: u32,
    /// The goal object still exists (isGoalObjectDestroyed is false).
    pub exists: bool,
    pub query: AttackQuery,
    /// Weapon::isWithinAttackRange from the attacker's current position.
    pub within_range: bool,
    /// Weapon::hasLeechRange: the attack has unlimited range and stays on its victim.
    pub leech: bool,
    /// The victim's getCenterPosition (requestAttackPath's destination).
    pub center: [f32; 3],
    /// The attacker's orientation (`computeApproachTarget`'s retreat).
    pub orientation: f32,
    /// The victim is KINDOF_IMMOBILE (a following approach stops at it).
    pub victim_immobile: bool,
    /// AIAttackAimAtTargetState::m_canTurnInPlace: the current locomotor's MinSpeed
    /// is zero (a jet's WINGS cannot turn in place).
    pub turn_in_place: bool,
    /// cannotPossiblyAttackObject for the ported cases: the victim is
    /// OBJECT_STATUS_MASKED (getAbleToAttackSpecificObject is not possible).
    pub cannot_attack: bool,
    /// AIAttackPursueTargetState's inputs (the attack machine clears `can_pursue`
    /// and `squish` unless the current weapon is on a turning turret).
    pub pursuit: Pursuit,
}

/// canPursue, wantToSquishTarget and the pursuit's speed match for one victim.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pursuit {
    /// canPursue without its turret test: the victim has physics and either a
    /// computer player's attacker can crush it (AICrushesInfantry), or it is
    /// outside the weapon's minimum range and moving away slower than the
    /// attacker's locomotor speed but faster than a tenth of it.
    pub can_pursue: bool,
    /// wantToSquishTarget without its turret test: a computer player's attacker that
    /// can crush or squish an uncontained victim and is not
    /// KINDOF_DONT_AUTO_CRUSH_INFANTRY (AICrushesInfantry).
    pub squish: bool,
    /// canCrushOrSquish: the pursuit runs at full speed.
    pub crush: bool,
    /// The victim's PhysicsBehavior getForwardSpeed2D (0 without physics).
    pub victim_speed: f32,
    pub victim_physics: bool,
}

/// AIInternalMoveToState fields; each move-type state owns one instance.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct MoveState {
    pub goal: [f32; 3],
    path_goal: [f32; 3],
    waiting: bool,
    try_one_more_repath: bool,
    path_timestamp: u32,
    blocked_repath_timestamp: u32,
    adjusts_destination: bool,
}
impl MoveState {
    /// `AIInternalMoveToState::forceRepath`.
    pub fn force_repath(&mut self) {
        self.path_goal = [-100.0; 3];
        self.path_timestamp = 0u32.wrapping_sub(MIN_REPATH_TIME);
    }
    /// `m_pathGoalPosition`.
    pub fn path_goal(&self) -> [f32; 3] {
        self.path_goal
    }
    pub fn hash_state(&self, crc: &mut Crc) {
        let mut word = |v: u32| crc.update(&v.to_le_bytes());
        for p in [self.goal, self.path_goal] {
            p.iter().for_each(|v| word(v.to_bits()));
        }
        for v in [
            self.waiting,
            self.try_one_more_repath,
            self.adjusts_destination,
        ] {
            word(v as u32);
        }
        word(self.path_timestamp);
        word(self.blocked_repath_timestamp);
    }
    /// AIInternalMoveToState::onEnter.
    fn on_enter(&mut self, m: &mut Motion, ctx: &mut Ctx, repath: &mut dyn Repath) -> i32 {
        self.waiting = m.waiting_for_path;
        if m.immobile {
            return crate::state_machine::FAILURE;
        }
        // Locomotor::startMove: the donut timer restarts (applied by the locomotor run).
        m.move_started = ctx.now;
        self.try_one_more_repath = true;
        m.starting_move();
        // A motive physics object would set MOVING/CLIMBING (presentation only).
        if self.adjusts_destination && !m.precise_air_movement && !m.ultra_accurate && !m.rider8 {
            let mut goal = self.goal;
            if !ctx
                .finder
                .adjust_destination(&m.mover, ctx.units, ctx.position, &mut goal, None)
            {
                goal = ctx
                    .finder
                    .snap_closest_goal_position(&m.mover, ctx.units, goal);
            }
            self.goal = goal;
            let layer = ctx.finder.layer_for_destination(goal);
            ctx.finder.update_goal(&m.mover, goal, layer);
        }
        if !repath.compute_path(self, m, ctx) {
            m.ending_move();
            return crate::state_machine::FAILURE;
        }
        m.path_extra_distance = 0.0;
        m.desired_speed = FAST_AS_POSSIBLE;
        m.move_sounds = m.move_sounds.wrapping_add(1);
        crate::state_machine::CONTINUE
    }
    /// AIInternalMoveToState::onExit (no ultra-accurate locomotors).
    pub fn on_exit(&mut self, m: &mut Motion) {
        m.ending_move();
    }
    /// AIInternalMoveToState::update.
    fn update(&mut self, m: &mut Motion, ctx: &mut Ctx, repath: &mut dyn Repath) -> i32 {
        use crate::state_machine::{CONTINUE, FAILURE, SUCCESS};
        if self.waiting {
            self.path_timestamp = ctx.now;
            if m.waiting_for_path {
                return CONTINUE;
            }
            let Some(path) = &m.path else {
                return FAILURE;
            };
            self.waiting = false;
            self.path_goal = self.goal;
            if self.adjusts_destination {
                let last = path.last();
                let (pos, layer) = (last.pos, last.layer);
                ctx.finder.update_goal(&m.mover, pos, layer);
            } else {
                ctx.finder.remove_goal(&m.mover);
            }
            if !m.retry_path {
                self.try_one_more_repath = false;
            }
        }
        let mut force_recompute = m.path.is_none();
        if m.blocked_and_stuck || m.blocked_frames > 2 * LOGICFRAMES_PER_SECOND {
            force_recompute = true;
            self.blocked_repath_timestamp = ctx.now;
        }
        // Model condition: MOVING unless blocked > 1/4 second; an unblocked mover on
        // an unpinched cliff cell also CLIMBs (kept when it stops there), or
        // RAPPELs while its locomotor moves backwards (the condition flags).
        m.model_moving = m.blocked_frames <= LOGICFRAMES_PER_SECOND / 4;
        if m.model_moving {
            let cell = [
                (ctx.position[0] / CELL) as i32,
                (ctx.position[1] / CELL) as i32,
            ];
            m.climbing = ctx
                .finder
                .cell_kind(cell[0], cell[1])
                .is_some_and(|(kind, pinched)| kind == crate::pathfinding::CELL_CLIFF && !pinched);
        }
        if m.path.is_some() {
            m.goal_type = GoalType::OnPath;
        }
        if force_recompute || ctx.now.wrapping_sub(self.path_timestamp) > MIN_REPATH_TIME {
            let same = is_same_position(ctx.position, self.path_goal, self.goal);
            if force_recompute || !same {
                if !repath.compute_path(self, m, ctx) {
                    return FAILURE;
                }
                if m.path.is_some() {
                    m.goal_type = GoalType::OnPath;
                } else {
                    return CONTINUE;
                }
            }
        }
        let distance = m.distance_to_goal(ctx);
        if distance < m.close_enough {
            if !m.mover.airborne {
                // isDoingGroundMovement
                let goal = m.path.as_ref().map_or(self.goal, |p| p.last().pos);
                let (dx, dy) = (ctx.position[0] - goal[0], ctx.position[1] - goal[1]);
                if (dx * dx + dy * dy).sqrt() > 4.0 * CELL {
                    return CONTINUE;
                }
            }
            if self.adjusts_destination {
                m.goal_type = GoalType::None;
            }
            return SUCCESS;
        }
        CONTINUE
    }
}

/// AIStates.cpp isSamePosition: 2D, tolerance (distance/10) squared.
fn is_same_position(ours: [f32; 3], prev: [f32; 3], cur: [f32; 3]) -> bool {
    let diff = [cur[0] - prev[0], cur[1] - prev[1]];
    let to = [cur[0] - ours[0], cur[1] - ours[1]];
    let tolerance = (to[0] * to[0] + to[1] * to[1]) * (1.0 / (10.0 * 10.0));
    diff[0] * diff[0] + diff[1] * diff[1] <= tolerance
}

/// The virtual computePath of AIInternalMoveToState subclasses.
trait Repath {
    fn compute_path(&mut self, st: &mut MoveState, m: &mut Motion, ctx: &mut Ctx) -> bool;
}
/// AIInternalMoveToState::computePath.
struct PlainRepath;
impl Repath for PlainRepath {
    fn compute_path(&mut self, st: &mut MoveState, m: &mut Motion, ctx: &mut Ctx) -> bool {
        st.waiting = true;
        m.request_path(ctx, st.goal, st.adjusts_destination);
        m.starting_move();
        true
    }
}

/// AIMoveOutOfTheWayState::computePath: keep the existing path (when stuck, path
/// through units instead).
struct OutOfTheWayRepath;
impl Repath for OutOfTheWayRepath {
    fn compute_path(&mut self, st: &mut MoveState, m: &mut Motion, _ctx: &mut Ctx) -> bool {
        st.waiting = true;
        if m.blocked_and_stuck {
            m.mover.can_path_through_units = true;
        }
        true
    }
}

/// AIAttackApproachTargetState (attacking an object, non-turret, non-contact weapon) with its own AIInternalMoveToState instance.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Approach {
    st: MoveState,
    fields: ApproachFields,
}
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct ApproachFields {
    prev_victim: [f32; 3],
    approach_timestamp: u32,
    stop_if_in_range: bool,
}
/// AIAttackApproachTargetState MIN_RECOMPUTE_TIME.
const MIN_RECOMPUTE_TIME: u32 = 10;
struct ApproachRepath<'a> {
    f: &'a mut ApproachFields,
    target: &'a AttackTarget,
}
impl Repath for ApproachRepath<'_> {
    fn compute_path(&mut self, st: &mut MoveState, m: &mut Motion, ctx: &mut Ctx) -> bool {
        let mut force = m.blocked_and_stuck;
        if st.waiting {
            return true;
        }
        if !force && m.path.is_none() && !m.waiting_for_path {
            force = true;
        }
        if !force && ctx.now.wrapping_sub(self.f.approach_timestamp) < MIN_RECOMPUTE_TIME {
            return true;
        }
        self.f.approach_timestamp = ctx.now;
        if self.target.query.victim.is_none() {
            // AIAttackApproachTargetState::computePath: a fixed position only
            // repaths when forced, and still uses computeAttackPath for min range.
            st.adjusts_destination = true;
            self.f.stop_if_in_range = false;
            st.goal = self.target.center;
            if force {
                st.waiting = true;
                m.request_attack_path(ctx, 0, st.goal);
            }
            return true;
        }
        let victim = self.target.query.victim.unwrap().position;
        if !force && is_same_position(ctx.position, self.f.prev_victim, victim) {
            return true;
        }
        self.f.prev_victim = victim;
        if self.target.pursuit.can_pursue {
            return false; // break out, and do the pursuit state
        }
        st.adjusts_destination = true;
        if self.target.query.is_contact() {
            // Pathfind into the victim without slowing down.
            m.mover.ignored_obstacle = self.target.victim;
            st.adjusts_destination = false;
            m.path_extra_distance = 10.0 * CELL;
        }
        st.goal = self.f.prev_victim;
        st.waiting = true;
        m.request_attack_path(ctx, self.target.victim, self.target.center);
        self.f.stop_if_in_range = false;
        true
    }
}
impl Approach {
    pub fn hash_state(&self, crc: &mut Crc) {
        self.st.hash_state(crc);
        self.fields
            .prev_victim
            .iter()
            .for_each(|v| crc.update(&v.to_bits().to_le_bytes()));
        crc.update(&self.fields.approach_timestamp.to_le_bytes());
        crc.update(&[self.fields.stop_if_in_range as u8]);
    }
    /// The approach view-blocked test (ground movement, victim not above terrain).
    fn in_clear_range(m: &Motion, ctx: &mut Ctx, target: &AttackTarget) -> bool {
        target.within_range
            && (m.mover.airborne
                || !target.query.checks_view()
                || !ctx.finder.attack_view_blocked(&target.query, ctx.position))
    }
    pub fn on_enter(
        &mut self,
        m: &mut Motion,
        ctx: &mut Ctx,
        target: &AttackTarget,
        from_ai: bool,
        no_air_chase: bool,
        mobile: bool,
    ) -> i32 {
        use crate::state_machine::{FAILURE, SUCCESS};
        if !target.exists {
            return SUCCESS; // already killed victim
        }
        self.fields.prev_victim = [0.0; 3];
        self.fields.approach_timestamp = 0u32.wrapping_sub(MIN_RECOMPUTE_TIME);
        if Self::in_clear_range(m, ctx, target) {
            return SUCCESS;
        }
        if from_ai && !target.query.is_contact() {
            // Human, non-contact weapon, !isAllowedToChase, not GUARD_RETALIATE:
            // original AIAttackApproachTargetState fails instead of pursuing.
            return FAILURE;
        }
        if no_air_chase {
            return FAILURE;
        }
        if target.pursuit.can_pursue {
            return SUCCESS; // break out, and do the pursuit state
        }
        // computePath: an object that is not mobile cannot approach.
        if !mobile {
            return FAILURE;
        }
        let mut repath = ApproachRepath {
            f: &mut self.fields,
            target,
        };
        if !repath.compute_path(&mut self.st, m, ctx) {
            return FAILURE;
        }
        self.st.adjusts_destination = false;
        let ret = self.st.on_enter(m, ctx, &mut repath);
        self.st.adjusts_destination = true;
        ret
    }
    pub fn update(&mut self, m: &mut Motion, ctx: &mut Ctx, target: &AttackTarget) -> i32 {
        use crate::state_machine::{CONTINUE, FAILURE, SUCCESS};
        if !target.exists {
            return FAILURE; // notifyVictimIsDead
        }
        self.fields.stop_if_in_range = !m.is_attack_path;
        if target.query.is_contact() && target.within_range {
            return SUCCESS;
        }
        if self.fields.stop_if_in_range && Self::in_clear_range(m, ctx, target) {
            return SUCCESS;
        }
        let mut repath = ApproachRepath {
            f: &mut self.fields,
            target,
        };
        if !repath.compute_path(&mut self.st, m, ctx) {
            return SUCCESS;
        }
        let code = self.st.update(m, ctx, &mut repath);
        if code != CONTINUE {
            return SUCCESS; // state failure would exit the attack
        }
        code
    }
    pub fn on_exit(&mut self, m: &mut Motion, ctx: &mut Ctx) {
        self.st.on_exit(m);
        m.mover.ignored_obstacle = 0;
        // isDoingGroundMovement: snap onto the goal when within an eighth of a cell.
        let (dx, dy) = (
            self.st.goal[0] - ctx.position[0],
            self.st.goal[1] - ctx.position[1],
        );
        if dx * dx + dy * dy < CELL * CELL * 0.125 {
            ctx.set_position = Some(self.st.goal);
        }
    }
}

/// AIAttackPursueTargetState: a turreted attacker follows a victim moving away
/// along an ordinary path to it, matching its speed once in range, with its own
/// AIInternalMoveToState instance.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Pursue {
    st: MoveState,
    fields: PursueFields,
}
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct PursueFields {
    prev_victim: [f32; 3],
    approach_timestamp: u32,
}
struct PursueRepath<'a> {
    f: &'a mut PursueFields,
    target: &'a AttackTarget,
}
impl Repath for PursueRepath<'_> {
    /// AIAttackPursueTargetState::computePath.
    fn compute_path(&mut self, st: &mut MoveState, m: &mut Motion, ctx: &mut Ctx) -> bool {
        if m.immobile || m.blocked_and_stuck {
            return false;
        }
        if st.waiting {
            return true;
        }
        let force = m.path.is_none() && !m.waiting_for_path;
        if !force && ctx.now.wrapping_sub(self.f.approach_timestamp) < MIN_RECOMPUTE_TIME {
            return true;
        }
        self.f.approach_timestamp = ctx.now;
        let Some(victim) = self.target.query.victim else {
            return false;
        };
        if !force && is_same_position(ctx.position, self.f.prev_victim, victim.position) {
            return true;
        }
        if !self.target.pursuit.can_pursue {
            return false;
        }
        self.f.prev_victim = victim.position;
        st.adjusts_destination = true;
        st.goal = self.f.prev_victim;
        st.waiting = true;
        m.request_path(ctx, st.goal, false);
        true
    }
}
impl Pursue {
    pub fn hash_state(&self, crc: &mut Crc) {
        self.st.hash_state(crc);
        self.fields
            .prev_victim
            .iter()
            .for_each(|v| crc.update(&v.to_bits().to_le_bytes()));
        crc.update(&self.fields.approach_timestamp.to_le_bytes());
    }
    /// AIAttackPursueTargetState::onEnter: success passes on to the approach.
    pub fn on_enter(
        &mut self,
        m: &mut Motion,
        ctx: &mut Ctx,
        target: &AttackTarget,
        from_ai: bool,
    ) -> i32 {
        use crate::state_machine::SUCCESS;
        if !target.exists || target.query.victim.is_none() {
            return SUCCESS;
        }
        self.st.adjusts_destination = false;
        // A human player's auto-acquired attack does not chase.
        if from_ai {
            return SUCCESS;
        }
        self.fields.prev_victim = [0.0; 3];
        self.fields.approach_timestamp = 0u32.wrapping_sub(MIN_RECOMPUTE_TIME);
        // canPursue (which needs a turret: non-turreted weapons can't fire on the run).
        if !target.pursuit.can_pursue {
            return SUCCESS;
        }
        let mut repath = PursueRepath {
            f: &mut self.fields,
            target,
        };
        if !repath.compute_path(&mut self.st, m, ctx) {
            return SUCCESS;
        }
        self.st.on_enter(m, ctx, &mut repath)
    }
    /// AIAttackPursueTargetState::updateInternal.
    pub fn update(&mut self, m: &mut Motion, ctx: &mut Ctx, target: &AttackTarget) -> i32 {
        use crate::state_machine::{CONTINUE, FAILURE, SUCCESS};
        if !target.exists {
            return FAILURE; // notifyVictimIsDead
        }
        let mut repath = PursueRepath {
            f: &mut self.fields,
            target,
        };
        if !repath.compute_path(&mut self.st, m, ctx) {
            return FAILURE;
        }
        let code = self.st.update(m, ctx, &mut repath);
        if code != CONTINUE {
            return SUCCESS; // state failure would exit the attack
        }
        // Match the victim's speed once it is in clear range.
        let p = target.pursuit;
        if Approach::in_clear_range(m, ctx, target) && p.victim_physics {
            let mut speed = p.victim_speed;
            if target.query.goal_within_range(ctx.position) {
                speed *= 0.95;
            }
            if p.crush {
                speed = FAST_AS_POSSIBLE;
            }
            m.desired_speed = speed;
        } else {
            m.desired_speed = FAST_AS_POSSIBLE;
        }
        code
    }
    pub fn on_exit(&mut self, m: &mut Motion) {
        self.st.on_exit(m);
    }
}

// AIFollowPathState: its internal move state and retry counter persist between commands.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Follow {
    st: MoveState,
    index: usize,
    retries: i32,
    /// setAdjustFinalDestination (false for jet takeoffs and landings).
    adjust_final: bool,
}
impl Follow {
    /// The path point being moved to (`m_index`).
    pub fn index(&self) -> usize {
        self.index
    }
}
impl Default for Follow {
    fn default() -> Self {
        let st = MoveState {
            adjusts_destination: true,
            ..Default::default()
        };
        Self {
            st,
            index: 0,
            retries: 10,
            adjust_final: true,
        }
    }
}
impl Follow {
    pub fn hash_state(&self, crc: &mut Crc) {
        self.st.hash_state(crc);
        crc.update(&(self.index as u32).to_le_bytes());
        crc.update(&self.retries.to_le_bytes());
    }
    fn segment(&mut self, m: &mut Motion, path: &[[f32; 3]]) {
        if let Some(next) = path.get(self.index + 1) {
            let p = path[self.index];
            let dx = next[0] - p[0];
            let dy = next[1] - p[1];
            let mut offset = (dx * dx + dy * dy).sqrt();
            if path.get(self.index + 2).is_some() {
                offset += 4.0 * CELL;
            }
            m.path_extra_distance = offset;
            self.st.adjusts_destination = false;
        } else {
            self.st.adjusts_destination = self.adjust_final;
        }
    }
    /// AIFollowPathState::onEnter after setAdjustsDestination(`adjusts`) and
    /// setAdjustFinalDestination(`adjust_final`).
    pub fn enter_with(
        &mut self,
        m: &mut Motion,
        ctx: &mut Ctx,
        path: &[[f32; 3]],
        adjusts: bool,
        adjust_final: bool,
    ) -> i32 {
        self.adjust_final = adjust_final;
        self.st.adjusts_destination = adjusts;
        self.index = 0;
        let Some(&goal) = path.first() else {
            return crate::state_machine::FAILURE;
        };
        self.st.goal = goal;
        let result = self.st.on_enter(m, ctx, &mut PlainRepath);
        self.segment(m, path);
        if path.len() == 1 {
            m.path_extra_distance = 0.0;
        }
        result
    }
    /// AIFollowPathState::onEnter; `exit_production` is AI_FOLLOW_EXITPRODUCTION_PATH,
    /// which may path through units and does not adjust the first goal.
    pub fn enter(
        &mut self,
        m: &mut Motion,
        ctx: &mut Ctx,
        path: &[[f32; 3]],
        exit_production: bool,
    ) -> i32 {
        self.index = 0;
        let Some(&goal) = path.first() else {
            return crate::state_machine::FAILURE;
        };
        self.st.goal = goal;
        m.exit_production = exit_production;
        if exit_production {
            m.mover.can_path_through_units = true;
            self.st.adjusts_destination = false;
        }
        let result = self.st.on_enter(m, ctx, &mut PlainRepath);
        self.segment(m, path);
        if path.len() == 1 {
            m.path_extra_distance = 0.0;
        }
        result
    }
    pub fn update(
        &mut self,
        m: &mut Motion,
        ctx: &mut Ctx,
        path: &[[f32; 3]],
        goal: &mut [f32; 3],
    ) -> i32 {
        use crate::state_machine::{CONTINUE, FAILURE, SUCCESS};
        *goal = self.st.goal;
        let status = self.st.update(m, ctx, &mut PlainRepath);
        if status != SUCCESS && status != FAILURE {
            return status;
        }
        if status == FAILURE && self.retries > 0 {
            self.retries -= 1;
        } else {
            self.index += 1;
        }
        while let Some(p) = path.get(self.index) {
            let dx = p[0] - ctx.position[0];
            let dy = p[1] - ctx.position[1];
            if dx * dx + dy * dy >= CELL * CELL {
                break;
            }
            self.index += 1;
        }
        m.mover.ignored_obstacle = 0;
        let Some(&pos) = path.get(self.index) else {
            return SUCCESS;
        };
        m.starting_move();
        self.st.goal = pos;
        self.segment(m, path);
        // m_adjustFinal && isDoingGroundMovement(): flyers never adjust their goal.
        self.st.adjusts_destination &= !m.mover.airborne;
        if self.st.adjusts_destination {
            if !ctx.finder.adjust_destination(
                &m.mover,
                ctx.units,
                ctx.position,
                &mut self.st.goal,
                None,
            ) {
                return FAILURE;
            }
            let layer = ctx.finder.layer_for_destination(self.st.goal);
            ctx.finder.update_goal(&m.mover, self.st.goal, layer);
        }
        PlainRepath.compute_path(&mut self.st, m, ctx);
        CONTINUE
    }
    pub fn exit(&mut self, m: &mut Motion) {
        self.st.on_exit(m);
        m.mover.can_path_through_units = false;
        m.exit_production = false;
    }
}
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Tighten {
    st: MoveState,
    repaths: i32,
    check: bool,
}
struct TightenRepath<'a>(&'a mut i32);
impl Repath for TightenRepath<'_> {
    fn compute_path(&mut self, st: &mut MoveState, m: &mut Motion, ctx: &mut Ctx) -> bool {
        if m.blocked_and_stuck {
            if *self.0 <= 0 {
                return false;
            }
            *self.0 -= 1;
            st.waiting = true;
            m.request_path(ctx, st.goal, true);
        }
        true
    }
}
impl Tighten {
    pub fn hash_state(&self, crc: &mut Crc) {
        self.st.hash_state(crc);
        crc.update(&self.repaths.to_le_bytes());
        crc.update(&[self.check as u8]);
    }
    pub fn enter(&mut self, m: &mut Motion, ctx: &mut Ctx, goal: [f32; 3]) -> i32 {
        self.st.adjusts_destination = false;
        self.repaths = 1;
        self.check = true;
        ctx.finder.remove_goal(&m.mover);
        self.st.goal = goal;
        m.requested_destination = goal;
        m.final_goal = true;
        m.is_attack_path = false;
        m.requested_victim = 0;
        m.is_approach_path = true;
        m.is_safe_path = false;
        m.waiting_for_path = true;
        if m.path_timestamp > ctx.now.wrapping_sub(3) {
            m.set_queue_for_path_time(ctx, 60);
        } else {
            ctx.finder.queue_for_path(m.mover.id);
        }
        self.st
            .on_enter(m, ctx, &mut TightenRepath(&mut self.repaths))
    }
    pub fn update(&mut self, m: &mut Motion, ctx: &mut Ctx) -> i32 {
        if self.check && m.path.is_some() && !m.waiting_for_path {
            self.st.adjusts_destination = true;
            self.check = false;
        }
        self.st
            .update(m, ctx, &mut TightenRepath(&mut self.repaths))
    }
    pub fn exit(&mut self, m: &mut Motion) {
        self.st.on_exit(m);
    }
}

/// AIMoveAwayFromRepulsorsState: follow a safe path, never repathing.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct MoveAway {
    st: MoveState,
    repaths: i32,
    check: bool,
}
struct MoveAwayRepath<'a>(&'a mut i32);
impl Repath for MoveAwayRepath<'_> {
    fn compute_path(&mut self, _st: &mut MoveState, _m: &mut Motion, _ctx: &mut Ctx) -> bool {
        if *self.0 > 0 {
            *self.0 -= 1;
            return true;
        }
        false // Don't recompute the path, just stop moving.
    }
}
impl MoveAway {
    pub fn hash_state(&self, crc: &mut Crc) {
        self.st.hash_state(crc);
        crc.update(&self.repaths.to_le_bytes());
        crc.update(&[self.check as u8]);
    }
    /// AIMoveAwayFromRepulsorsState::onEnter after the locomotor set change:
    /// removeGoal, requestSafePath, then the internal move state's onEnter.
    pub fn enter(&mut self, m: &mut Motion, ctx: &mut Ctx, repulsor: u32, radius: f32) -> i32 {
        self.st.adjusts_destination = false;
        self.repaths = 1;
        self.check = true;
        ctx.finder.remove_goal(&m.mover);
        m.request_safe_path(ctx, repulsor, radius);
        self.st
            .on_enter(m, ctx, &mut MoveAwayRepath(&mut self.repaths))
    }
    pub fn update(&mut self, m: &mut Motion, ctx: &mut Ctx) -> i32 {
        if self.check
            && let Some(path) = &m.path
            && !m.waiting_for_path
        {
            self.st.goal = path.last().pos;
            self.st.adjusts_destination = false;
            self.check = false;
        }
        self.st
            .update(m, ctx, &mut MoveAwayRepath(&mut self.repaths))
    }
    pub fn exit(&mut self, m: &mut Motion) {
        self.st.on_exit(m);
    }
}
