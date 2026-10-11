//! Non-turret, already aligned/in-range attack-state bindings from AIStates.cpp.
//! Predicates are explicit fixture inputs; geometry, chase and player messages
//! are not implemented by these bindings. See docs/ATTACK.md.
use crate::state_machine::{self as sm, Bindings, Definition, Machine};
use serde::Serialize;

pub const AIM: u32 = 2;
pub const FIRE: u32 = 3;
#[derive(Debug, Clone, Copy)]
pub struct Inputs {
    pub victim_alive: bool,
    pub relative_angle: f32,
    pub aim_delta: f32,
    pub preventing_aim: bool,
    pub weapon_status: WeaponStatus,
}
/// Providers are consulted at each callback; production contexts resolve IDs in a world.
pub trait Context {
    fn inputs(&self) -> Inputs;
}
impl Context for Inputs {
    fn inputs(&self) -> Inputs {
        *self
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponStatus {
    Ready,
    PreAttack,
    NotReady,
}
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Snapshot {
    pub machine: sm::Snapshot,
    pub aiming: bool,
    pub firing: bool,
}
#[derive(Debug, Clone)]
pub struct Attack {
    machine: Machine,
    aiming: bool,
    firing: bool,
}
struct Bound<'a, C: Context> {
    aiming: &'a mut bool,
    firing: &'a mut bool,
    context: &'a C,
    shot: bool,
}
impl<C: Context> Bindings for Bound<'_, C> {
    fn enter(&mut self, state: u32) -> i32 {
        if state == AIM {
            *self.aiming = true;
        } else {
            *self.firing = true; /* preFireCurrentWeapon: stock Ranger delay is zero */
        }
        sm::CONTINUE
    }
    fn update(&mut self, state: u32) -> i32 {
        if !self.context.inputs().victim_alive {
            return sm::FAILURE;
        }
        if state == AIM {
            let aim_delta = self.context.inputs().aim_delta.max(0.035);
            if self.context.inputs().relative_angle.abs() < aim_delta
                && !self.context.inputs().preventing_aim
            {
                sm::SUCCESS
            } else {
                sm::CONTINUE
            }
        } else {
            match self.context.inputs().weapon_status {
                WeaponStatus::PreAttack => sm::CONTINUE,
                WeaponStatus::NotReady => sm::FAILURE,
                WeaponStatus::Ready => {
                    self.shot = true;
                    sm::SUCCESS
                }
            }
        }
    }
    fn exit(&mut self, state: u32) {
        if state == AIM {
            *self.aiming = false;
        } else {
            *self.firing = false;
        }
    }
    fn condition(&mut self, _: u32, _: u32) -> bool {
        // This fixed graph has no condition edges. Context supplies its update
        // predicates; configurable graphs are not accepted by this adapter.
        false
    }
}
impl Default for Attack {
    fn default() -> Self {
        Self {
            machine: {
                static GRAPH: std::sync::OnceLock<Machine> = std::sync::OnceLock::new();
                GRAPH.get_or_init(Self::machine).clone()
            },
            aiming: false,
            firing: false,
        }
    }
}
impl Attack {
    fn machine() -> Machine {
        Machine::new(vec![
            Definition {
                id: AIM,
                success: FIRE,
                failure: sm::EXIT_FAILURE,
                transitions: vec![],
            },
            Definition {
                id: FIRE,
                success: AIM,
                failure: AIM,
                transitions: vec![],
            },
        ])
        .unwrap()
    }
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            machine: self.machine.snapshot(),
            aiming: self.aiming,
            firing: self.firing,
        }
    }
    pub fn start(&mut self, now: u32, input: Inputs) {
        self.start_with(now, &input);
    }
    pub fn start_with(&mut self, now: u32, context: &impl Context) {
        self.stop_with(now, context);
        self.machine.reset();
        if !context.inputs().victim_alive {
            return;
        }
        self.machine.initialize(
            now,
            &mut Bound {
                aiming: &mut self.aiming,
                firing: &mut self.firing,
                context,
                shot: false,
            },
        );
    }
    /// AttackStateMachine construction + initDefaultState (AIAttackState::onEnter).
    pub fn begin(&mut self, now: u32, context: &impl Context) -> i32 {
        self.machine.reset();
        self.aiming = false;
        self.firing = false;
        self.machine.initialize(
            now,
            &mut Bound {
                aiming: &mut self.aiming,
                firing: &mut self.firing,
                context,
                shot: false,
            },
        )
    }
    /// updateStateMachine of the child machine; returns its status and whether it fired.
    pub fn step(&mut self, now: u32, context: &impl Context) -> (i32, bool) {
        let mut b = Bound {
            aiming: &mut self.aiming,
            firing: &mut self.firing,
            context,
            shot: false,
        };
        let status = self.machine.update(now, &mut b);
        (status, b.shot)
    }
    pub fn stop(&mut self, now: u32, input: Inputs) {
        self.stop_with(now, &input);
    }
    pub fn stop_with(&mut self, now: u32, context: &impl Context) {
        self.machine
            .set(
                sm::DONE,
                now,
                &mut Bound {
                    aiming: &mut self.aiming,
                    firing: &mut self.firing,
                    context,
                    shot: false,
                },
            )
            .unwrap();
    }
    pub fn update(&mut self, now: u32, input: Inputs) -> bool {
        self.update_with(now, &input)
    }
    pub fn update_with(&mut self, now: u32, context: &impl Context) -> bool {
        // AIAttackState::update checks dead victims before updating its child.
        if !context.inputs().victim_alive {
            self.stop_with(now, context);
            return false;
        }
        let mut b = Bound {
            aiming: &mut self.aiming,
            firing: &mut self.firing,
            context,
            shot: false,
        };
        self.machine.update(now, &mut b);
        b.shot
    }
}
