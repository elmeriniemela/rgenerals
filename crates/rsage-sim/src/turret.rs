//! Zero Hour TurretAI's yaw-only state machine for a single controlled gun.
//! Pitch, linked turrets, sweep fire and position targets remain explicit boundaries.
use crate::state_machine::{self as sm, Bindings, Definition, Machine, Transition};
use rsage_compat::random::Random;
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;
use std::sync::OnceLock;

pub const IDLE: u32 = 0;
pub const IDLE_SCAN: u32 = 1;
pub const AIM: u32 = 2;
pub const FIRE: u32 = 3;
pub const RECENTER: u32 = 4;
pub const HOLD: u32 = 5;
const OUT_OF_RANGE: u32 = 0;
const REL_THRESH: f32 = 0.035;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub turn_rate: f32,
    pub natural_angle: f32,
    pub min_idle_scan_angle: f32,
    pub max_idle_scan_angle: f32,
    pub min_idle_scan_interval: u32,
    pub max_idle_scan_interval: u32,
    pub recenter_frames: u32,
    pub controlled_slots: u8,
}

#[derive(Debug, Clone, Copy)]
pub struct Inputs {
    /// PartitionManager::getRelativeAngle2D, relative to the owner's chassis.
    pub relative_angle: f32,
    pub victim_alive: bool,
    pub in_range: bool,
    pub preventing_aim: bool,
    pub weapon_ready: bool,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Snapshot {
    pub machine: sm::Snapshot,
    pub angle: f32,
    pub target: Option<u32>,
    pub next_idle_scan: u32,
    pub hold_until: u32,
    pub scan_angle: f32,
}

#[derive(Debug, Clone)]
pub struct Turret {
    data: Data,
    machine: Machine,
    angle: f32,
    target: Option<u32>,
    next_idle_scan: u32,
    hold_until: u32,
    scan_angle: f32,
}

struct Bound<'a> {
    data: Data,
    angle: &'a mut f32,
    next_idle_scan: &'a mut u32,
    hold_until: &'a mut u32,
    scan_angle: &'a mut f32,
    rng: &'a mut Random,
    now: u32,
    next_mood_check: u32,
    input: Option<Inputs>,
    shot: bool,
}

fn normalize(mut angle: f32) -> f32 {
    while angle > PI {
        angle -= 2.0 * PI;
    }
    while angle <= -PI {
        angle += 2.0 * PI;
    }
    angle
}

impl Bound<'_> {
    fn sleep_until(&self, deadline: u32) -> i32 {
        let earliest = deadline.min(self.next_mood_check);
        if earliest > self.now {
            (earliest - self.now) as i32
        } else {
            sm::CONTINUE
        }
    }
    fn turn(&mut self, desired: f32, modifier: f32, threshold: f32) -> bool {
        let desired = normalize(desired);
        let original = *self.angle;
        let turn_rate = self.data.turn_rate * modifier;
        let difference = normalize(desired - original);
        let actual = if difference.abs() < turn_rate {
            desired
        } else if difference > 0.0 {
            original + turn_rate
        } else {
            original - turn_rate
        };
        *self.angle = normalize(actual);
        (*self.angle - desired).abs() <= threshold
    }
}

impl Bindings for Bound<'_> {
    fn enter(&mut self, state: u32) -> i32 {
        match state {
            IDLE => {
                let delay = self.rng.int(
                    self.data.min_idle_scan_interval as i32,
                    self.data.max_idle_scan_interval as i32,
                ) as u32;
                *self.next_idle_scan = self.now.wrapping_add(delay);
                self.sleep_until(*self.next_idle_scan)
            }
            IDLE_SCAN => {
                if self.data.min_idle_scan_angle == 0.0 && self.data.max_idle_scan_angle == 0.0 {
                    return sm::SUCCESS;
                }
                *self.scan_angle = self.data.min_idle_scan_angle
                    + self.rng.real(
                        0.0,
                        self.data.max_idle_scan_angle - self.data.min_idle_scan_angle,
                    );
                if self.rng.int(0, 1) == 0 {
                    *self.scan_angle = -*self.scan_angle;
                }
                sm::CONTINUE
            }
            HOLD => {
                *self.hold_until = self.now.wrapping_add(self.data.recenter_frames);
                self.sleep_until(*self.hold_until)
            }
            AIM | FIRE | RECENTER => sm::CONTINUE,
            _ => unreachable!(),
        }
    }

    fn update(&mut self, state: u32) -> i32 {
        match state {
            IDLE => {
                if self.now >= *self.next_idle_scan {
                    sm::FAILURE
                } else {
                    self.sleep_until(*self.next_idle_scan)
                }
            }
            IDLE_SCAN => {
                if self.turn(self.data.natural_angle + *self.scan_angle, 0.5, 0.0) {
                    sm::SUCCESS
                } else {
                    sm::CONTINUE
                }
            }
            AIM => {
                let Some(input) = self.input.filter(|i| i.victim_alive) else {
                    return sm::FAILURE;
                };
                let aligned = self.turn(input.relative_angle, 1.0, REL_THRESH);
                if aligned && input.in_range && !input.preventing_aim {
                    sm::SUCCESS
                } else {
                    sm::CONTINUE
                }
            }
            FIRE => {
                let Some(input) = self.input.filter(|i| i.victim_alive) else {
                    return sm::FAILURE;
                };
                if !input.weapon_ready || !input.in_range {
                    return sm::FAILURE;
                }
                self.shot = true;
                sm::SUCCESS
            }
            HOLD => {
                if self.now >= *self.hold_until {
                    sm::SUCCESS
                } else {
                    self.sleep_until(*self.hold_until)
                }
            }
            RECENTER => {
                if self.turn(self.data.natural_angle, 0.5, 0.0) {
                    sm::SUCCESS
                } else {
                    sm::CONTINUE
                }
            }
            _ => unreachable!(),
        }
    }

    fn exit(&mut self, _: u32) {}
    fn condition(&mut self, _: u32, condition: u32) -> bool {
        condition == OUT_OF_RANGE && self.input.is_some_and(|i| !i.in_range)
    }
}

