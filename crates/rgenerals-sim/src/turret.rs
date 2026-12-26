//! Zero Hour TurretAI's state machine for a single controlled gun: yaw, and pitch for
//! turrets that fire at a fixed `FirePitch`. Target-relative pitch, linked turrets,
//! sweep fire and position targets remain explicit boundaries.
use crate::state_machine::{self as sm, Bindings, Definition, Machine, Transition};
use rgenerals_compat::random::Random;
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
    /// `TurretFireAngleSweep` per weapon slot: while firing, the turret swings this
    /// far either side of the target.
    #[serde(default)]
    pub sweep: [f32; 3],
    /// `TurretSweepSpeedModifier` per weapon slot: the turn rate factor while sweeping.
    #[serde(default = "unit_sweep_speed")]
    pub sweep_speed: [f32; 3],
    pub natural_angle: f32,
    pub min_idle_scan_angle: f32,
    pub max_idle_scan_angle: f32,
    pub min_idle_scan_interval: u32,
    pub max_idle_scan_interval: u32,
    pub recenter_frames: u32,
    pub controlled_slots: u8,
    /// `FiresWhileTurning`: a recent shot keeps the rotation sound going.
    #[serde(default)]
    pub fires_while_turning: bool,
    /// `AllowsPitch` turrets turn their pitch at `pitch_rate` toward `fire_pitch`
    /// while aiming and back to `natural_pitch` otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<Pitch>,
    /// The AIUpdate's `TurretsLinked`: every turret takes the attack's target and a
    /// position shot fires all weapon slots.
    #[serde(default)]
    pub linked: bool,
}
fn unit_sweep_speed() -> [f32; 3] {
    [1.0; 3]
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pitch {
    pub pitch_rate: f32,
    pub natural_pitch: f32,
    /// `FirePitch`; zero aims at the target (bounded by `MinPhysicalPitch`, raised
    /// by `GroundUnitPitch` for ground targets).
    pub fire_pitch: f32,
    #[serde(default)]
    pub min_pitch: f32,
    #[serde(default)]
    pub ground_unit_pitch: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Inputs {
    /// PartitionManager::getRelativeAngle2D, relative to the owner's chassis.
    pub relative_angle: f32,
    pub victim_alive: bool,
    pub in_range: bool,
    pub preventing_aim: bool,
    pub weapon_ready: bool,
    /// `Weapon::getStatus() == PRE_ATTACK`.
    pub pre_attack: bool,
    /// `getVectorTo(FROM_CENTER_3D)` toward the target, lowered by half the
    /// owner's height, for target-relative pitch.
    pub pitch_vector: [f32; 3],
    /// The target counts as a ground unit (immobile, or doing ground movement).
    pub ground_target: bool,
    /// The current weapon's `getAttackRange`.
    pub attack_range: f32,
    /// The current weapon slot (its sweep).
    pub slot: usize,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Snapshot {
    pub machine: sm::Snapshot,
    pub angle: f32,
    pub pitch: f32,
    pub target: Option<u32>,
    pub idle_mood_target: bool,
    pub idle_target_team: Option<u32>,
    pub next_idle_scan: u32,
    pub hold_until: u32,
    pub scan_angle: f32,
}
/// Weapon calls the FIRE state makes on the owner (`AIAttackFireWeaponState`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fire {
    /// `onEnter`: `preFireCurrentWeapon`.
    pub pre_fire: bool,
    /// `onExit` while still PRE_ATTACK: `setPreAttackFinishedFrame(0)`.
    pub cancel_pre_attack: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Turret {
    data: Data,
    machine: Machine,
    angle: f32,
    pitch: f32,
    target: Option<u32>,
    idle_mood_target: bool,
    idle_target_team: Option<u32>,
    next_idle_scan: u32,
    hold_until: u32,
    scan_angle: f32,
    /// `m_playRotSound || m_playPitchSound` and `m_continuousFireExpirationFrame`
    /// (presentation only).
    sound: bool,
    sweep_until: u32,
    /// `m_positiveSweep`.
    positive_sweep: bool,
    /// MODELCONDITION_TURRET_ROTATE: `friend_turnTowardsAngle`'s last call stepped
    /// short of its goal.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    rotating: bool,
}

struct Bound<'a> {
    data: Data,
    /// friend_isSweepEnabled: a shot within ENABLE_SWEEP_FRAME_COUNT frames.
    sweep_enabled: bool,
    positive_sweep: &'a mut bool,
    rotating: &'a mut bool,
    angle: &'a mut f32,
    pitch: &'a mut f32,
    next_idle_scan: &'a mut u32,
    hold_until: &'a mut u32,
    scan_angle: &'a mut f32,
    rng: &'a mut Random,
    now: u32,
    next_mood_check: u32,
    input: Option<Inputs>,
    shot: bool,
    fire: Fire,
    /// A turn or pitch step short of its goal (`m_playRotSound`/`m_playPitchSound`).
    turning: bool,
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

/// TurretAIAimTurretState's desired pitch.
fn desired_pitch(p: &Pitch, input: &Inputs) -> f32 {
    if p.fire_pitch > 0.0 {
        return p.fire_pitch;
    }
    let v = input.pitch_vector;
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let actual = if length > 0.0 {
        rgenerals_compat::numeric::asin(v[2] / length)
    } else {
        0.0
    };
    let mut desired = actual;
    if desired < p.min_pitch {
        desired = p.min_pitch;
    }
    if p.ground_unit_pitch > 0.0 && input.ground_target {
        let range = if input.attack_range < 1.0 {
            1.0
        } else {
            input.attack_range
        };
        // As the unit gets closer, reduce the pitch so we don't shoot over him.
        desired = actual + p.ground_unit_pitch * (length / range);
        if desired < p.min_pitch {
            desired = p.min_pitch;
        }
    }
    desired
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
            self.turning = true;
            original + turn_rate
        } else {
            self.turning = true;
            original - turn_rate
        };
        *self.rotating = difference.abs() >= turn_rate;
        *self.angle = normalize(actual);
        (*self.angle - desired).abs() <= threshold
    }
    /// `friend_turnTowardsPitch`: aligned at once without `AllowsPitch`.
    fn turn_pitch(&mut self, desired: f32, modifier: f32) -> bool {
        let Some(p) = self.data.pitch else {
            return true;
        };
        let desired = normalize(desired);
        let actual = *self.pitch;
        let rate = p.pitch_rate * modifier;
        let difference = normalize(desired - actual);
        let actual = if difference.abs() < rate {
            desired
        } else if difference > 0.0 {
            self.turning = true;
            actual + rate
        } else {
            self.turning = true;
            actual - rate
        };
        *self.pitch = normalize(actual);
        *self.pitch == desired
    }
    fn natural_pitch(&self) -> f32 {
        self.data.pitch.map_or(0.0, |p| p.natural_pitch)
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
            FIRE => {
                self.fire.pre_fire = true;
                sm::CONTINUE
            }
            AIM | RECENTER => sm::CONTINUE,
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
                let angle = self.turn(self.data.natural_angle + *self.scan_angle, 0.5, 0.0);
                let pitch = self.turn_pitch(self.natural_pitch(), 0.5);
                if angle && pitch {
                    sm::SUCCESS
                } else {
                    sm::CONTINUE
                }
            }
            AIM => {
                let Some(input) = self.input.filter(|i| i.victim_alive) else {
                    return sm::FAILURE;
                };
                // A sweeping weapon aims past the target, alternating sides each time
                // the turret gets there, at the sweep speed; it is aligned (even with
                // the sweep disabled) while within the sweep angle of the target.
                let sweep = self.data.sweep[input.slot];
                let (mut aim, mut modifier) = (input.relative_angle, 1.0);
                if sweep > 0.0 && self.sweep_enabled {
                    aim += if *self.positive_sweep { sweep } else { -sweep };
                    modifier = self.data.sweep_speed[input.slot];
                }
                let mut aligned = self.turn(aim, modifier, REL_THRESH);
                if sweep > 0.0 {
                    if aligned {
                        *self.positive_sweep = !*self.positive_sweep;
                    }
                    aligned = normalize(input.relative_angle - *self.angle).abs() < sweep;
                }
                let pitched = match self.data.pitch {
                    Some(p) => {
                        let desired = desired_pitch(&p, &input);
                        self.turn_pitch(desired, 1.0)
                    }
                    None => true,
                };
                if aligned && pitched && input.in_range && !input.preventing_aim {
                    sm::SUCCESS
                } else {
                    sm::CONTINUE
                }
            }
            FIRE => {
                let Some(input) = self.input.filter(|i| i.victim_alive) else {
                    return sm::FAILURE;
                };
                if input.pre_attack {
                    return sm::CONTINUE;
                }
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
                let angle = self.turn(self.data.natural_angle, 0.5, 0.0);
                let pitch = self.turn_pitch(self.natural_pitch(), 0.5);
                if angle && pitch {
                    sm::SUCCESS
                } else {
                    sm::CONTINUE
                }
            }
            _ => unreachable!(),
        }
    }

    fn exit(&mut self, state: u32) {
        // The owner clears the pre-attack frame only while the weapon is PRE_ATTACK.
        if state == FIRE {
            self.fire.cancel_pre_attack = true;
        }
    }
    fn condition(&mut self, _: u32, condition: u32) -> bool {
        condition == OUT_OF_RANGE && self.input.is_some_and(|i| !i.in_range)
    }
}

