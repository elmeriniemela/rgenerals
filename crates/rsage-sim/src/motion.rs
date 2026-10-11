//! AIUpdateInterface ground movement for AI_MOVE_TO: path requests and the
//! pathfind queue (`requestPath`, `doPathfind`, `computePath`), `doLocomotor`
//! path following, and AIMoveToState/AIInternalMoveToState. Original source
//! copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
//!
//! Explicit boundaries: quick (air/off-map/non-final) paths, findClosestPath,
//! patchPath, moveAllies' aiMoveAwayFromUnit, blocked/collision handling, bridges,
//! ultra-accurate locomotors and move sounds are recorded, never approximated.
use crate::route::{LAYER_GROUND, Mover, Path, Pathfinder, Units};
use rsage_compat::checksum::Crc;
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalType {
    None,
    OnPath,
}

/// What doLocomotor asks the current locomotor to do this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LocoCommand {
    /// locoUpdate_moveTowardsPosition(goal, distance, speed).
    Move {
        goal: [f32; 3],
        path_distance: f32,
        speed: f32,
    },
    /// locoUpdate_maintainCurrentPosition (TWO_LEGS: no constant calling).
    Maintain,
    /// POSITION_ON_PATH while waiting for the path: UPDATE_SLEEP_FOREVER.
    Wait,
    /// Dead AI with a locomotor that does not work when dead: no call.
    Nothing,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub goal_type: GoalType,
    pub waiting_for_path: bool,
    pub path_nodes: usize,
    pub path_last: Option<[f32; 3]>,
    pub requested_destination: [f32; 3],
    pub goal: [f32; 3],
    pub moving: bool,
    pub model_moving: bool,
    pub path_timestamp: u32,
}

#[derive(Debug, Clone)]
pub struct Motion {
    pub mover: Mover,
    /// Locomotor CloseEnoughDist (CloseEnoughDist3D is rejected by the host).
    close_enough: f32,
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
    model_moving: bool,
    // AIInternalMoveToState fields for the single AI_MOVE_TO state instance.
    goal: [f32; 3],
    path_goal: [f32; 3],
    state_waiting: bool,
    try_one_more_repath: bool,
    state_path_timestamp: u32,
    blocked_repath_timestamp: u32,
    adjusts_destination: bool,
}