impl Turret {
    fn graph() -> Machine {
        static GRAPH: OnceLock<Machine> = OnceLock::new();
        GRAPH
            .get_or_init(|| {
                Machine::new(vec![
                    Definition {
                        id: IDLE,
                        success: IDLE,
                        failure: IDLE_SCAN,
                        transitions: vec![],
                    },
                    Definition {
                        id: IDLE_SCAN,
                        success: HOLD,
                        failure: HOLD,
                        transitions: vec![],
                    },
                    Definition {
                        id: AIM,
                        success: FIRE,
                        failure: HOLD,
                        transitions: vec![],
                    },
                    Definition {
                        id: FIRE,
                        success: AIM,
                        failure: AIM,
                        transitions: vec![Transition {
                            condition: OUT_OF_RANGE,
                            destination: AIM,
                        }],
                    },
                    Definition {
                        id: RECENTER,
                        success: IDLE,
                        failure: IDLE,
                        transitions: vec![],
                    },
                    Definition {
                        id: HOLD,
                        success: RECENTER,
                        failure: RECENTER,
                        transitions: vec![],
                    },
                ])
                .unwrap()
            })
            .clone()
    }

    /// TurretAI constructor: `initDefaultState` consumes the idle interval draw.
    pub fn new(data: Data, now: u32, rng: &mut Random) -> Self {
        let mut turret = Self {
            data,
            machine: Self::graph(),
            angle: data.natural_angle,
            target: None,
            next_idle_scan: 0,
            hold_until: 0,
            scan_angle: 0.0,
        };
        turret.bind(now, rng, None, now, |machine, bound| {
            machine.initialize(now, bound)
        });
        turret
    }

