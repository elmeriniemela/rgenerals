//! AIGuardState and its AIGuardMachine (AIGuard.cpp): return to the guard point,
//! idle-scan the inner area, attack what is found, chase for a while, and hit back at
//! attackers. Original source copyright Electronic Arts; see docs/LICENSE.md and
//! docs/NOTICE.md.
//!
//! Explicit boundaries: guarding objects or trigger areas, enter/hijack guards, team
//! target sharing, crates (the guard crate state ends at once), and the machine lock.
//! An aggressor attack uses the ported approach rather than the `follow` variant.
use super::{Bound, Nest, World};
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

/// `ExitConditions::ExitConditionsEnum`.
const OUTSIDE_RADIUS: u8 = 1;
const EXPIRED_DURATION: u8 = 2;
const NO_UNIT_FOUND: u8 = 4;

/// AIGuard.h `ExitConditions`: when the attack state should call itself done.
#[derive(Debug, Clone, Default)]
pub(super) struct Exit {
    conditions: u8,
    center: [f32; 3],
    radius_sqr: f32,
    give_up_frame: u32,
}
impl Exit {
    /// `ExitConditions::shouldExit`; `goal` is the machine goal object's position.
    pub(super) fn should_exit(&self, now: u32, goal: Option<[f32; 3]>) -> bool {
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
        }
        false
    }
}

/// The AI_GUARD state's carried data and its AIGuardMachine.
#[derive(Debug, Clone)]
pub(super) struct Guard {
    pub machine: Option<Machine>,
    /// The guard machine's goal object (the nemesis under attack).
    pub goal: Option<u32>,
    pub position: [f32; 3],
    pub mode: u8,
    pub nemesis: Option<u32>,
    exit: Exit,
    attack_live: bool,
    next_return_scan: u32,
    next_enemy_scan: u32,
    ret: MoveState,
    pub used: bool,
}
impl Guard {
    pub(super) fn new() -> Self {
        Self {
            machine: None,
            goal: None,
            position: [0.0; 3],
            mode: 0,
            nemesis: None,
            exit: Exit::default(),
            attack_live: false,
            next_return_scan: 0,
            next_enemy_scan: 0,
            ret: MoveState::default(),
            used: false,
        }
    }
    pub(super) fn hash_state(&self, crc: &mut rsage_compat::checksum::Crc) {
        crc.update(b"guard-v1");
        let snapshot = self.machine.as_ref().map(Machine::snapshot);
        for v in [
            snapshot.and_then(|s| s.current).unwrap_or(u32::MAX),
            snapshot.map_or(0, |s| s.sleep_till),
            self.goal.unwrap_or(u32::MAX),
            self.nemesis.unwrap_or(u32::MAX),
            u32::from(self.mode),
            u32::from(self.attack_live),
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

impl<W: World> Bound<'_, '_, W> {
    /// `AIGuardState::onEnter`: build the machine, enter its default state, then
    /// order it back to the guard point.
    pub(super) fn guard_enter(&mut self) -> i32 {
        let now = self.world.now();
        self.ai.guard.machine = Some(machine());
        self.ai.guard.nemesis = None;
        self.ai.guard.goal = None;
        self.ai.guard.attack_live = false;
        self.ai.guard.used = true;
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
    }
    fn mood_ranges(&self) -> (f32, f32, crate::ai::GuardData) {
        self.ai.mood.map_or((0.0, 0.0, Default::default()), |m| {
            (m.guard.inner_range, m.vision_range, m.guard)
        })
    }
    /// `AIGuardMachine::lookForInnerTarget`.
    fn look_for_inner_target(&mut self) -> bool {
        if !self.world.can_attack(self.id) {
            return false;
        }
        let (inner, _, _) = self.mood_ranges();
        let (center, flying) = (self.ai.guard.position, self.ai.guard.mode == FLYING_ONLY);
        match self.world.guard_target(self.id, center, inner, flying) {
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
    fn guard_attack_enter(&mut self, nemesis: u32, exit: Exit) -> i32 {
        self.ai.guard.exit = exit.clone();
        self.ai.goal_object = Some(nemesis);
        self.ai.guard.attack_live = true;
        if self.attack_enter(Some(&exit)) == sm::CONTINUE {
            sm::CONTINUE
        } else {
            // if we had no one to attack, we were successful
            sm::SUCCESS
        }
    }
    pub(super) fn guard_state_enter(&mut self, state: u32) -> i32 {
        let now = self.world.now();
        let (inner, outer, data) = self.mood_ranges();
        let position = self.ai.guard.position;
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
                };
                self.guard_attack_enter(nemesis, exit)
            }
            OUTER => {
                if self.ai.guard.mode == WITHOUT_PURSUIT {
                    return sm::SUCCESS;
                }
                let Some(nemesis) = self.nemesis() else {
                    return sm::SUCCESS;
                };
                let exit = Exit {
                    conditions: EXPIRED_DURATION | OUTSIDE_RADIUS | NO_UNIT_FOUND,
                    center: position,
                    radius_sqr: outer * outer,
                    give_up_frame: now.wrapping_add(data.chase_frames),
                };
                self.guard_attack_enter(nemesis, exit)
            }
            AGGRESSOR => {
                if let Some(source) = self.world.last_damage_source(self.id) {
                    self.ai.guard.nemesis = Some(source);
                }
                let Some(nemesis) = self.nemesis() else {
                    return sm::SUCCESS;
                };
                self.effects
                    .boundaries
                    .push("guard: aggressor attack uses the non-follow approach");
                let exit = Exit {
                    conditions: EXPIRED_DURATION | NO_UNIT_FOUND | OUTSIDE_RADIUS,
                    center: position,
                    radius_sqr: inner * inner,
                    give_up_frame: now.wrapping_add(data.chase_frames),
                };
                self.guard_attack_enter(nemesis, exit)
            }
            RETURN => {
                self.ai.guard.next_return_scan =
                    now.wrapping_add(self.rng.int(0, data.return_scan_rate as i32) as u32);
                let mut st = std::mem::take(&mut self.ai.guard.ret);
                let result = match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
                    (Some(m), Some(c)) => m.enter_guard_return(&mut st, c, position),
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
    pub(super) fn guard_state_update(&mut self, state: u32) -> i32 {
        let now = self.world.now();
        let (inner, _, data) = self.mood_ranges();
        match state {
            INNER | AGGRESSOR => {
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
    /// The guard machine's transition conditions.
    pub(super) fn guard_condition(&mut self, condition: u32) -> bool {
        condition == ATTACKED && self.world.attacker_to_return_fire(self.id).is_some()
    }
}
