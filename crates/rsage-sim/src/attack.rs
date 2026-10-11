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
struct Bound<'a> {
    aiming: &'a mut bool,
    firing: &'a mut bool,
    input: Inputs,
    shot: bool,
}
impl Bindings for Bound<'_> {
    fn enter(&mut self, state: u32) -> i32 {
        if state == AIM {
            *self.aiming = true;
        } else {
            *self.firing = true; /* preFireCurrentWeapon: stock Ranger delay is zero */
        }
        sm::CONTINUE
    }
    fn update(&mut self, state: u32) -> i32 {
        if !self.input.victim_alive {
            return sm::FAILURE;
        }
        if state == AIM {
            let aim_delta = self.input.aim_delta.max(0.035);
            if self.input.relative_angle.abs() < aim_delta && !self.input.preventing_aim {
                sm::SUCCESS
            } else {
                sm::CONTINUE
            }
        } else {
            match self.input.weapon_status {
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
        unreachable!("attack fixture has no dynamic transition predicates")
    }
}
impl Default for Attack {
    fn default() -> Self {
        Self {
            machine: Self::machine(),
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
        self.stop(now, input);
        self.machine = Self::machine();
        if !input.victim_alive {
            return;
        }
        self.machine.initialize(
            now,
            &mut Bound {
                aiming: &mut self.aiming,
                firing: &mut self.firing,
                input,
                shot: false,
            },
        );
    }
    pub fn stop(&mut self, now: u32, input: Inputs) {
        self.machine
            .set(
                sm::DONE,
                now,
                &mut Bound {
                    aiming: &mut self.aiming,
                    firing: &mut self.firing,
                    input,
                    shot: false,
                },
            )
            .unwrap();
    }
    pub fn update(&mut self, now: u32, input: Inputs) -> bool {
        // AIAttackState::update checks dead victims before updating its child.
        if !input.victim_alive {
            self.stop(now, input);
            return false;
        }
        let mut b = Bound {
            aiming: &mut self.aiming,
            firing: &mut self.firing,
            input,
            shot: false,
        };
        self.machine.update(now, &mut b);
        b.shot
    }
}