    fn bind<R>(
        &mut self,
        now: u32,
        rng: &mut Random,
        input: Option<Inputs>,
        next_mood_check: u32,
        f: impl FnOnce(&mut Machine, &mut Bound<'_>) -> R,
    ) -> R {
        f(
            &mut self.machine,
            &mut Bound {
                data: self.data,
                angle: &mut self.angle,
                next_idle_scan: &mut self.next_idle_scan,
                hold_until: &mut self.hold_until,
                scan_angle: &mut self.scan_angle,
                rng,
                now,
                next_mood_check,
                input,
                shot: false,
            },
        )
    }

    /// TurretAI::setTurretTargetObject, including same-state no-reentry behavior.
    pub fn set_target(
        &mut self,
        target: Option<u32>,
        now: u32,
        next_mood_check: u32,
        rng: &mut Random,
    ) {
        self.target = target;
        let state = self.machine.snapshot().current;
        let next = match target {
            Some(_) if !matches!(state, Some(AIM | FIRE)) => Some(AIM),
            None if matches!(state, Some(AIM | FIRE)) => Some(HOLD),
            _ => None,
        };
        if let Some(next) = next {
            self.bind(now, rng, None, next_mood_check, |machine, bound| {
                machine.set(next, now, bound).unwrap();
            });
        }
    }

    /// Update after the owner's body state machine and before its locomotor.
    pub fn update(
        &mut self,
        now: u32,
        rng: &mut Random,
        input: Option<Inputs>,
        next_mood_check: u32,
    ) -> (u32, Option<u32>) {
        let mut shot = false;
        let status = self.bind(now, rng, input, next_mood_check, |machine, bound| {
            let status = machine.update(now, bound);
            shot = bound.shot;
            status
        });
        (
            if status > 0 { status as u32 } else { 0 },
            shot.then_some(self.target).flatten(),
        )
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            machine: self.machine.snapshot(),
            angle: self.angle,
            target: self.target,
            next_idle_scan: self.next_idle_scan,
            hold_until: self.hold_until,
            scan_angle: self.scan_angle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Data {
        Data {
            turn_rate: 0.10471976,
            natural_angle: 0.0,
            min_idle_scan_angle: 0.0,
            max_idle_scan_angle: 0.0,
            min_idle_scan_interval: 9_999_999,
            max_idle_scan_interval: 9_999_999,
            recenter_frames: 150,
            controlled_slots: 0b111,
        }
    }
    fn ready(angle: f32) -> Inputs {
        Inputs {
            relative_angle: angle,
            victim_alive: true,
            in_range: true,
            preventing_aim: false,
            weapon_ready: true,
        }
    }

    #[test]
    fn constructor_aim_fire_hold_and_recenter_use_independent_turret_state() {
        let mut expected_rng = Random::new(7);
        expected_rng.int(9_999_999, 9_999_999);
        let mut rng = Random::new(7);
        let mut turret = Turret::new(data(), 0, &mut rng);
        assert_eq!(rng, expected_rng, "singleton idle interval still draws");
        assert_eq!(turret.snapshot().machine.current, Some(IDLE));
        assert_eq!(turret.snapshot().machine.sleep_till, 0);
        turret.set_target(Some(9), 1, 60, &mut rng);
        let mut first_shot = None;
        for tick in 1..45 {
            let (_, shot) = turret.update(tick, &mut rng, Some(ready(PI * 0.5)), 60);
            if shot.is_some() {
                first_shot = Some(tick);
                break;
            }
        }
        assert!(first_shot.is_some_and(|tick| tick > 10 && tick < 25));
        assert_eq!(turret.snapshot().target, Some(9));
        assert!((turret.snapshot().angle - PI * 0.5).abs() < REL_THRESH);

        let stopped = first_shot.unwrap() + 1;
        turret.set_target(None, stopped, 60, &mut rng);
        assert_eq!(turret.snapshot().machine.current, Some(HOLD));
        turret.update(stopped + 149, &mut rng, None, stopped + 300);
        assert_eq!(turret.snapshot().machine.current, Some(HOLD));
        turret.update(stopped + 150, &mut rng, None, stopped + 300);
        assert_eq!(turret.snapshot().machine.current, Some(RECENTER));
        for tick in stopped + 151..stopped + 200 {
            turret.update(tick, &mut rng, None, stopped + 300);
            if turret.snapshot().machine.current == Some(IDLE) {
                break;
            }
        }
        assert_eq!(turret.snapshot().machine.current, Some(IDLE));
        assert_eq!(turret.snapshot().angle, 0.0);
    }

    #[test]
    fn out_of_range_or_dead_target_cannot_fire_and_new_victim_keeps_aim_state() {
        let mut rng = Random::new(1);
        let mut turret = Turret::new(data(), 0, &mut rng);
        turret.set_target(Some(2), 1, 60, &mut rng);
        let mut out = ready(PI);
        out.in_range = false;
        for tick in 1..50 {
            assert_eq!(turret.update(tick, &mut rng, Some(out), 60).1, None);
        }
        let previous_angle = turret.snapshot().angle;
        turret.set_target(Some(3), 50, 60, &mut rng);
        assert_eq!(turret.snapshot().machine.current, Some(AIM));
        assert_eq!(turret.snapshot().angle, previous_angle);
        out.victim_alive = false;
        assert_eq!(turret.update(50, &mut rng, Some(out), 60).1, None);
        assert_eq!(turret.snapshot().machine.current, Some(HOLD));
    }

    #[test]
    fn turn_rate_follows_the_source_float_steps() {
        // C++ TurretAI::friend_turnTowardsAngle fragment at stock Humvee rate.
        let mut rng = Random::new(4);
        let mut turret = Turret::new(data(), 0, &mut rng);
        turret.set_target(Some(2), 1, 60, &mut rng);
        for tick in 1..=15 {
            turret.update(tick, &mut rng, Some(ready(PI * 0.5)), 60);
            let expected = match tick {
                1 => Some(0x3dd6_7750),
                5 => Some(0x3f06_0a92),
                10 => Some(0x3f86_0a92),
                15 => Some(0x3fc9_0fdb),
                _ => None,
            };
            if let Some(bits) = expected {
                assert_eq!(turret.snapshot().angle.to_bits(), bits, "tick {tick}");
            }
        }
        assert_eq!(turret.snapshot().machine.current, Some(FIRE));
    }
}
