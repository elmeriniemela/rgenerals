//! AIFollowWaypointPathState and AIAttackFollowWaypointPathState as a team or as
//! individuals, and AIHuntState with its AIAttackThenIdleStateMachine (AIStates.cpp). Original source
//! copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
//!
//! A team member follows linked map waypoints with its offset from the team group's
//! center at the group's speed; the team's current waypoint keeps members on the
//! same segment and a skirmish team arrives when its center is close enough.
//!
//! Explicit boundaries: wall waypoints, goals off the map (appended path nodes),
//! crates and out-of-ammo exits.
use super::{
    AI_AGGRESSIVE, AI_ALERT, AI_ATTACK_OBJECT, AI_IDLE, Bound, Nest, World, set_team_target_object,
    team_target_object,
};
use crate::motion::{FAST_AS_POSSIBLE, MoveState};
use crate::state_machine::{self as sm, Definition, Machine};

const CELL: f32 = crate::pathfinding::CELL_SIZE;
/// The waypoint state slots: follow and attack-follow as a team, AI_WANDER, and
/// follow and attack-follow as individuals.
pub(super) const FOLLOW: usize = 0;
pub(super) const ATTACK: usize = 1;
const WANDER: usize = 2;
/// AI_PANIC's own AIFollowWaypointPathState (AIPanicState).
const PANIC: usize = 5;
pub(super) const FOLLOW_ALONE: usize = 3;
pub(super) const ATTACK_ALONE: usize = 4;
/// AIFollowWaypointPathState's m_moveAsGroup.
fn as_group(slot: usize) -> bool {
    slot <= ATTACK
}
fn attacks(slot: usize) -> bool {
    slot == ATTACK || slot == ATTACK_ALONE
}
/// AIHuntState ENEMY_SCAN_RATE = LOGICFRAMES_PER_SECOND.
const ENEMY_SCAN_RATE: u32 = 30;
/// calcExtraPathDistance's look-ahead limit (circular paths).
const LOOK_AHEAD: usize = 5;
/// AIUpdate.cpp WAYPOINT_PATH_LIMIT.
const WAYPOINT_PATH_LIMIT: usize = 1024;

/// One AIFollowWaypointPathState instance (moveAsGroup).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Follow {
    st: MoveState,
    current: Option<usize>,
    prior: Option<usize>,
    offset: [f32; 2],
    append_goal: bool,
    pub used: bool,
}
impl Follow {
    pub(super) fn hash_state(&self, crc: &mut rgenerals_compat::checksum::Crc) {
        self.st.hash_state(crc);
        for v in [
            self.current.map_or(u32::MAX, |w| w as u32),
            self.prior.map_or(u32::MAX, |w| w as u32),
            self.offset[0].to_bits(),
            self.offset[1].to_bits(),
            u32::from(self.append_goal),
        ] {
            crc.update(&v.to_le_bytes());
        }
    }
}
/// AIHuntState: the AIAttackThenIdleStateMachine and its scan time.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Hunt {
    pub machine: Option<Machine>,
    /// The nested machine's goal object.
    pub goal: Option<u32>,
    next_scan: u32,
    pub used: bool,
}
impl Hunt {
    pub(super) fn hash_state(&self, crc: &mut rgenerals_compat::checksum::Crc) {
        let nested = self.machine.as_ref().map(Machine::snapshot);
        for v in [
            nested.and_then(|n| n.current).unwrap_or(u32::MAX),
            nested.map_or(0, |n| n.sleep_till),
            self.goal.unwrap_or(u32::MAX),
            self.next_scan,
        ] {
            crc.update(&v.to_le_bytes());
        }
    }
}
/// AIAttackThenIdleStateMachine: AI_ATTACK_OBJECT is the default state; its idle
/// does not look for targets.
fn hunt_machine() -> Machine {
    let state = |id| Definition {
        id,
        success: AI_IDLE,
        failure: AI_IDLE,
        transitions: vec![],
    };
    Machine::new(vec![state(AI_ATTACK_OBJECT), state(AI_IDLE)]).unwrap()
}
/// `hasNextWaypoint` (no backtracking): a link other than the way back.
fn has_next(links: &[usize], prior: Option<usize>) -> bool {
    match links {
        [] => false,                    // no links, no next
        [only] => prior != Some(*only), // don't go back to the same waypoint
        _ => true,
    }
}
/// `getNextWaypoint`'s draw: a random link, skipping the one we came from.
fn pick_link(
    links: &[usize],
    prior: Option<usize>,
    rng: &mut rgenerals_compat::random::Random,
) -> usize {
    let n = links.len() as i32;
    let which = match links.iter().position(|&l| Some(l) == prior) {
        Some(skip) => {
            let which = rng.int(0, n - 2);
            if which == skip as i32 { n - 1 } else { which }
        }
        None => rng.int(0, n - 1),
    };
    links[which as usize]
}
/// computeGoal's outputs: the goal, setAdjustsDestination, whether this is the last
/// waypoint and setPathExtraDistance.
struct Goal {
    position: [f32; 3],
    adjusts: bool,
    last: bool,
    extra: f32,
}