impl Motion {
    pub fn new(mover: Mover, close_enough: f32, max_speed: f32) -> Self {
        Self {
            mover,
            close_enough,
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
            model_moving: false,
            goal: [0.0; 3],
            path_goal: [0.0; 3],
            state_waiting: false,
            try_one_more_repath: false,
            state_path_timestamp: 0,
            blocked_repath_timestamp: 0,
            adjusts_destination: false,
        }
    }
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            goal_type: self.goal_type,
            waiting_for_path: self.waiting_for_path,
            path_nodes: self.path.as_ref().map_or(0, |p| p.nodes.len()),
            path_last: self.path.as_ref().map(|p| p.last().pos),
            requested_destination: self.requested_destination,
            goal: self.goal,
            moving: self.moving,
            model_moving: self.model_moving,
            path_timestamp: self.path_timestamp,
        }
    }
    pub fn path(&self) -> Option<&Path> {
        self.path.as_ref()
    }
    pub fn hash_state(&self, crc: &mut Crc) {
        let mut word = |v: u32| crc.update(&v.to_le_bytes());
        word(self.goal_type as u32);
        for v in [
            self.waiting_for_path,
            self.final_goal,
            self.movement_complete,
            self.moving,
            self.blocked,
            self.blocked_and_stuck,
            self.retry_path,
            self.model_moving,
            self.state_waiting,
            self.try_one_more_repath,
            self.adjusts_destination,
        ] {
            word(v as u32);
        }
        for v in [
            self.path_timestamp,
            self.queue_for_path_frame,
            self.blocked_frames,
            self.state_path_timestamp,
            self.blocked_repath_timestamp,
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
        for p in [self.requested_destination, self.goal, self.path_goal] {
            p.iter().for_each(|v| word(v.to_bits()));
        }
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
    fn destroy_path(&mut self) {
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
    fn ending_move(&mut self) {
        self.movement_complete = true;
        self.moving = false;
    }
    pub fn is_moving(&self) -> bool {
        self.moving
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
        self.requested_destination = destination;
        self.final_goal = final_goal;
        self.waiting_for_path = true;
        if self.path_timestamp > ctx.now.wrapping_sub(3) {
            self.set_queue_for_path_time(ctx, LOGICFRAMES_PER_SECOND);
            if self.path.is_some() && self.blocked_and_stuck {
                ctx.boundaries
                    .push("move: ignore-collision time not ported");
                self.blocked_frames = 0;
                self.blocked = false;
                self.blocked_and_stuck = false;
            }
            return;
        }
        ctx.finder.queue_for_path(self.mover.id);
    }
    /// AIUpdateInterface::doPathfind (move requests only).
    pub fn do_pathfind(&mut self, ctx: &mut Ctx) {
        if !self.waiting_for_path {
            return;
        }
        self.waiting_for_path = false;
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
    /// AIUpdateInterface::computePath for a ground unit.
    fn compute_path(&mut self, ctx: &mut Ctx, destination: [f32; 3]) -> bool {
        if !self.blocked_and_stuck {
            self.destroy_path();
        }
        self.retry_path = false;
        if !ctx.finder.in_maximum_extent(destination) && !ctx.finder.in_maximum_extent(ctx.position)
        {
            ctx.boundaries.push("move: off-map quick path not ported");
            return false;
        }
        let mover = self.mover;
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
            ctx.boundaries
                .push("move: quick path for non-final goals not ported");
            return false;
        }
        let mut new_path = None;
        if ctx
            .finder
            .valid_movement_position(mover.crusher, mover.surfaces, destination)
        {
            if self.blocked_and_stuck {
                ctx.boundaries.push("move: patchPath not ported");
            } else {
                new_path = ctx
                    .finder
                    .find_path(&mover, ctx.units, ctx.position, destination);
            }
        }
        if new_path.is_none() && self.path.is_none() {
            ctx.boundaries.push("move: findClosestPath not ported");
            self.retry_path = true;
        }
        if let Some(p) = new_path {
            self.destroy_path();
            let blocked = p.blocked_by_ally;
            self.path = Some(p);
            self.goal_type = GoalType::OnPath;
            // moveAllies only acts when the path is blocked by an ally (non-dozer).
            if blocked {
                ctx.boundaries
                    .push("move: moveAllies/aiMoveAwayFromUnit not ported");
            }
        } else if self.path.is_some() && self.blocked_and_stuck {
            ctx.boundaries
                .push("move: blocked-and-stuck recovery not ported");
        }
        self.path_timestamp = ctx.now;
        self.blocked_frames = 0;
        self.blocked_and_stuck = false;
        self.path.is_some()
    }
    /// getLocomotorDistanceToGoal for POSITION_ON_PATH ground movement.
    fn distance_to_goal(&mut self, ctx: &mut Ctx) -> f32 {
        match self.goal_type {
            GoalType::None => 0.0,
            GoalType::OnPath => {
                let Some(path) = self.path.as_mut() else {
                    return 0.0;
                };
                let pos = ctx.position;
                // getTreatAsAircraftForLocoDistToGoal: ground, no extra distance.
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
            if let Some(mut goal) = ctx.finder.goal_position(&self.mover) {
                let (dx, dy) = (goal[0] - ctx.position[0], goal[1] - ctx.position[1]);
                if dx * dx + dy * dy >= CELL * CELL {
                    goal = ctx.finder.snap_position(&self.mover, ctx.position);
                }
                // setFinalPosition clears m_doFinalPosition; no final slide happens.
                ctx.finder.update_goal(&self.mover, goal, LAYER_GROUND);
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
    /// doLocomotor for a TWO_LEGS ground locomotor (never blocked: collisions are
    /// unported).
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
        if dead {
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
                    let info = ctx.finder.compute_point_on_path(
                        path,
                        &self.mover,
                        ctx.units,
                        ctx.position,
                    );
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
                    let _ = blocked;
                    LocoCommand::Move {
                        goal: info.pos_on_path,
                        path_distance: info.dist_along_path + self.path_extra_distance,
                        speed,
                    }
                } else {
                    if self.waiting_for_path {
                        return (LocoCommand::Wait, SLEEP_FOREVER);
                    }
                    ctx.boundaries.push("move: path goal without a path");
                    LocoCommand::Maintain
                }
            }
            GoalType::None => LocoCommand::Maintain,
        };
        if !blocked && self.blocked_frames > 1 {
            self.blocked_frames = 1;
        }
        self.cur_max_blocked_speed = FAST_AS_POSSIBLE;
        let sleep = if self.goal_type == GoalType::None && command == LocoCommand::Maintain {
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
        if goal[0] != 0.0 || goal[1] != 0.0 || goal[2] != 0.0 {
            ctx.finder.update_goal(&self.mover, goal, LAYER_GROUND);
            if let Some(g) = ctx.finder.goal_position(&self.mover) {
                goal = g;
                if ctx.now <= 1 {
                    ctx.set_position = Some(goal);
                }
                ctx.finder.update_goal(&self.mover, goal, LAYER_GROUND);
            }
        }
        self.goal_type = GoalType::None;
    }

    // ---- AIMoveToState / AIInternalMoveToState -------------------------------
    /// computePath (state version): request a path to m_goalPosition.
    fn state_compute_path(&mut self, ctx: &mut Ctx) -> bool {
        self.state_waiting = true;
        let goal = self.goal;
        let adjusts = self.adjusts_destination;
        self.request_path(ctx, goal, adjusts);
        self.starting_move();
        true
    }
    pub fn enter_move_to(&mut self, ctx: &mut Ctx, goal_position: [f32; 3]) -> i32 {
        // AIMoveToState::onEnter: no goal object.
        self.adjusts_destination = true;
        self.goal = goal_position;
        // AIInternalMoveToState::onEnter
        self.state_waiting = self.waiting_for_path;
        // Locomotor::startMove only resets the donut timer (unported donut logic).
        self.try_one_more_repath = true;
        self.starting_move();
        // A motive physics object would set MOVING/CLIMBING here; the unit is at rest.
        if self.adjusts_destination {
            let mut goal = self.goal;
            if !ctx
                .finder
                .adjust_destination(&self.mover, ctx.units, ctx.position, &mut goal, None)
            {
                goal = ctx
                    .finder
                    .snap_closest_goal_position(&self.mover, ctx.units, goal);
            }
            self.goal = goal;
            ctx.finder.update_goal(&self.mover, goal, LAYER_GROUND);
        }
        self.state_compute_path(ctx);
        self.path_extra_distance = 0.0;
        self.desired_speed = FAST_AS_POSSIBLE;
        crate::state_machine::CONTINUE
    }
    pub fn exit_move_to(&mut self) {
        self.ending_move();
    }
    pub fn update_move_to(&mut self, ctx: &mut Ctx) -> i32 {
        use crate::state_machine::{CONTINUE, FAILURE, SUCCESS};
        if self.state_waiting {
            self.state_path_timestamp = ctx.now;
            if self.waiting_for_path {
                return CONTINUE;
            }
            let Some(path) = &self.path else {
                return FAILURE;
            };
            self.state_waiting = false;
            self.path_goal = self.goal;
            if self.adjusts_destination {
                let last = path.last();
                let (pos, layer) = (last.pos, last.layer);
                ctx.finder.update_goal(&self.mover, pos, layer);
            } else {
                ctx.finder.remove_goal(&self.mover);
            }
            if !self.retry_path {
                self.try_one_more_repath = false;
            }
        }
        let mut force_recompute = self.path.is_none();
        if self.blocked_and_stuck || self.blocked_frames > 2 * LOGICFRAMES_PER_SECOND {
            force_recompute = true;
            self.blocked_repath_timestamp = ctx.now;
        }
        // Model condition: MOVING unless blocked > 1/4 second. CLIMBING/RAPPELLING
        // on unpinched cliff cells are presentation flags and are not tracked.
        self.model_moving = self.blocked_frames <= LOGICFRAMES_PER_SECOND / 4;
        if self.path.is_some() {
            self.goal_type = GoalType::OnPath;
        }
        if force_recompute || ctx.now.wrapping_sub(self.state_path_timestamp) > MIN_REPATH_TIME {
            let same = {
                let (cur, prev, pos) = (self.goal, self.path_goal, ctx.position);
                let diff = [cur[0] - prev[0], cur[1] - prev[1]];
                let to = [cur[0] - pos[0], cur[1] - pos[1]];
                let tolerance = (to[0] * to[0] + to[1] * to[1]) * (1.0 / (10.0 * 10.0));
                diff[0] * diff[0] + diff[1] * diff[1] <= tolerance
            };
            if force_recompute || !same {
                if !self.state_compute_path(ctx) {
                    return FAILURE;
                }
                if self.path.is_some() {
                    self.goal_type = GoalType::OnPath;
                } else {
                    return CONTINUE;
                }
            }
        }
        let distance = self.distance_to_goal(ctx);
        if distance < self.close_enough {
            // isDoingGroundMovement
            let goal = self.path.as_ref().map_or(self.goal, |p| p.last().pos);
            let (dx, dy) = (ctx.position[0] - goal[0], ctx.position[1] - goal[1]);
            if (dx * dx + dy * dy).sqrt() > 4.0 * CELL {
                return CONTINUE;
            }
            if self.adjusts_destination {
                self.goal_type = GoalType::None;
            }
            return SUCCESS;
        }
        CONTINUE
    }
}