impl Turret {
    /// TurretAI::isWeaponSlotOnTurret.
    pub fn controls(&self, slot: usize) -> bool {
        self.data.controlled_slots & (1 << slot) != 0
    }
    /// Whether the turret aims for weapon `slot`: it controls it, or the turrets are
    /// linked (setTurretTargetObject/Position keep the target when linked).
    pub fn aims_for(&self, slot: usize) -> bool {
        self.data.linked || self.controls(slot)
    }
    pub fn linked(&self) -> bool {
        self.data.linked
    }
    /// ControlledWeaponSlots as a slot mask.
    pub fn controlled_slots(&self) -> u8 {
        self.data.controlled_slots
    }
    /// `getTurretTurnRate() != 0`.
    pub fn turns(&self) -> bool {
        self.data.turn_rate != 0.0
    }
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
            pitch: data.pitch.map_or(0.0, |p| p.natural_pitch),
            target: None,
            idle_mood_target: false,
            idle_target_team: None,
            next_idle_scan: 0,
            hold_until: 0,
            scan_angle: 0.0,
            sound: false,
            sweep_until: 0,
            positive_sweep: true,
            rotating: false,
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
                sweep_enabled: self.sweep_until != 0 && self.sweep_until > now,
                positive_sweep: &mut self.positive_sweep,
                rotating: &mut self.rotating,
                angle: &mut self.angle,
                pitch: &mut self.pitch,
                next_idle_scan: &mut self.next_idle_scan,
                hold_until: &mut self.hold_until,
                scan_angle: &mut self.scan_angle,
                rng,
                now,
                next_mood_check,
                input,
                shot: false,
                fire: Fire::default(),
                turning: false,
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
    ) -> Fire {
        self.target = target;
        self.idle_mood_target = false;
        self.idle_target_team = None;
        let state = self.machine.snapshot().current;
        let next = match target {
            Some(_) if !matches!(state, Some(AIM | FIRE)) => Some(AIM),
            None if matches!(state, Some(AIM | FIRE)) => Some(HOLD),
            _ => None,
        };
        let mut fire = Fire::default();
        if let Some(next) = next {
            self.bind(now, rng, None, next_mood_check, |machine, bound| {
                machine.set(next, now, bound).unwrap();
                fire = bound.fire;
            });
        }
        fire
    }

    pub fn set_idle_target(
        &mut self,
        target: u32,
        team: Option<u32>,
        now: u32,
        next_mood_check: u32,
        rng: &mut Random,
    ) -> Fire {
        let fire = self.set_target(Some(target), now, next_mood_check, rng);
        self.idle_mood_target = true;
        self.idle_target_team = team;
        fire
    }

    /// Update after the owner's body state machine and before its locomotor.
    pub fn update(
        &mut self,
        now: u32,
        rng: &mut Random,
        input: Option<Inputs>,
        next_mood_check: u32,
    ) -> (u32, Option<u32>, Fire) {
        let cleared =
            if self.idle_mood_target && input.is_none_or(|i| !i.victim_alive || !i.in_range) {
                self.set_target(None, now, next_mood_check, rng)
            } else {
                Fire::default()
            };
        let mut shot = false;
        let mut fire = Fire::default();
        let mut turning = false;
        // TurretAI::updateTurretAI: the sound flags reset unless a recent shot of a
        // FiresWhileTurning turret keeps them.
        if !self.data.fires_while_turning || self.sweep_until <= now {
            self.sound = false;
        }
        let status = self.bind(now, rng, input, next_mood_check, |machine, bound| {
            let status = machine.update(now, bound);
            shot = bound.shot;
            fire = bound.fire;
            turning = bound.turning;
            status
        });
        self.sound |= turning;
        if shot {
            // ENABLE_SWEEP_FRAME_COUNT.
            self.sweep_until = now + 3;
        }
        fire.cancel_pre_attack |= cleared.cancel_pre_attack;
        (
            if status > 0 { status as u32 } else { 0 },
            shot.then_some(self.target).flatten(),
            fire,
        )
    }

    /// Whether the TurretMoveLoop plays (`startRotOrPitchSound`).
    pub fn sound(&self) -> bool {
        self.sound
    }
    /// MODELCONDITION_TURRET_ROTATE.
    pub fn rotating(&self) -> bool {
        self.rotating
    }
    /// `TurretAI::recenterTurret`.
    pub fn recenter(&mut self, now: u32, next_mood_check: u32, rng: &mut Random) {
        self.bind(now, rng, None, next_mood_check, |machine, bound| {
            machine.set(RECENTER, now, bound).unwrap();
        });
    }
    /// `TurretAI::isTurretInNaturalPosition` (an object under construction counts as
    /// centered; the caller checks that).
    pub fn natural(&self) -> bool {
        self.angle == self.data.natural_angle
            && self.pitch == self.data.pitch.map_or(0.0, |p| p.natural_pitch)
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            machine: self.machine.snapshot(),
            angle: self.angle,
            pitch: self.pitch,
            target: self.target,
            idle_mood_target: self.idle_mood_target,
            idle_target_team: self.idle_target_team,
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
            sweep: [0.0; 3],
            sweep_speed: [1.0; 3],
            natural_angle: 0.0,
            min_idle_scan_angle: 0.0,
            max_idle_scan_angle: 0.0,
            min_idle_scan_interval: 9_999_999,
            max_idle_scan_interval: 9_999_999,
            recenter_frames: 150,
            controlled_slots: 0b111,
            fires_while_turning: false,
            pitch: None,
            linked: false,
        }
    }
    fn ready(angle: f32) -> Inputs {
        Inputs {
            relative_angle: angle,
            victim_alive: true,
            in_range: true,
            preventing_aim: false,
            weapon_ready: true,
            pre_attack: false,
            pitch_vector: [1.0, 0.0, 0.0],
            ground_target: true,
            attack_range: 100.0,
            slot: 0,
        }
    }

    #[test]
    fn an_opportunity_target_leaving_range_cancels_its_pending_shot() {
        let mut rng = Random::new(7);
        let mut turret = Turret::new(data(), 0, &mut rng);
        turret.set_idle_target(9, Some(3), 0, 60, &mut rng);
        let waiting = Inputs {
            pre_attack: true,
            ..ready(0.0)
        };
        for tick in 0..4 {
            assert!(turret.update(tick, &mut rng, Some(waiting), 60).1.is_none());
        }
        assert_eq!(turret.snapshot().machine.current, Some(FIRE));
        let (_, shot, calls) = turret.update(
            4,
            &mut rng,
            Some(Inputs {
                in_range: false,
                ..waiting
            }),
            60,
        );
        assert!(shot.is_none());
        assert!(calls.cancel_pre_attack);
        assert!(turret.snapshot().target.is_none());
        assert!(!turret.snapshot().idle_mood_target);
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
            let (_, shot, _) = turret.update(tick, &mut rng, Some(ready(PI * 0.5)), 60);
            if tick == 2 {
                assert!(turret.rotating(), "TURRET_ROTATE while turning");
            }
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
        assert!(!turret.rotating(), "cleared once it snaps onto its goal");
    }

    /// TurretAIAimTurretState::update with TurretFireAngleSweep (the Ambulance's 25
    /// degrees): once firing, the turret aims past the target on alternate sides,
    /// flipping on arrival, and keeps firing while within the sweep of the target.
    #[test]
    fn a_firing_turret_sweeps_across_its_target() {
        let sweep = 25.0_f32.to_radians();
        let mut rng = Random::new(7);
        let mut turret = Turret::new(
            Data {
                sweep: [sweep, 0.0, 0.0],
                ..data()
            },
            0,
            &mut rng,
        );
        turret.set_target(Some(9), 1, 600, &mut rng);
        let (mut low, mut high, mut shots) = (0.0_f32, 0.0_f32, 0);
        for tick in 1..90 {
            let (_, shot, _) = turret.update(tick, &mut rng, Some(ready(0.0)), 600);
            shots += shot.is_some() as u32;
            let angle = turret.snapshot().angle;
            (low, high) = (low.min(angle), high.max(angle));
            assert!(angle.abs() <= sweep + REL_THRESH, "stays within the sweep");
        }
        assert!(high > sweep - REL_THRESH && low < -sweep + REL_THRESH);
        assert!(shots > 20, "fires throughout the sweep");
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
    fn fire_pitch_gates_aim_and_pre_attack_holds_the_fire_state() {
        let mut rng = Random::new(3);
        let mut d = data();
        d.pitch = Some(Pitch {
            pitch_rate: 0.1,
            natural_pitch: 0.0,
            fire_pitch: 1.0,
            min_pitch: 0.0,
            ground_unit_pitch: 0.0,
        });
        let mut turret = Turret::new(d, 0, &mut rng);
        turret.set_target(Some(2), 1, 60, &mut rng);
        // Already facing the target: only the pitch keeps the turret aiming.
        let mut tick = 1;
        while turret.snapshot().machine.current == Some(AIM) {
            turret.update(tick, &mut rng, Some(ready(0.0)), 60);
            tick += 1;
        }
        assert_eq!(tick, 11, "nine 0.1 steps, then the snap to the fire pitch");
        assert_eq!(turret.snapshot().pitch, 1.0);
        let mut waiting = ready(0.0);
        waiting.pre_attack = true;
        let (_, shot, fire) = turret.update(tick, &mut rng, Some(waiting), 60);
        assert_eq!((shot, fire), (None, Fire::default()));
        assert_eq!(turret.snapshot().machine.current, Some(FIRE));
        let (_, shot, fire) = turret.update(tick + 1, &mut rng, Some(ready(0.0)), 60);
        assert_eq!(shot, Some(2));
        assert!(fire.cancel_pre_attack, "FIRE exits into AIM");
        // Stopping recenters the pitch at half rate.
        turret.set_target(None, tick + 2, 60, &mut rng);
        turret.update(tick + 152, &mut rng, None, 9999);
        turret.update(tick + 153, &mut rng, None, 9999);
        assert_eq!(turret.snapshot().pitch, 0.95);
    }

    #[test]
    fn target_relative_pitch_adds_ground_pitch_by_distance_and_clamps() {
        let p = Pitch {
            pitch_rate: 0.1,
            natural_pitch: 0.0,
            fire_pitch: 0.0,
            min_pitch: -0.3,
            ground_unit_pitch: 0.7,
        };
        let mut input = ready(0.0);
        input.pitch_vector = [100.0, 0.0, 0.0];
        input.attack_range = 200.0;
        // Level target at half range: half the ground pitch.
        assert_eq!(desired_pitch(&p, &input), 0.35);
        input.ground_target = false;
        assert_eq!(desired_pitch(&p, &input), 0.0);
        input.pitch_vector = [0.0, 0.0, -10.0];
        assert_eq!(desired_pitch(&p, &input), -0.3, "MinPhysicalPitch");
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