impl<W: World> Bound<'_, '_, W> {
    /// The waypoint state of `slot`.
    fn follow(&mut self, slot: usize) -> &mut Follow {
        match slot {
            WANDER => &mut self.ai.wander.follow,
            PANIC => &mut self.ai.panic.follow,
            FOLLOW_ALONE | ATTACK_ALONE => &mut self.ai.alone[slot - FOLLOW_ALONE],
            _ => &mut self.ai.waypoints[slot],
        }
    }
    fn follow_ref(&self, slot: usize) -> &Follow {
        match slot {
            WANDER => &self.ai.wander.follow,
            PANIC => &self.ai.panic.follow,
            FOLLOW_ALONE | ATTACK_ALONE => &self.ai.alone[slot - FOLLOW_ALONE],
            _ => &self.ai.waypoints[slot],
        }
    }
    /// Team::getCurrentWaypoint, including this callback chain's own change.
    fn team_waypoint(&self) -> Option<usize> {
        self.effects
            .team_waypoint
            .unwrap_or_else(|| self.world.team_waypoint(self.id))
    }
    fn waypoint_links(&self, waypoint: usize) -> Vec<usize> {
        self.world.waypoint(waypoint).map_or(vec![], |(_, l)| l)
    }
    fn has_next_waypoint(&self, slot: usize) -> bool {
        let f = self.follow_ref(slot);
        f.current
            .is_some_and(|w| has_next(&self.waypoint_links(w), f.prior))
    }
    /// `getNextWaypoint`.
    fn next_waypoint(&mut self, slot: usize) -> Option<usize> {
        let f = self.follow_ref(slot);
        let (current, prior) = (f.current, f.prior);
        let links = current.map_or(vec![], |w| self.waypoint_links(w));
        let next = has_next(&links, prior).then(|| pick_link(&links, prior, self.rng));
        self.follow(slot).prior = current;
        next
    }
    /// `calcExtraPathDistance`: the first links up to five ahead.
    fn extra_path_distance(&self, from: usize) -> f32 {
        let mut extra = CELL / 10.0;
        let mut current = from;
        for _ in 0..LOOK_AHEAD {
            let Some((at, links)) = self.world.waypoint(current) else {
                break;
            };
            let Some(&next) = links.first() else {
                return extra;
            };
            let to = self.world.waypoint(next).map_or(at, |(p, _)| p);
            extra += ((to[0] - at[0]).powi(2) + (to[1] - at[1]).powi(2)).sqrt();
            current = next;
        }
        extra
    }
    /// `computeGoal` (offsets are not rotated: NO_ROTATE_OFFSETS).
    fn compute_waypoint_goal(&mut self, slot: usize) -> Option<Goal> {
        let current = self.follow_ref(slot).current?;
        let (dest, _) = self.world.waypoint(current)?;
        let extra = self.extra_path_distance(current);
        let last = !self.has_next_waypoint(slot);
        let mut adjusts = last;
        let offset = self.follow_ref(slot).offset;
        let ctx = self.ctx.as_deref()?;
        // Waypoints are on the ground, except when they're on the wall.
        let mut dest = dest;
        let on_wall = ctx.finder.point_on_wall(dest[0], dest[1]);
        if on_wall {
            dest[2] = ctx.finder.wall_height();
        }
        let mut goal = [dest[0] + offset[0], dest[1] + offset[1], dest[2]];
        if !on_wall {
            goal[2] = ctx.finder.ground_height(goal[0], goal[1]);
        } else if !ctx.finder.point_on_wall(goal[0], goal[1]) {
            goal = dest;
        }
        let e = ctx.finder.maximum_extent();
        let inside =
            |p: [f32; 3]| p[0] >= e.lo[0] && p[0] <= e.hi[0] && p[1] >= e.lo[1] && p[1] <= e.hi[1];
        if inside(dest) && !inside(goal) {
            for (i, v) in goal.iter_mut().enumerate().take(2) {
                *v = v.max(e.lo[i] + CELL).min(e.hi[i] - CELL);
            }
        }
        if !inside(goal) {
            // Moving off the map: the locomotor may leave it, and the goal is
            // appended to the path once it comes back.
            adjusts = false;
            self.follow(slot).append_goal = true;
            if let Some(m) = self.motion.as_deref_mut() {
                m.set_precise_air_movement(true);
            }
        }
        Some(Goal {
            position: goal,
            adjusts,
            last,
            extra,
        })
    }
    /// `AIFollowWaypointPathState::onEnter`.
    pub(super) fn waypoint_enter(&mut self, slot: usize) -> i32 {
        let group = as_group(slot);
        let goal_waypoint = self.ai.goal_waypoint;
        let f = self.follow(slot);
        f.used = true;
        f.append_goal = false;
        f.prior = None;
        f.current = goal_waypoint;
        f.offset = [0.0; 2];
        let Some((location, _)) = goal_waypoint.and_then(|w| self.world.waypoint(w)) else {
            return sm::FAILURE;
        };
        self.ai.goal_position = location;
        let mut speed = FAST_AS_POSSIBLE;
        if group {
            self.effects.team_waypoint = Some(goal_waypoint);
            if let Some((group_speed, center)) = self.world.team_group_motion(self.id)
                && let Some(position) = self.ctx.as_deref().map(|c| c.position)
            {
                speed = group_speed;
                self.follow(slot).offset = [position[0] - center[0], position[1] - center[1]];
            }
        }
        let Some(goal) = self.compute_waypoint_goal(slot) else {
            if self.ctx.is_some() && self.motion.is_none() {
                return sm::FAILURE;
            }
            self.effects
                .boundaries
                .push("move: locomotor/pathfinder not ported");
            return sm::FAILURE;
        };
        let mut st = std::mem::take(&mut self.follow(slot).st);
        let ret = match self.moving() {
            Some((m, c)) => m.enter_waypoint(
                &mut st,
                c,
                goal.position,
                goal.adjusts,
                goal.last,
                speed,
                goal.extra,
            ),
            None => sm::FAILURE,
        };
        self.follow(slot).st = st;
        ret
    }
    /// Move to the new current waypoint (`computeGoal`, adjust, `computePath`).
    fn retarget_waypoint(&mut self, slot: usize) -> bool {
        let Some(goal) = self.compute_waypoint_goal(slot) else {
            return false;
        };
        let mut st = std::mem::take(&mut self.follow(slot).st);
        let ok = match self.moving() {
            Some((m, c)) => {
                m.retarget_waypoint(&mut st, c, goal.position, goal.adjusts, goal.extra)
            }
            None => false,
        };
        self.follow(slot).st = st;
        ok
    }
    /// `AIFollowWaypointPathState::update`; the attack-follow variant never converts,
    /// and only a team follows its team's current waypoint and arrives together.
    pub(super) fn waypoint_update(&mut self, slot: usize) -> i32 {
        let (group, attack) = (as_group(slot), attacks(slot));
        let Some(current) = self.follow_ref(slot).current else {
            return sm::FAILURE;
        };
        if let Some((location, _)) = self.world.waypoint(current) {
            self.ai.goal_position = location;
        }
        // MM_Action_Move: an alert or aggressive AI unit attack-follows instead.
        if !attack
            && self.nest == Nest::None
            && matches!(self.ai.attitude, AI_ALERT | AI_AGGRESSIVE)
            && self.world.mood_adjusts(self.id)
        {
            self.effects.attack_follow = Some((current, group));
            return sm::CONTINUE;
        }
        let goal = self.follow_ref(slot).st.goal;
        if self.follow_ref(slot).append_goal
            && let Some(m) = self.motion.as_deref_mut()
            && m.append_goal(goal)
        {
            self.follow(slot).append_goal = false;
        }
        if group && self.team_waypoint() != Some(current) {
            let team = self.team_waypoint();
            let f = self.follow(slot);
            f.prior = Some(current);
            f.current = team;
            if team.is_none() {
                return sm::SUCCESS;
            }
            if !self.retarget_waypoint(slot) {
                return sm::FAILURE;
            }
        }
        let mut st = std::mem::take(&mut self.follow(slot).st);
        let mut status = match self.moving() {
            Some((m, c)) => m.update_move_to(&mut st, c),
            None => sm::FAILURE,
        };
        let goal = st.goal;
        self.follow(slot).st = st;
        if group && let Some((center, radius)) = self.world.skirmish_team_arrival(self.id) {
            let (dx, dy) = (center[0] - goal[0], center[1] - goal[1]);
            if (dx * dx + dy * dy).sqrt() <= radius {
                status = sm::SUCCESS;
            }
        }
        if status != sm::CONTINUE {
            let next = self.next_waypoint(slot);
            self.follow(slot).current = next;
            if next.is_none() {
                // Trigger "end of waypoint path" scripts.
                self.ai.completed_waypoint = self.follow_ref(slot).prior;
                return sm::SUCCESS;
            }
            if group {
                self.effects.team_waypoint = Some(next);
            }
            if !self.retarget_waypoint(slot) {
                return sm::FAILURE;
            }
            return sm::CONTINUE;
        }
        status
    }
    /// `AIFollowWaypointPathState::onExit`.
    pub(super) fn waypoint_exit(&mut self, slot: usize) {
        let mut st = std::mem::take(&mut self.follow(slot).st);
        if let Some(m) = self.motion.as_deref_mut() {
            st.on_exit(m);
            self.effects.ultra_accurate = Some(false);
        }
        self.follow(slot).st = st;
    }
    /// AIFollowWaypointPathExactState::onEnter: as a team, the group's speed and the
    /// member's offset from its center; `setPathFromWaypoint` then presets the path
    /// from here through the waypoint and its first links (up to
    /// WAYPOINT_PATH_LIMIT), the last one snapped to the pathfinder.
    pub(super) fn exact_enter(&mut self, group: bool) -> i32 {
        let slot = usize::from(!group);
        let Some(way) = self.ai.goal_waypoint else {
            return sm::FAILURE;
        };
        let Some((location, _)) = self.world.waypoint(way) else {
            return sm::FAILURE;
        };
        self.ai.goal_position = location;
        self.ai.exact_last[slot] = Some(way);
        let (mut offset, mut speed) = ([0.0f32; 2], FAST_AS_POSSIBLE);
        if group
            && let Some((group_speed, center)) = self.world.team_group_motion(self.id)
            && let Some(position) = self.ctx.as_deref().map(|c| c.position)
        {
            speed = group_speed;
            offset = [position[0] - center[0], position[1] - center[1]];
        }
        let mut points = vec![];
        let mut current = Some(way);
        while let Some(w) = current {
            let Some((at, links)) = self.world.waypoint(w) else {
                break;
            };
            points.push((
                [at[0] + offset[0], at[1] + offset[1], at[2]],
                links.is_empty(),
            ));
            current = links.first().copied();
            if points.len() > WAYPOINT_PATH_LIMIT {
                break;
            }
        }
        let mut st = std::mem::take(&mut self.ai.exact[slot]);
        let ret = match self.moving() {
            Some((m, c)) => {
                let nodes: Vec<[f32; 3]> = points
                    .iter()
                    .map(|&(p, last)| {
                        if last {
                            c.finder.snap_position(&m.mover, p)
                        } else {
                            p
                        }
                    })
                    .collect();
                let path = crate::route::Path::preset(c.position, &nodes);
                m.enter_exact(&mut st, c, location, path, speed)
            }
            None => sm::FAILURE,
        };
        self.ai.exact[slot] = st;
        ret
    }
    pub(super) fn exact_update(&mut self, group: bool) -> i32 {
        let slot = usize::from(!group);
        let mut st = std::mem::take(&mut self.ai.exact[slot]);
        let ret = match self.moving() {
            Some((m, c)) => m.update_exact(&mut st, c),
            None => sm::FAILURE,
        };
        self.ai.exact[slot] = st;
        ret
    }
    /// AIFollowWaypointPathExactState::onExit; `setCompletedWaypoint` keeps the
    /// first waypoint (the original no longer walks to the last).
    pub(super) fn exact_exit(&mut self, group: bool) {
        let slot = usize::from(!group);
        let mut st = std::mem::take(&mut self.ai.exact[slot]);
        if let Some(m) = self.motion.as_deref_mut() {
            m.exit_exact(&mut st);
        }
        self.ai.exact[slot] = st;
        self.ai.completed_waypoint = self.ai.exact_last[slot];
    }
    /// AIWanderState's (and AIPanicState's) random group offset: up to
    /// WanderWidthFactor cells (at least one) each way, when the current locomotor
    /// wanders.
    fn wander_offset(&mut self, slot: usize) {
        let width = self.world.wander_width(self.id);
        if width > 0.0 {
            let delta = ((width + 0.5).floor() as i32).max(1);
            let x = self.rng.int(-delta, delta) as f32 * CELL;
            let y = self.rng.int(-delta, delta) as f32 * CELL;
            self.follow(slot).offset = [x, y];
        }
    }
    /// AIWanderState::onEnter: along the waypoint path as an individual, at full
    /// speed, with a random group offset. AIPanicState::onEnter keeps its prior
    /// waypoint and offset and sets MODELCONDITION_PANICKING.
    pub(super) fn wander_enter(&mut self, panic: bool) -> i32 {
        let slot = if panic { PANIC } else { WANDER };
        let goal_waypoint = self.ai.goal_waypoint;
        let f = self.follow(slot);
        f.used = true;
        f.append_goal = false;
        f.current = goal_waypoint;
        if !panic {
            f.prior = None;
            f.offset = [0.0; 2];
        }
        if goal_waypoint.is_none() || self.motion.is_none() {
            return sm::FAILURE;
        }
        self.wander_offset(slot);
        let w = if panic {
            &mut self.ai.panic
        } else {
            &mut self.ai.wander
        };
        w.timer = 0;
        w.wait_frames = 10 + (self.id & 7) as i32;
        let Some(goal) = self.compute_waypoint_goal(slot) else {
            return sm::FAILURE;
        };
        let mut st = std::mem::take(&mut self.follow(slot).st);
        let ret = match self.moving() {
            Some((m, c)) => {
                let ret = m.enter_move_with(&mut st, c, goal.position, goal.adjusts);
                m.set_path_extra_distance(goal.extra);
                ret
            }
            None => sm::FAILURE,
        };
        self.follow(slot).st = st;
        if panic {
            self.effects.panicking = Some(true);
        }
        ret
    }
    /// AIWanderState::update: a repulsor in range (checked every 10-17 frames) fails
    /// it to AI_MOVE_AWAY_FROM_REPULSORS; each reached waypoint picks a random link
    /// and a new offset until the path ends. AIPanicState only moves on after a
    /// successful move; a failed one leaves it standing in the state.
    pub(super) fn wander_update(&mut self, panic: bool) -> i32 {
        let slot = if panic { PANIC } else { WANDER };
        let mut st = std::mem::take(&mut self.follow(slot).st);
        let status = match self.moving() {
            Some((m, c)) => m.update_move_to(&mut st, c),
            None => sm::FAILURE,
        };
        self.follow(slot).st = st;
        let w = if panic {
            &mut self.ai.panic
        } else {
            &mut self.ai.wander
        };
        w.timer -= 1;
        if w.timer < 0 {
            w.timer = w.wait_frames;
            if self
                .world
                .closest_repulsor(self.id, self.ctx.as_deref())
                .is_some()
            {
                return sm::FAILURE;
            }
        }
        let arrived = if panic {
            status == sm::SUCCESS
        } else {
            status != sm::CONTINUE
        };
        if arrived {
            let next = self.next_waypoint(slot);
            self.follow(slot).current = next;
            if next.is_none() {
                // Trigger "end of waypoint path" scripts.
                self.ai.completed_waypoint = self.follow_ref(slot).prior;
                return sm::SUCCESS;
            }
            self.wander_offset(slot);
            let Some(goal) = self.compute_waypoint_goal(slot) else {
                return sm::FAILURE;
            };
            let mut st = std::mem::take(&mut self.follow(slot).st);
            if let Some((m, c)) = self.moving() {
                m.repath_waypoint(&mut st, c, goal.position, goal.adjusts, goal.extra);
            }
            self.follow(slot).st = st;
        }
        sm::CONTINUE
    }
    /// AIWanderState::onExit and AIPanicState::onExit (AIFollowWaypointPathState's).
    pub(super) fn wander_exit(&mut self, panic: bool) {
        let slot = if panic { PANIC } else { WANDER };
        let mut st = std::mem::take(&mut self.follow(slot).st);
        if let Some(m) = self.motion.as_deref_mut() {
            st.on_exit(m);
            self.effects.ultra_accurate = Some(false);
        }
        self.follow(slot).st = st;
    }
    /// `AIAttackFollowWaypointPathState::onEnter`.
    pub(super) fn attack_follow_enter(&mut self, slot: usize) -> i32 {
        let now = self.world.now();
        self.ai.attack_move.used = true;
        self.nested_run(|m, b| {
            m.clear(b);
            m.set(AI_IDLE, now, b).unwrap();
        });
        self.waypoint_enter(slot)
    }
    /// `AIAttackFollowWaypointPathState::update` (`checkForCrateToPickup` never finds a
    /// crate in the original).
    pub(super) fn attack_follow_update(&mut self, slot: usize) -> i32 {
        let now = self.world.now();
        let mut force_retarget = false;
        let mut repath = false;
        if !self.nested_idle() {
            if let Some((m, _)) = self.moving() {
                m.set_goal_none();
            }
            self.nested_run(|m, b| m.update(now, b));
            if self.nested_idle() {
                force_retarget = true;
                repath = true;
            } else {
                return sm::CONTINUE;
            }
        }
        if let Some(target) = self.next_mood_target(!force_retarget, false) {
            self.ai.attack_move.goal = Some(target);
            self.nested_run(|m, b| m.set(AI_ATTACK_OBJECT, now, b).unwrap());
            return sm::CONTINUE; // no update until next frame
        }
        if repath && let Some(goal) = self.compute_waypoint_goal(slot) {
            let mut st = std::mem::take(&mut self.follow(slot).st);
            if let Some((m, c)) = self.moving() {
                m.repath_waypoint(&mut st, c, goal.position, goal.adjusts, goal.extra);
            }
            self.follow(slot).st = st;
        }
        self.waypoint_update(slot)
    }
    /// `AIAttackFollowWaypointPathState::onExit`.
    pub(super) fn attack_follow_exit(&mut self, slot: usize) {
        let now = self.world.now();
        self.nested_run(|m, b| m.set(AI_IDLE, now, b).unwrap());
        self.waypoint_exit(slot);
    }
    /// `AIHuntState::onEnter`.
    pub(super) fn hunt_enter(&mut self) -> i32 {
        let now = self.world.now();
        self.ai.hunt.machine = Some(hunt_machine());
        self.ai.hunt.goal = None;
        self.ai.hunt.used = true;
        let sleep = self.rng.int(0, ENEMY_SCAN_RATE as i32) as u32;
        self.ai.hunt.next_scan = now + sleep;
        self.run_nest(Nest::Hunt, |m, b| m.initialize(now, b))
    }
    /// `AIHuntState::update`.
    pub(super) fn hunt_update(&mut self) -> i32 {
        let now = self.world.now();
        if self.ai.hunt.machine.is_none() {
            return sm::FAILURE;
        }
        if now >= self.ai.hunt.next_scan {
            // "units which never auto-reload, like the Raptor" cannot hunt.
            if self.world.out_of_ammo(self.id) {
                return sm::FAILURE;
            }
            self.ai.hunt.next_scan = now + ENEMY_SCAN_RATE;
            // Check if the team auto-targets the same victim.
            let common = self.world.team_attacks_common_target(self.id);
            let team_victim = common
                .then(|| team_target_object(self.world, self.effects, self.id))
                .flatten();
            let priority = |b: &Self, target| b.world.attack_priority(b.id, target);
            let victim = match team_victim {
                Some(team_victim) if priority(self, team_victim).is_none() => Some(team_victim),
                _ => {
                    // No line-of-sight check: everything is found.
                    let mut victim = self.world.hunt_target(self.id, self.ctx.as_deref());
                    if common {
                        // The team's victim wins unless the found one has a higher
                        // attack priority.
                        if let Some(team_victim) = team_victim {
                            let found = victim.unwrap_or(team_victim);
                            if priority(self, team_victim) >= priority(self, found) {
                                victim = Some(team_victim);
                            } else {
                                victim = Some(found);
                            }
                        }
                        set_team_target_object(self.world, self.effects, self.id, victim);
                    }
                    victim
                }
            };
            self.ai.hunt.goal = victim;
            let idle = |b: &Self| {
                b.ai.hunt
                    .machine
                    .as_ref()
                    .and_then(|m| m.snapshot().current)
                    == Some(AI_IDLE)
            };
            if idle(self) && victim.is_some() {
                self.run_nest(Nest::Hunt, |m, b| m.set(AI_ATTACK_OBJECT, now, b).unwrap());
            }
            // An all-hunt player's units keep hunting with nothing left to find.
            if idle(self) && victim.is_none() && !self.world.units_should_hunt(self.id) {
                return sm::SUCCESS; // we killed everything
            }
        }
        // CONVERT_SLEEP_TO_CONTINUE: the sub-machine is updated every frame.
        let ret = self.run_nest(Nest::Hunt, |m, b| m.update(now, b));
        if ret > 0 { sm::CONTINUE } else { ret }
    }
    /// `AIAttackAreaState::update`: like the hunt, but the scan is for the closest
    /// enemy inside the area to guard (no team target), and finding none succeeds.
    pub(super) fn attack_area_update(&mut self) -> i32 {
        let now = self.world.now();
        if self.ai.hunt.machine.is_none() {
            return sm::FAILURE;
        }
        if now >= self.ai.hunt.next_scan {
            // "units which never auto-reload, like the Raptor".
            if self.world.out_of_ammo(self.id) {
                return sm::FAILURE;
            }
            self.ai.hunt.next_scan = now + ENEMY_SCAN_RATE;
            let Some(area) = self.ai.guard.area else {
                return sm::FAILURE;
            };
            // No line-of-sight check: everything is found.
            let victim = self.world.area_target(self.id, area, self.ctx.as_deref());
            self.ai.hunt.goal = victim;
            let idle = self
                .ai
                .hunt
                .machine
                .as_ref()
                .and_then(|m| m.snapshot().current)
                == Some(AI_IDLE);
            if idle && victim.is_some() {
                self.run_nest(Nest::Hunt, |m, b| m.set(AI_ATTACK_OBJECT, now, b).unwrap());
            }
            if victim.is_none() {
                return sm::SUCCESS;
            }
        }
        // CONVERT_SLEEP_TO_CONTINUE: the sub-machine is updated every frame.
        let ret = self.run_nest(Nest::Hunt, |m, b| m.update(now, b));
        if ret > 0 { sm::CONTINUE } else { ret }
    }
    /// `AIAttackSquadState::onEnter`: the attack-then-idle machine on the chosen victim.
    pub(super) fn attack_squad_enter(&mut self) -> i32 {
        let now = self.world.now();
        self.ai.hunt.machine = Some(hunt_machine());
        self.ai.hunt.used = true;
        self.ai.hunt.goal = self.squad_victim();
        self.run_nest(Nest::Hunt, |m, b| m.initialize(now, b))
    }
    /// `AIAttackSquadState::update`: while the nested machine attacks it runs every
    /// frame; once idle the next victim is chosen, and none left succeeds. The original's
    /// crate pickup never happens (`checkForCrateToPickup` never finds a crate).
    pub(super) fn attack_squad_update(&mut self) -> i32 {
        let now = self.world.now();
        if self.ai.hunt.machine.is_none() {
            return sm::FAILURE;
        }
        let ret = self.run_nest(Nest::Hunt, |m, b| m.update(now, b));
        let status = if ret > 0 { sm::CONTINUE } else { ret };
        let current = self
            .ai
            .hunt
            .machine
            .as_ref()
            .and_then(|m| m.snapshot().current);
        if current != Some(AI_IDLE) {
            return status;
        }
        let Some(victim) = self.squad_victim() else {
            return sm::SUCCESS;
        };
        self.ai.hunt.goal = Some(victim);
        self.run_nest(Nest::Hunt, |m, b| m.set(AI_ATTACK_OBJECT, now, b).unwrap());
        sm::CONTINUE
    }
    /// `AIAttackSquadState::chooseVictim`: an AI-controlled sleeping unit takes none
    /// and a passive one its last attacker; otherwise by difficulty (a player's
    /// command always hard, the script override normal) a random live member, the
    /// closest one, or the first live one.
    fn squad_victim(&mut self) -> Option<u32> {
        use crate::scripts::Difficulty;
        if self.world.ai_controlled(self.id) {
            if self.ai.attitude == super::AI_SLEEP {
                return None;
            }
            if self.ai.attitude == super::AI_PASSIVE {
                return self.world.last_damage_source(self.id);
            }
        }
        let mut difficulty = self.world.difficulty(self.id);
        if self.last_source == Some(super::CommandSource::Player) {
            difficulty = Difficulty::Hard;
        }
        if self.world.choose_victim_always_normal() {
            difficulty = Difficulty::Normal;
        }
        match difficulty {
            Difficulty::Easy => {
                let live = self.world.squad_live(&self.ai.squad);
                if live.is_empty() {
                    return None;
                }
                Some(live[self.rng.int(0, live.len() as i32 - 1) as usize])
            }
            Difficulty::Normal => self.world.closest_on_squad(self.id, &self.ai.squad),
            _ => self.world.squad_live(&self.ai.squad).first().copied(),
        }
    }
    /// `AIHuntState::onExit`: the machine is deleted, exiting its current state.
    pub(super) fn hunt_exit(&mut self) {
        if self.ai.hunt.machine.is_some() {
            self.run_nest(Nest::Hunt, |m, b| m.clear(b));
            self.ai.hunt.machine = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rgenerals_compat::random::Random;

    #[test]
    fn waypoint_links_never_lead_straight_back() {
        assert!(!has_next(&[], None));
        assert!(has_next(&[4], None));
        assert!(!has_next(&[4], Some(4)));
        assert!(has_next(&[4, 5], Some(4)));
        let mut rng = Random::new(1);
        for _ in 0..50 {
            assert_eq!(pick_link(&[4, 5], Some(4), &mut rng), 5);
            assert_ne!(pick_link(&[4, 5, 6], Some(5), &mut rng), 5);
        }
        // Without a prior link every link is drawn from one GameLogicRandomValue.
        let (mut a, mut b) = (Random::new(7), Random::new(7));
        let picked = pick_link(&[1, 2, 3], None, &mut a);
        assert_eq!(picked, [1, 2, 3][b.int(0, 2) as usize]);
    }
}
