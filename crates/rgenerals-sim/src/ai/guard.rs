//! AIGuardState and its AIGuardMachine (AIGuard.cpp): return to the guard point,
//! idle-scan the inner area, attack what is found, chase for a while, and hit back at
//! attackers. Original source copyright Electronic Arts; see docs/LICENSE.md and
//! docs/NOTICE.md.
//!
//! A trigger-area guard returns to the area's center and scans the closest enemy
//! inside the polygon within its radius, only shortly after objects changed areas.
//!
//! An object guard follows the guarded object's current position, falling back to
//! the (zero) guard point once it is gone, and returns when it moves.
//!
//! AI_GUARD_RETALIATE (AIGuardRetaliate.cpp) runs the same states with its own graph
//! and radii: it starts by attacking the aggressor, rejects buildings when scanning,
//! never pursues past the standard guard range and leaves the machine once its idle
//! scan finds nothing.
//!
//! An EnterGuard object (the stock Hijackers, which are also HijackGuard) scans for
//! enemy vehicles it can hijack instead of targets, and its inner state is an
//! AIEnterState against the nemesis.
//!
//! The guard crate state ends at once: `checkForCrateToPickup` clears
//! `m_crateCreated` before looking it up, so it never finds a crate.
//!
//! Explicit boundaries: the machine lock. An aggressor
//! attack uses the ported approach rather than the `follow` variant.
use super::{Bound, Nest, World, set_team_target_object, team_target_object};
use crate::motion::MoveState;
use crate::state_machine::{self as sm, Definition, Machine, Transition};

pub(super) const INNER: u32 = 5000;
pub(super) const IDLE: u32 = 5001;
pub(super) const OUTER: u32 = 5002;
pub(super) const RETURN: u32 = 5003;
pub(super) const GET_CRATE: u32 = 5004;
pub(super) const AGGRESSOR: u32 = 5005;
/// The transition condition `hasAttackedMeAndICanReturnFire`.
const ATTACKED: u32 = 0;
/// `GuardMode`: GUARDMODE_GUARD_WITHOUT_PURSUIT and GUARDMODE_GUARD_FLYING_UNITS_ONLY.
const WITHOUT_PURSUIT: u8 = 1;
const FLYING_ONLY: u8 = 2;
/// `GuardTargetType`.
const TARGET_NONE: u8 = 0;
pub(super) const TARGET_LOCATION: u8 = 1;
pub(super) const TARGET_OBJECT: u8 = 2;
pub(super) const TARGET_AREA: u8 = 3;

/// `ExitConditions::ExitConditionsEnum`.
const OUTSIDE_RADIUS: u8 = 1;
const EXPIRED_DURATION: u8 = 2;
const NO_UNIT_FOUND: u8 = 4;
/// `TunnelNetworkExitConditions`, which checks only the give-up frame.
const TUNNEL_TIMER: u8 = 8;

/// AIGuard.h `ExitConditions`: when the attack state should call itself done.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Exit {
    conditions: u8,
    center: [f32; 3],
    radius_sqr: f32,
    give_up_frame: u32,
    /// GuardRetaliateExitConditions: the owner never goes beyond this (squared)
    /// distance from the center.
    owner_range_sqr: Option<f32>,
}
impl Exit {
    /// `ExitConditions::shouldExit`; `goal` is the machine goal object's position.
    pub(super) fn should_exit(&self, now: u32, goal: Option<[f32; 3]>, owner: [f32; 3]) -> bool {
        if self.conditions == TUNNEL_TIMER {
            return now >= self.give_up_frame;
        }
        let Some(goal) = goal else {
            return self.conditions & NO_UNIT_FOUND != 0;
        };
        if self.conditions & EXPIRED_DURATION != 0 && now >= self.give_up_frame {
            return true;
        }
        if self.conditions & OUTSIDE_RADIUS != 0 {
            let (dx, dy) = (goal[0] - self.center[0], goal[1] - self.center[1]);
            if dx * dx + dy * dy > self.radius_sqr {
                return true;
            }
            if let Some(limit) = self.owner_range_sqr {
                let (dx, dy) = (owner[0] - self.center[0], owner[1] - self.center[1]);
                if dx * dx + dy * dy > limit {
                    return true;
                }
            }
        }
        false
    }
}

/// The AI_GUARD state's carried data and its AIGuardMachine.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Guard {
    /// AIUpdateInterface m_guardTargetType: the first guard command fills slot 1,
    /// later ones only slot 0, and the guard state reads slot 1.
    target_type: [u8; 2],
    /// AIUpdateInterface m_locationToGuard and m_areaToGuard.
    pub location: [f32; 3],
    pub area: Option<usize>,
    /// AIUpdateInterface m_objectToGuard.
    pub object: Option<u32>,
    pub machine: Option<Machine>,
    /// The guard machine's goal object (the nemesis under attack).
    pub goal: Option<u32>,
    /// AIGuardMachine m_positionToGuard and m_areaToGuard.
    position: [f32; 3],
    machine_area: Option<usize>,
    /// AIGuardMachine m_targetToGuard.
    machine_object: Option<u32>,
    /// AIGuardIdleState m_guardeePos (zero in a new machine).
    guardee: [f32; 2],
    pub mode: u8,
    pub nemesis: Option<u32>,
    exit: Exit,
    pub attack_live: bool,
    next_return_scan: u32,
    next_enemy_scan: u32,
    ret: MoveState,
    pub used: bool,
    /// The machine is AIGuardRetaliateMachine (state AI_GUARD_RETALIATE).
    pub retaliate: bool,
    /// The machine is AITNGuardMachine (state AI_GUARD_TUNNEL_NETWORK).
    #[serde(default)]
    pub tunnel: bool,
    /// AITNGuardInnerState::m_scanForEnemy: one scan per machine. The original never
    /// initializes it; a fresh machine is taken to allow the scan.
    #[serde(default)]
    scan_for_enemy: bool,
    /// The inner state runs an AIEnterState (EnterGuard) rather than an attack.
    #[serde(default)]
    enter_live: bool,
}
impl Guard {
    pub(super) fn new() -> Self {
        Self {
            target_type: [TARGET_NONE; 2],
            location: [0.0; 3],
            area: None,
            object: None,
            machine: None,
            goal: None,
            position: [0.0; 3],
            machine_area: None,
            machine_object: None,
            guardee: [0.0; 2],
            mode: 0,
            nemesis: None,
            exit: Exit::default(),
            attack_live: false,
            next_return_scan: 0,
            next_enemy_scan: 0,
            ret: MoveState::default(),
            used: false,
            retaliate: false,
            tunnel: false,
            scan_for_enemy: false,
            enter_live: false,
        }
    }
    pub(super) fn set_target(&mut self, kind: u8) {
        if self.target_type[1] == TARGET_NONE {
            self.target_type[1] = kind;
        } else {
            self.target_type[0] = kind;
        }
    }
    /// AIUpdateInterface::clearGuardTargetType (AIGuardState::onExit).
    fn clear_target(&mut self) {
        self.target_type = [TARGET_NONE, self.target_type[0]];
    }
    pub(super) fn hash_state(&self, crc: &mut rgenerals_compat::checksum::Crc) {
        crc.update(b"guard-v1");
        if let Some(object) = self.machine_object {
            crc.update(&object.to_le_bytes());
            for v in self.guardee {
                crc.update(&v.to_bits().to_le_bytes());
            }
        }
        if let Some(area) = self.machine_area.or(self.area) {
            crc.update(&[self.target_type[0], self.target_type[1]]);
            crc.update(&(area as u32).to_le_bytes());
            crc.update(&(self.machine_area.is_some() as u32).to_le_bytes());
        }
        let snapshot = self.machine.as_ref().map(Machine::snapshot);
        for v in [
            snapshot.and_then(|s| s.current).unwrap_or(u32::MAX),
            snapshot.map_or(0, |s| s.sleep_till),
            self.goal.unwrap_or(u32::MAX),
            self.nemesis.unwrap_or(u32::MAX),
            u32::from(self.mode),
            u32::from(self.attack_live),
            u32::from(self.retaliate) | u32::from(self.tunnel) << 1,
            self.next_return_scan,
            self.next_enemy_scan,
            self.exit.give_up_frame,
        ] {
            crc.update(&v.to_le_bytes());
        }
        for v in self.position {
            crc.update(&v.to_bits().to_le_bytes());
        }
        self.ret.hash_state(crc);
    }
}

/// AIGuardMachine's state graph (INNER is the default state).
pub(super) fn machine() -> Machine {
    let attacked = || {
        vec![Transition {
            condition: ATTACKED,
            destination: AGGRESSOR,
        }]
    };
    let state = |id, success, failure, transitions| Definition {
        id,
        success,
        failure,
        transitions,
    };
    Machine::new(vec![
        state(INNER, OUTER, OUTER, attacked()),
        state(RETURN, IDLE, INNER, attacked()),
        state(IDLE, INNER, RETURN, attacked()),
        state(OUTER, GET_CRATE, GET_CRATE, vec![]),
        state(GET_CRATE, RETURN, RETURN, vec![]),
        state(AGGRESSOR, INNER, INNER, vec![]),
    ])
    .unwrap()
}

/// AIGuardRetaliateMachine's state graph (the aggressor attack is the default).
fn retaliate_machine() -> Machine {
    let attacked = || {
        vec![Transition {
            condition: ATTACKED,
            destination: AGGRESSOR,
        }]
    };
    let state = |id, success, failure, transitions| Definition {
        id,
        success,
        failure,
        transitions,
    };
    Machine::new(vec![
        state(AGGRESSOR, RETURN, RETURN, vec![]),
        state(RETURN, IDLE, INNER, attacked()),
        state(IDLE, INNER, sm::EXIT_SUCCESS, attacked()),
        state(INNER, OUTER, OUTER, vec![]),
        state(OUTER, GET_CRATE, GET_CRATE, vec![]),
        state(GET_CRATE, RETURN, RETURN, vec![]),
    ])
    .unwrap()
}

/// AITNGuardMachine's state graph (RETURN is the default state).
fn tunnel_machine() -> Machine {
    let attacked = || {
        vec![Transition {
            condition: ATTACKED,
            destination: AGGRESSOR,
        }]
    };
    let state = |id, success, failure, transitions| Definition {
        id,
        success,
        failure,
        transitions,
    };
    Machine::new(vec![
        state(RETURN, IDLE, INNER, attacked()),
        state(IDLE, INNER, RETURN, vec![]),
        state(INNER, OUTER, OUTER, attacked()),
        state(OUTER, GET_CRATE, GET_CRATE, vec![]),
        state(GET_CRATE, RETURN, RETURN, vec![]),
        state(AGGRESSOR, RETURN, RETURN, vec![]),
    ])
    .unwrap()
}

/// `TunnelNetworkExitConditions`: the attack ends only once the chase time is up.
fn tunnel_exit(give_up_frame: u32) -> Exit {
    Exit {
        conditions: TUNNEL_TIMER,
        give_up_frame,
        ..Exit::default()
    }
}

impl<W: World> Bound<'_, '_, W> {
    /// `AIGuardRetaliateState::onEnter`: guard the goal position against the goal
    /// object, starting in the default (aggressor) state.
    pub(super) fn retaliate_enter(&mut self) -> i32 {
        let now = self.world.now();
        let g = &mut self.ai.guard;
        g.machine = Some(retaliate_machine());
        g.retaliate = true;
        g.goal = None;
        g.position = self.ai.goal_position;
        g.machine_area = None;
        g.machine_object = None;
        g.guardee = [0.0; 2];
        g.nemesis = self.ai.goal_object;
        g.attack_live = false;
        g.used = true;
        self.run_nest(Nest::Guard, |m, b| m.initialize(now, b))
    }
    /// `AIGuardState::onEnter`: build the machine, enter its default state, then
    /// order it back to the guard point.
    pub(super) fn guard_enter(&mut self) -> i32 {
        let now = self.world.now();
        self.ai.guard.machine = Some(machine());
        self.ai.guard.retaliate = false;
        self.ai.guard.nemesis = None;
        self.ai.guard.goal = None;
        // Tell the guarding machine what it is guarding with.
        let g = &mut self.ai.guard;
        g.position = [0.0; 3];
        g.machine_area = None;
        g.machine_object = None;
        g.guardee = [0.0; 2];
        match g.target_type[1] {
            TARGET_LOCATION => g.position = g.location,
            TARGET_OBJECT => g.machine_object = g.object.filter(|&o| self.world.exists(o)),
            TARGET_AREA => g.machine_area = g.area,
            _ => {}
        }
        self.ai.guard.attack_live = false;
        self.ai.guard.used = true;
        let status = self.run_nest(Nest::Guard, |m, b| m.initialize(now, b));
        if status == sm::FAILURE {
            return sm::FAILURE;
        }
        self.run_nest(Nest::Guard, |m, b| m.set(RETURN, now, b).unwrap())
    }
    /// `AITunnelNetworkGuardState::onEnter`: as the guard state, with AITNGuardMachine.
    pub(super) fn tunnel_guard_enter(&mut self) -> i32 {
        let now = self.world.now();
        let g = &mut self.ai.guard;
        g.machine = Some(tunnel_machine());
        g.retaliate = false;
        g.tunnel = true;
        g.scan_for_enemy = true;
        g.nemesis = None;
        g.goal = None;
        g.position = g.location;
        g.machine_area = None;
        g.machine_object = None;
        g.guardee = [0.0; 2];
        g.attack_live = false;
        g.used = true;
        let status = self.run_nest(Nest::Guard, |m, b| m.initialize(now, b));
        if status == sm::FAILURE {
            return sm::FAILURE;
        }
        self.run_nest(Nest::Guard, |m, b| m.set(RETURN, now, b).unwrap())
    }
    /// `AIGuardState::update`.
    pub(super) fn guard_update(&mut self) -> i32 {
        if self.ai.guard.machine.is_none() {
            return sm::FAILURE; // we actually already exited
        }
        let now = self.world.now();
        self.run_nest(Nest::Guard, |m, b| m.update(now, b))
    }
    /// `AIGuardState::onExit`: the machine is deleted, exiting its current state.
    pub(super) fn guard_exit(&mut self) {
        if self.ai.guard.machine.is_some() {
            self.run_nest(Nest::Guard, |m, b| m.clear(b));
            self.ai.guard.machine = None;
        }
        self.ai.guard.retaliate = false;
        self.ai.guard.tunnel = false;
        self.ai.guard.clear_target();
    }
    /// `findTargetToGuardByID`'s position, else the machine's guard point.
    fn guard_center(&self) -> [f32; 3] {
        self.ai
            .guard
            .machine_object
            .and_then(|o| self.world.facts(o))
            .map_or(self.ai.guard.position, |f| f.position)
    }
    fn guard_data(&self) -> crate::ai::GuardData {
        self.ai.mood.map(|m| m.guard).unwrap_or_default()
    }
    /// The guarded area's center and radius.
    fn area_shape(&self) -> Option<([f32; 3], f32)> {
        self.world.trigger_area(self.ai.guard.machine_area?)
    }
    /// `AIGuardMachine::lookForInnerTarget`.
    fn look_for_inner_target(&mut self) -> bool {
        if !self.world.can_attack(self.id) {
            return false;
        }
        // Check if the team auto-targets the same victim.
        if self.world.team_attacks_common_target(self.id)
            && let Some(victim) = team_target_object(self.world, self.effects, self.id)
        {
            self.ai.guard.nemesis = Some(victim);
            return true;
        }
        let mut center = self.guard_center();
        // getStdGuardRange
        let mut range = self.adjusted_vision_range(true);
        let area = self.ai.guard.machine_area;
        if area.is_some() {
            let check = self
                .world
                .triggers_changed()
                .wrapping_add(self.guard_data().scan_rate);
            if self.world.now() > check {
                return false;
            }
            let Some((c, radius)) = self.area_shape() else {
                return false;
            };
            (center, range) = (c, radius);
        }
        let retaliate = self.ai.guard.retaliate;
        let flying = !retaliate && self.ai.guard.mode == FLYING_ONLY;
        match self
            .world
            .guard_target(self.id, center, range, flying, area, retaliate)
        {
            Some(target) => {
                self.ai.guard.nemesis = Some(target);
                true
            }
            None => false,
        }
    }
    fn nemesis(&self) -> Option<u32> {
        self.ai.guard.nemesis.filter(|&n| self.world.exists(n))
    }
    /// Run an AIAttackState constructed with `exit` against the nemesis.
    fn guard_attack_enter(&mut self, nemesis: u32, exit: Exit, follow: bool) -> i32 {
        self.ai.guard.exit = exit.clone();
        self.ai.goal_object = Some(nemesis);
        self.ai.guard.attack_live = true;
        if self.attack_enter(Some(&exit), follow) == sm::CONTINUE {
            sm::CONTINUE
        } else {
            // if we had no one to attack, we were successful
            sm::SUCCESS
        }
    }
    pub(super) fn guard_state_enter(&mut self, state: u32) -> i32 {
        if self.ai.guard.tunnel {
            return self.tunnel_state_enter(state);
        }
        let now = self.world.now();
        let (inner, data) = (self.adjusted_vision_range(true), self.guard_data());
        let position = self.guard_center();
        // AIGuardInnerState / AIGuardRetaliateInnerState::onEnter: an EnterGuard
        // object enters (a HijackGuard hijacks) its nemesis.
        if state == INNER && self.world.enter_guard(self.id) {
            let Some(nemesis) = self.nemesis() else {
                return sm::SUCCESS; // unexpected NULL nemesis
            };
            self.ai.goal_object = Some(nemesis);
            self.ai.guard.goal = Some(nemesis);
            self.ai.guard.enter_live = true;
            return if self.enter_container() == sm::CONTINUE {
                sm::CONTINUE
            } else {
                sm::SUCCESS
            };
        }
        if self.ai.guard.retaliate && matches!(state, INNER | OUTER | AGGRESSOR) {
            return self.retaliate_attack_enter(state, position, inner, data.chase_frames);
        }
        match state {
            INNER => {
                let Some(nemesis) = self.nemesis() else {
                    return sm::SUCCESS; // unexpected NULL nemesis
                };
                let exit = Exit {
                    conditions: OUTSIDE_RADIUS | NO_UNIT_FOUND,
                    center: position,
                    radius_sqr: inner * inner,
                    give_up_frame: 0,
                    owner_range_sqr: None,
                };
                self.guard_attack_enter(nemesis, exit, false)
            }
            OUTER => {
                if self.ai.guard.mode == WITHOUT_PURSUIT {
                    return sm::SUCCESS;
                }
                let Some(nemesis) = self.nemesis() else {
                    return sm::SUCCESS;
                };
                let (mut center, mut range) = (position, self.adjusted_vision_range(false));
                if let Some((c, radius)) = self.area_shape() {
                    range = range.max(radius);
                    center = c;
                }
                let exit = Exit {
                    conditions: EXPIRED_DURATION | OUTSIDE_RADIUS | NO_UNIT_FOUND,
                    center,
                    radius_sqr: range * range,
                    give_up_frame: now.wrapping_add(data.chase_frames),
                    owner_range_sqr: None,
                };
                self.guard_attack_enter(nemesis, exit, false)
            }
            AGGRESSOR => {
                if let Some(source) = self.world.last_damage_source(self.id) {
                    self.ai.guard.nemesis = Some(source);
                }
                let Some(nemesis) = self.nemesis() else {
                    return sm::SUCCESS;
                };
                let exit = Exit {
                    conditions: EXPIRED_DURATION | NO_UNIT_FOUND | OUTSIDE_RADIUS,
                    center: position,
                    radius_sqr: inner * inner,
                    give_up_frame: now.wrapping_add(data.chase_frames),
                    owner_range_sqr: None,
                };
                self.guard_attack_enter(nemesis, exit, true)
            }
            RETURN => {
                self.ai.guard.next_return_scan =
                    now.wrapping_add(self.rng.int(0, data.return_scan_rate as i32) as u32);
                let goal = self.area_shape().map_or(position, |(c, _)| c);
                let mut st = std::mem::take(&mut self.ai.guard.ret);
                let result = match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
                    (Some(m), Some(c)) => m.enter_guard_return(&mut st, c, goal),
                    _ => sm::CONTINUE,
                };
                self.ai.guard.ret = st;
                result
            }
            IDLE => {
                self.ai.guard.next_enemy_scan =
                    now.wrapping_add(self.rng.int(0, data.scan_rate as i32) as u32);
                sm::CONTINUE
            }
            // AIGuardPickUpCrateState::onEnter: no crate exists to pick up.
            _ => sm::SUCCESS,
        }
    }
    /// AIGuardRetaliateInnerState, OuterState and AttackAggressorState::onEnter.
    fn retaliate_attack_enter(
        &mut self,
        state: u32,
        position: [f32; 3],
        inner: f32,
        chase_frames: u32,
    ) -> i32 {
        let now = self.world.now();
        let vision = self.adjusted_vision_range(false);
        if state == AGGRESSOR && self.nemesis().is_none() {
            // No nemesis: the object that damaged us last, when an enemy.
            if let Some(source) = self.world.last_damage_source(self.id)
                && self.world.enemies(self.id, source)
            {
                self.ai.guard.nemesis = Some(source);
            }
        }
        let Some(nemesis) = self.nemesis() else {
            return sm::SUCCESS; // unexpected NULL nemesis
        };
        let (conditions, radius, give_up_frame) = match state {
            INNER => (OUTSIDE_RADIUS | NO_UNIT_FOUND, 1.5 * inner, 0),
            OUTER => (
                EXPIRED_DURATION | OUTSIDE_RADIUS | NO_UNIT_FOUND,
                0.67 * (vision + inner),
                now.wrapping_add(chase_frames),
            ),
            _ => (
                EXPIRED_DURATION | OUTSIDE_RADIUS | NO_UNIT_FOUND,
                vision + inner,
                now.wrapping_add(chase_frames),
            ),
        };
        let exit = Exit {
            conditions,
            center: position,
            radius_sqr: radius * radius,
            give_up_frame,
            owner_range_sqr: Some(inner * inner),
        };
        self.guard_attack_enter(nemesis, exit, false)
    }
    pub(super) fn guard_state_update(&mut self, state: u32) -> i32 {
        if self.ai.guard.tunnel {
            return self.tunnel_state_update(state);
        }
        let now = self.world.now();
        let (inner, data) = (self.adjusted_vision_range(true), self.guard_data());
        match state {
            INNER if self.ai.guard.enter_live => self.update_enter(),
            INNER | AGGRESSOR => {
                if !self.ai.guard.attack_live {
                    return sm::SUCCESS;
                }
                // AIGuardInnerState::update: the exit center follows a guarded object.
                if state == INNER
                    && !self.ai.guard.retaliate
                    && let Some(f) = self
                        .ai
                        .guard
                        .machine_object
                        .and_then(|o| self.world.facts(o))
                {
                    self.ai.guard.exit.center = f.position;
                }
                let exit = self.ai.guard.exit.clone();
                self.attack_update(Some(&exit))
            }
            OUTER => {
                if !self.ai.guard.attack_live {
                    return sm::SUCCESS;
                }
                if let Some(goal) = self.ai.goal_object.and_then(|g| self.world.facts(g)) {
                    let center = self.ai.guard.exit.center;
                    let d = [
                        center[0] - goal.position[0],
                        center[1] - goal.position[1],
                        center[2] - goal.position[2],
                    ];
                    if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= inner * inner {
                        // reset the counter
                        self.ai.guard.exit.give_up_frame = now.wrapping_add(data.chase_frames);
                    }
                }
                let exit = self.ai.guard.exit.clone();
                self.attack_update(Some(&exit))
            }
            RETURN => {
                if now >= self.ai.guard.next_return_scan {
                    self.ai.guard.next_return_scan = now.wrapping_add(data.return_scan_rate);
                    if self.look_for_inner_target() {
                        return sm::FAILURE; // early termination: found a target
                    }
                }
                let mut st = std::mem::take(&mut self.ai.guard.ret);
                let result = match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
                    (Some(m), Some(c)) => m.update_move_to(&mut st, c),
                    _ => sm::CONTINUE,
                };
                self.ai.guard.ret = st;
                result
            }
            IDLE => {
                if now < self.ai.guard.next_enemy_scan {
                    return (self.ai.guard.next_enemy_scan - now) as i32;
                }
                self.ai.guard.next_enemy_scan = now.wrapping_add(data.scan_rate);
                if self.look_for_inner_target() {
                    return sm::SUCCESS;
                }
                // AIGuardRetaliateIdleState: nothing to attack leaves the machine.
                if self.ai.guard.retaliate {
                    return sm::FAILURE;
                }
                // See if the object we are guarding moved.
                if let Some(f) = self
                    .ai
                    .guard
                    .machine_object
                    .and_then(|o| self.world.facts(o))
                {
                    let limit = 4.0 * crate::pathfinding::CELL_SIZE * crate::pathfinding::CELL_SIZE;
                    for i in 0..2 {
                        let delta = self.ai.guard.guardee[i] - f.position[i];
                        if delta * delta > limit {
                            self.ai.guard.guardee = [f.position[0], f.position[1]];
                            return sm::FAILURE; // goes to the return state
                        }
                    }
                }
                (self.ai.guard.next_enemy_scan - now) as i32
            }
            _ => sm::SUCCESS,
        }
    }
    pub(super) fn guard_state_exit(&mut self, state: u32) {
        match state {
            INNER | OUTER | AGGRESSOR => {
                if self.ai.guard.attack_live {
                    self.attack_exit();
                    self.ai.guard.attack_live = false;
                }
                if state == INNER && self.ai.guard.enter_live {
                    self.ai.guard.enter_live = false;
                    self.ai.guard.goal = None;
                    if let Some(m) = self.motion.as_deref_mut() {
                        self.ai.enter.on_exit(m);
                        m.mover.ignored_obstacle = 0;
                    }
                }
                // The inner and aggressor states clear the team's target (the tunnel
                // machine's aggressor state only).
                if state == AGGRESSOR || (state == INNER && !self.ai.guard.tunnel) {
                    set_team_target_object(self.world, self.effects, self.id, None);
                }
            }
            // AITNGuardReturnState is an AIEnterState.
            RETURN if self.ai.guard.tunnel => {
                if let Some(m) = self.motion.as_deref_mut() {
                    self.ai.enter.on_exit(m);
                    m.mover.ignored_obstacle = 0;
                }
            }
            RETURN => {
                let mut st = std::mem::take(&mut self.ai.guard.ret);
                if let Some(m) = self.motion.as_deref_mut() {
                    st.on_exit(m);
                }
                self.ai.guard.ret = st;
            }
            _ => {}
        }
    }
    /// `findBestTunnel`: the owner's tunnel closest to `position` (2D), first wins ties.
    fn best_tunnel(&self, position: [f32; 3]) -> Option<u32> {
        let mut best: Option<(u32, f32)> = None;
        for (tunnel, p) in self.world.tunnels(self.id) {
            let (dx, dy) = (p[0] - position[0], p[1] - position[1]);
            let d = dx * dx + dy * dy;
            if best.is_none_or(|(_, b)| d < b) {
                best = Some((tunnel, d));
            }
        }
        best.map(|(t, _)| t)
    }
    /// `TunnelTracker::getCurNemesis`: a nemesis older than 4 seconds, dead or
    /// stealthed is forgotten.
    fn tunnel_nemesis(&mut self) -> Option<u32> {
        let (nemesis, stamp) = self
            .effects
            .tunnel_nemesis
            .unwrap_or_else(|| self.world.tunnel_nemesis(self.id))?;
        if stamp + 4 * 30 < self.world.now() || !self.world.nemesis_valid(nemesis) {
            self.effects.tunnel_nemesis = Some(None);
            return None;
        }
        Some(nemesis)
    }
    /// `TunnelTracker::updateNemesis`.
    fn update_tunnel_nemesis(&mut self, target: Option<u32>) {
        let now = self.world.now();
        match (self.tunnel_nemesis(), target) {
            (None, Some(t)) if self.world.nemesis_kind(t) => {
                self.effects.tunnel_nemesis = Some(Some((t, now)));
            }
            (Some(n), Some(t)) if n == t => self.effects.tunnel_nemesis = Some(Some((n, now))),
            _ => {}
        }
    }
    /// `AITNGuardMachine::lookForInnerTarget`.
    fn look_for_tunnel_target(&mut self) -> bool {
        if self.world.team_attacks_common_target(self.id)
            && let Some(victim) = team_target_object(self.world, self.effects, self.id)
        {
            self.ai.guard.nemesis = Some(victim);
            return true;
        }
        if let Some(nemesis) = self.tunnel_nemesis() {
            self.ai.guard.nemesis = Some(nemesis);
            return true;
        }
        let scan_rate = self.guard_data().scan_rate;
        for (tunnel, _) in self.world.tunnels(self.id) {
            if let Some(victim) = self.world.goal_object_of(tunnel)
                && self.world.enemies(self.id, victim)
            {
                self.ai.guard.nemesis = Some(victim);
                return true;
            }
            if let Some(attacker) = self.world.tunnel_attacker(self.id, tunnel, scan_rate) {
                self.ai.guard.nemesis = Some(attacker);
                set_team_target_object(self.world, self.effects, self.id, Some(attacker));
                self.update_tunnel_nemesis(Some(attacker));
                return true;
            }
        }
        false
    }
    /// Restart the attack state against the machine's goal object.
    fn tunnel_attack_restart(&mut self) -> i32 {
        self.ai.guard.attack_live = true;
        let exit = self.ai.guard.exit.clone();
        self.attack_enter(Some(&exit), false)
    }
    /// The AITNGuard states' onEnter.
    fn tunnel_state_enter(&mut self, state: u32) -> i32 {
        let now = self.world.now();
        let data = self.guard_data();
        match state {
            INNER | OUTER | AGGRESSOR => {
                if state == OUTER && self.ai.guard.mode == WITHOUT_PURSUIT {
                    return sm::SUCCESS;
                }
                if state == AGGRESSOR
                    && let Some(source) = self.world.last_damage_source(self.id)
                {
                    self.ai.guard.nemesis = Some(source);
                }
                let Some(nemesis) = self.nemesis() else {
                    return sm::SUCCESS; // unexpected NULL nemesis
                };
                if state == AGGRESSOR {
                    self.update_tunnel_nemesis(Some(nemesis));
                }
                let exit = tunnel_exit(now.wrapping_add(data.chase_frames));
                if self.world.contained(self.id) {
                    // A rider (DISABLED_HELD) cannot act on the attack it starts; it
                    // waits inside until the chase time is up or the victim is gone.
                    self.ai.guard.exit = exit;
                    self.ai.goal_object = Some(nemesis);
                    self.ai.guard.attack_live = false;
                    return sm::CONTINUE;
                }
                self.guard_attack_enter(nemesis, exit, state == AGGRESSOR)
            }
            RETURN => {
                self.ai.guard.next_return_scan =
                    now.wrapping_add(self.rng.int(0, data.return_scan_rate as i32) as u32);
                if self.world.contained(self.id) {
                    return sm::SUCCESS;
                }
                if let Some(victim) = team_target_object(self.world, self.effects, self.id) {
                    self.ai.guard.nemesis = Some(victim);
                    return sm::FAILURE; // fail to return goes to the inner attack state
                }
                let position = self.world.facts(self.id).map_or([0.0; 3], |f| f.position);
                let Some(tunnel) = self.best_tunnel(position) else {
                    return sm::FAILURE;
                };
                // The machine's goal, and friend_setGoalObject's outer goal.
                self.ai.goal_object = Some(tunnel);
                self.ai.guard.goal = Some(tunnel);
                self.enter_container()
            }
            IDLE => {
                self.ai.guard.next_enemy_scan =
                    now.wrapping_add(self.rng.int(0, data.scan_rate as i32) as u32);
                self.ai.guard.goal = None;
                sm::CONTINUE
            }
            // AITNGuardPickUpCrateState::onEnter: no crate to pick up.
            _ => sm::SUCCESS,
        }
    }
    /// The AITNGuard states' update.
    fn tunnel_state_update(&mut self, state: u32) -> i32 {
        let now = self.world.now();
        let data = self.guard_data();
        if matches!(state, INNER | OUTER | AGGRESSOR)
            && !self.ai.guard.attack_live
            && self.world.contained(self.id)
        {
            let goal = self.ai.goal_object.filter(|&g| self.world.exists(g));
            let expired = self.ai.guard.exit.should_exit(now, None, [0.0; 3]);
            return if expired || goal.is_none_or(|g| self.world.effectively_dead(g)) {
                sm::SUCCESS
            } else {
                sm::CONTINUE
            };
        }
        match state {
            INNER => {
                let team_victim = team_target_object(self.world, self.effects, self.id);
                match self.nemesis() {
                    None => {
                        let found = team_victim.or_else(|| self.tunnel_nemesis());
                        if let Some(nemesis) = found {
                            self.ai.guard.nemesis = Some(nemesis);
                            self.ai.guard.exit.give_up_frame = now.wrapping_add(data.chase_frames);
                            return sm::CONTINUE;
                        }
                        if self.ai.guard.scan_for_enemy {
                            self.ai.guard.scan_for_enemy = false; // we just do 1 scan
                            let range = self.adjusted_vision_range(true);
                            let position =
                                self.world.facts(self.id).map_or([0.0; 3], |f| f.position);
                            if let Some(nemesis) = self
                                .world
                                .guard_target(self.id, position, range, false, None, false)
                            {
                                if self.ai.guard.attack_live {
                                    self.attack_exit();
                                }
                                self.ai.goal_object = Some(nemesis);
                                self.update_tunnel_nemesis(Some(nemesis));
                                return self.tunnel_attack_restart();
                            }
                        }
                    }
                    Some(nemesis) => {
                        if let Some(victim) = team_victim.filter(|&v| v != nemesis) {
                            self.update_tunnel_nemesis(Some(nemesis));
                            self.ai.guard.nemesis = Some(victim);
                        }
                    }
                }
                if !self.ai.guard.attack_live {
                    return sm::SUCCESS;
                }
                let exit = self.ai.guard.exit.clone();
                self.attack_update(Some(&exit))
            }
            OUTER => {
                if !self.ai.guard.attack_live {
                    return sm::SUCCESS;
                }
                let goal = self.ai.goal_object.filter(|&g| self.world.exists(g));
                if goal.is_none() {
                    let nemesis = self.nemesis();
                    if nemesis.is_none() && self.world.team_attacks_common_target(self.id) {
                        self.ai.goal_object = team_target_object(self.world, self.effects, self.id);
                        return self.tunnel_attack_restart();
                    }
                }
                let exit = self.ai.guard.exit.clone();
                self.attack_update(Some(&exit))
            }
            AGGRESSOR => {
                if !self.ai.guard.attack_live {
                    return sm::SUCCESS;
                }
                if self.attack.snapshot().machine.current == Some(crate::attack::FIRE) {
                    let nemesis = self.nemesis();
                    self.update_tunnel_nemesis(nemesis);
                }
                let exit = self.ai.guard.exit.clone();
                self.attack_update(Some(&exit))
            }
            RETURN => {
                let found = team_target_object(self.world, self.effects, self.id)
                    .or_else(|| self.tunnel_nemesis());
                if let Some(nemesis) = found {
                    self.ai.guard.nemesis = Some(nemesis);
                    return sm::FAILURE; // fail to return goes to the inner attack state
                }
                match self.update_enter() {
                    sm::CONTINUE => sm::CONTINUE,
                    _ => sm::SUCCESS,
                }
            }
            IDLE => {
                if now < self.ai.guard.next_enemy_scan {
                    return (self.ai.guard.next_enemy_scan - now) as i32;
                }
                self.ai.guard.next_enemy_scan = now.wrapping_add(data.scan_rate);
                self.ai.guard.goal = None;
                let sleep = (self.ai.guard.next_enemy_scan - now) as i32;
                let contained = self.world.contained(self.id);
                if self.look_for_tunnel_target() {
                    let Some(nemesis) = self.nemesis() else {
                        return sm::CONTINUE;
                    };
                    if contained {
                        // Leave by the tunnel closest to the nemesis (never busy).
                        let at = self.world.facts(nemesis).map_or([0.0; 3], |f| f.position);
                        let Some(tunnel) = self.best_tunnel(at) else {
                            return sm::FAILURE;
                        };
                        self.effects.exit_in_a_hurry = Some(tunnel);
                        return sm::CONTINUE;
                    }
                    return sm::SUCCESS; // to the inner attack state
                }
                let position = self.world.facts(self.id).map_or([0.0; 3], |f| f.position);
                if !contained && self.best_tunnel(position).is_some() {
                    return sm::FAILURE; // return to a tunnel and enter it
                }
                sleep
            }
            _ => sm::SUCCESS,
        }
    }
    /// The guard machine's transition conditions.
    pub(super) fn guard_condition(&mut self, condition: u32) -> bool {
        condition == ATTACKED && self.world.attacker_to_return_fire(self.id).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// GuardRetaliateExitConditions also ends the attack once the owner itself is
    /// beyond the standard guard range of the guarded point.
    #[test]
    fn retaliation_exit_limits_the_owner_distance() {
        let exit = Exit {
            conditions: OUTSIDE_RADIUS | NO_UNIT_FOUND,
            center: [0.0; 3],
            radius_sqr: 300.0 * 300.0,
            give_up_frame: 0,
            owner_range_sqr: Some(100.0 * 100.0),
        };
        let goal = Some([250.0, 0.0, 0.0]);
        assert!(!exit.should_exit(5, goal, [90.0, 0.0, 0.0]));
        assert!(exit.should_exit(5, goal, [110.0, 0.0, 0.0]));
        assert!(exit.should_exit(5, None, [0.0; 3]));
        let guard = Exit {
            owner_range_sqr: None,
            ..exit
        };
        assert!(!guard.should_exit(5, goal, [110.0, 0.0, 0.0]));
    }
}
