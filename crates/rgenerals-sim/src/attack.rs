//! Non-turret attack-state bindings from AIStates.cpp. The fixed graph keeps aim and
//! fire with explicit predicate inputs; the mobile graph (ground movers) adds the
//! original range conditions, pass-through chase and approach. See docs/ATTACK.md.
use crate::motion::{Approach, AttackTarget, Ctx, Motion, Pursue};
use crate::state_machine::{self as sm, Bindings, Definition, Machine, Transition};
use serde::Serialize;

pub const CHASE: u32 = 0;
pub const APPROACH: u32 = 1;
pub const AIM: u32 = 2;
pub const FIRE: u32 = 3;
/// AttackStateMachine object conditions (normal order).
const OUT_OF_RANGE: u32 = 0;
const WANT_TO_SQUISH: u32 = 1;
const CANNOT_ATTACK: u32 = 2;
/// inWeaponRangeObject (a portable structure's CHASE).
const IN_RANGE: u32 = 3;

/// Movement services for a ground mover's attack machine.
pub struct Mobile<'a, 'c> {
    pub motion: &'a mut Motion,
    pub ctx: &'a mut Ctx<'c>,
    pub target: AttackTarget,
    /// getLastCommandSource() == CMD_FROM_AI.
    pub from_ai: bool,
    /// A computer player's unit outside a hunt, attacking an airborne aircraft.
    pub no_air_chase: bool,
    /// A DISABLED_HELD rider: its locomotor still turns it to aim, but it is not
    /// mobile, so its approach cannot compute a path and the attack fails.
    pub held: bool,
}
#[derive(Debug, Clone, Copy)]
pub struct Inputs {
    pub victim_alive: bool,
    pub relative_angle: f32,
    pub aim_delta: f32,
    pub preventing_aim: bool,
    /// The attacker's orientation when `relative_angle` is computed from positions
    /// (a mover that turns to aim); `None` keeps the explicit fixture angle.
    pub orientation: Option<f32>,
    pub weapon_status: WeaponStatus,
    /// The current weapon slot (`m_curWeapon`).
    pub slot: usize,
}
/// Providers are consulted at each callback; production contexts resolve IDs in a world.
pub trait Context {
    fn inputs(&self) -> Inputs;
    /// outOfWeaponRangeObject for the immobile graph (the mobile graph reads its
    /// movement services instead).
    fn out_of_range(&self) -> bool {
        false
    }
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
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Attack {
    machine: Machine,
    aiming: bool,
    /// AIAttackAimAtTargetState::m_setLocomotor.
    set_locomotor: bool,
    firing: bool,
    mobile: bool,
    /// The weapon slots on a turret that can turn (`getWhichTurretForCurWeapon`).
    turreted: u8,
    /// AIAttackState's m_follow (AIGuardAttackAggressorState's attack).
    follow: bool,
    approach: Approach,
    /// CHASE_TARGET's AIAttackPursueTargetState.
    #[serde(default)]
    pursue: Pursue,
    /// A KINDOF_PORTABLE_STRUCTURE attacker riding a mobile object: CHASE waits.
    #[serde(default)]
    portable: bool,
}
struct Bound<'a, 'm, 'c, C: Context> {
    aiming: &'a mut bool,
    set_locomotor: &'a mut bool,
    firing: &'a mut bool,
    context: &'a C,
    shot: bool,
    approach: &'a mut Approach,
    pursue: &'a mut Pursue,
    mobile: Option<&'a mut Mobile<'m, 'c>>,
    turreted: u8,
    /// The immobile graph: CHASE is a FailureState.
    immobile: bool,
    /// The portable-structure graph: CHASE is a ContinueState.
    portable: bool,
    follow: bool,
}
impl<C: Context> Bound<'_, '_, '_, C> {
    /// The mobile attack target; canPursue and wantToSquishTarget need the current
    /// weapon on a turret (`getWhichTurretForCurWeapon`).
    fn target(&self) -> AttackTarget {
        let m = self.mobile.as_deref().expect("chase needs movement");
        let mut target = m.target;
        if self.turreted & (1 << self.context.inputs().slot) == 0 {
            target.pursuit.can_pursue = false;
            target.pursuit.squish = false;
        }
        target
    }
}
impl<C: Context> Bindings for Bound<'_, '_, '_, C> {
    fn enter(&mut self, state: u32) -> i32 {
        if state == CHASE && self.immobile {
            return sm::CONTINUE;
        }
        if state == CHASE {
            // AIAttackPursueTargetState::onEnter.
            let target = self.target();
            let Some(m) = self.mobile.as_deref_mut() else {
                return sm::SUCCESS;
            };
            return self.pursue.on_enter(m.motion, m.ctx, &target, m.from_ai);
        }
        if state == APPROACH {
            let target = self.target();
            let m = self.mobile.as_deref_mut().expect("approach needs movement");
            return self.approach.on_enter(
                m.motion,
                m.ctx,
                &target,
                m.from_ai,
                m.no_air_chase,
                !m.held,
            );
        }
        if state == AIM {
            *self.aiming = true;
            *self.set_locomotor = false;
        } else {
            // The caller sees FIRE entered and calls preFireCurrentWeapon.
            *self.firing = true;
        }
        sm::CONTINUE
    }
    fn update(&mut self, state: u32) -> i32 {
        if state == CHASE && self.portable {
            return sm::CONTINUE;
        }
        if state == CHASE && self.immobile {
            return sm::FAILURE;
        }
        if state == CHASE {
            let target = self.target();
            let Some(m) = self.mobile.as_deref_mut() else {
                return sm::SUCCESS;
            };
            return self.pursue.update(m.motion, m.ctx, &target);
        }
        if state == APPROACH {
            let target = self.target();
            let m = self.mobile.as_deref_mut().expect("approach needs movement");
            let code = self.approach.update(m.motion, m.ctx, &target);
            // A following attack keeps approaching a living victim that could move.
            if self.follow && target.exists && !target.victim_immobile {
                return sm::CONTINUE;
            }
            return code;
        }
        if !self.context.inputs().victim_alive {
            return sm::FAILURE;
        }
        if state == AIM {
            let inputs = self.context.inputs();
            if self.turreted & (1 << inputs.slot) != 0 {
                // AIAttackAimAtTargetState delegates aim/fire of a weapon on a
                // turning turret to TurretAI and deliberately never succeeds itself.
                return sm::CONTINUE;
            }
            let aim_delta = inputs.aim_delta.max(0.035);
            if let Some(m) = self.mobile.as_deref_mut()
                && !m.target.turn_in_place
            {
                // A locomotor with a minimum speed (a jet) cannot turn in place: it
                // steers at the victim every frame and keeps that goal on exit.
                let goal = m
                    .target
                    .query
                    .victim
                    .map_or(m.target.query.victim_pos, |v| v.position);
                m.motion.set_goal_position_explicit(goal);
            } else if let (Some(orientation), Some(m)) =
                (inputs.orientation, self.mobile.as_deref_mut())
                && inputs.relative_angle.abs() > aim_delta
            {
                // m_canTurnInPlace: turn toward the victim while outside the aim delta.
                m.motion
                    .set_goal_orientation(orientation + inputs.relative_angle);
                *self.set_locomotor = true;
            }
            if inputs.relative_angle.abs() < aim_delta && !inputs.preventing_aim {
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
        match state {
            AIM => {
                *self.aiming = false;
                // Done turning: drop the locomotor goal it set.
                if *self.set_locomotor
                    && let Some(m) = self.mobile.as_deref_mut()
                {
                    m.motion.set_goal_none();
                }
            }
            FIRE => *self.firing = false,
            CHASE if self.immobile => {}
            CHASE | APPROACH => {
                // Without a locomotor there is no move to end.
                let Some(m) = self.mobile.as_deref_mut() else {
                    return;
                };
                if state == CHASE {
                    // AIAttackPursueTargetState::onExit -> AIInternalMoveToState::onExit.
                    self.pursue.on_exit(m.motion);
                } else {
                    self.approach.on_exit(m.motion, m.ctx);
                }
            }
            _ => {}
        }
    }
    fn condition(&mut self, _: u32, condition: u32) -> bool {
        if self.immobile {
            return match condition {
                OUT_OF_RANGE => self.context.out_of_range(),
                IN_RANGE => !self.context.out_of_range(),
                _ => false,
            };
        }
        let Some(m) = self.mobile.as_deref_mut() else {
            return false;
        };
        match condition {
            // outOfWeaponRangeObject: the view check is for ground movement only
            // (non-contact weapons, victims on the ground); a leech-range weapon
            // has unlimited range.
            OUT_OF_RANGE => {
                !m.target.leech
                    && ((!m.motion.mover.airborne
                        && !m.target.query.is_contact()
                        && m.target.query.checks_view()
                        && m.ctx
                            .finder
                            .attack_view_blocked(&m.target.query, m.ctx.position))
                        || !m.target.within_range)
            }
            // wantToSquishTarget needs the current weapon on a turret.
            WANT_TO_SQUISH => {
                let slot = self.context.inputs().slot;
                self.turreted & (1 << slot) != 0 && m.target.pursuit.squish
            }
            // cannotPossiblyAttackObject: a living enemy is ATTACKRESULT_POSSIBLE for
            // the ported unit/weapon subset unless it is masked.
            CANNOT_ATTACK => m.target.cannot_attack,
            _ => false,
        }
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
            set_locomotor: false,
            firing: false,
            mobile: false,
            turreted: 0,
            follow: false,
            approach: Approach::default(),
            pursue: Pursue::default(),
            portable: false,
        }
    }
}
impl Attack {
    /// The AttackStateMachine of a mobile ground attacker of objects.
    pub fn mobile() -> Self {
        static GRAPH: std::sync::OnceLock<Machine> = std::sync::OnceLock::new();
        let conditions = || {
            vec![
                Transition {
                    condition: OUT_OF_RANGE,
                    destination: CHASE,
                },
                Transition {
                    condition: WANT_TO_SQUISH,
                    destination: CHASE,
                },
                Transition {
                    condition: CANNOT_ATTACK,
                    destination: sm::EXIT_FAILURE,
                },
            ]
        };
        let machine = GRAPH
            .get_or_init(|| {
                Machine::new(vec![
                    Definition {
                        id: AIM,
                        success: FIRE,
                        failure: sm::EXIT_FAILURE,
                        transitions: conditions(),
                    },
                    Definition {
                        id: FIRE,
                        success: AIM,
                        failure: AIM,
                        transitions: conditions(),
                    },
                    Definition {
                        id: CHASE,
                        success: APPROACH,
                        failure: APPROACH,
                        transitions: vec![],
                    },
                    Definition {
                        id: APPROACH,
                        success: AIM,
                        failure: sm::EXIT_FAILURE,
                        transitions: vec![],
                    },
                ])
                .unwrap()
            })
            .clone();
        Self {
            machine,
            aiming: false,
            set_locomotor: false,
            firing: false,
            mobile: true,
            turreted: 0,
            follow: false,
            approach: Approach::default(),
            pursue: Pursue::default(),
            portable: false,
        }
    }
    /// The AttackStateMachine of a KINDOF_PORTABLE_STRUCTURE, KINDOF_CAN_ATTACK rider
    /// (an Overlord's or Helix's gattling cannon or bunker): it cannot move, so
    /// leaving weapon range enters CHASE_TARGET, a ContinueState that returns to AIM
    /// once the victim is in range again (`inWeaponRangeObject`).
    pub fn portable() -> Self {
        let conditions = || {
            vec![
                Transition {
                    condition: OUT_OF_RANGE,
                    destination: CHASE,
                },
                Transition {
                    condition: CANNOT_ATTACK,
                    destination: sm::EXIT_FAILURE,
                },
            ]
        };
        static GRAPH: std::sync::OnceLock<Machine> = std::sync::OnceLock::new();
        let machine = GRAPH
            .get_or_init(|| {
                Machine::new(vec![
                    Definition {
                        id: AIM,
                        success: FIRE,
                        failure: sm::EXIT_FAILURE,
                        transitions: conditions(),
                    },
                    Definition {
                        id: FIRE,
                        success: AIM,
                        failure: AIM,
                        transitions: conditions(),
                    },
                    Definition {
                        id: CHASE,
                        success: sm::EXIT_FAILURE,
                        failure: sm::EXIT_FAILURE,
                        transitions: vec![Transition {
                            condition: IN_RANGE,
                            destination: AIM,
                        }],
                    },
                ])
                .unwrap()
            })
            .clone();
        Self {
            machine,
            portable: true,
            ..Self::default()
        }
    }
    pub fn is_mobile(&self) -> bool {
        self.mobile
    }
    /// A turning turret controls weapon slots `slots`.
    pub fn set_turreted(&mut self, slots: u8) {
        self.turreted |= slots;
    }
    /// The entered AIAttackState's follow flag.
    pub fn set_follow(&mut self, follow: bool) {
        self.follow = follow;
    }
    pub fn hash_state(&self, crc: &mut rgenerals_compat::checksum::Crc) {
        self.approach.hash_state(crc);
        self.pursue.hash_state(crc);
        if self.set_locomotor {
            crc.update(b"aim-locomotor");
        }
    }
    /// The AttackStateMachine of a KINDOF_IMMOBILE attacker: leaving weapon range
    /// enters CHASE_TARGET, a FailureState that exits the machine next update.
    fn machine() -> Machine {
        let conditions = || {
            vec![
                Transition {
                    condition: OUT_OF_RANGE,
                    destination: CHASE,
                },
                Transition {
                    condition: CANNOT_ATTACK,
                    destination: sm::EXIT_FAILURE,
                },
            ]
        };
        Machine::new(vec![
            Definition {
                id: AIM,
                success: FIRE,
                failure: sm::EXIT_FAILURE,
                transitions: conditions(),
            },
            Definition {
                id: FIRE,
                success: AIM,
                failure: AIM,
                transitions: conditions(),
            },
            Definition {
                id: CHASE,
                success: sm::EXIT_FAILURE,
                failure: sm::EXIT_FAILURE,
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
        self.stop_with(now, context, None);
        self.machine.reset();
        if !context.inputs().victim_alive {
            return;
        }
        self.machine.initialize(
            now,
            &mut Bound {
                aiming: &mut self.aiming,
                set_locomotor: &mut self.set_locomotor,
                firing: &mut self.firing,
                context,
                shot: false,
                approach: &mut self.approach,
                pursue: &mut self.pursue,
                mobile: None,
                turreted: self.turreted,
                immobile: !self.mobile,
                portable: self.portable,
                follow: self.follow,
            },
        );
    }
    /// AttackStateMachine construction + initDefaultState (AIAttackState::onEnter).
    pub fn begin(&mut self, now: u32, context: &impl Context, mobile: Option<&mut Mobile>) -> i32 {
        self.machine.reset();
        self.aiming = false;
        self.firing = false;
        self.approach = Approach::default();
        self.pursue = Pursue::default();
        self.machine.initialize(
            now,
            &mut Bound {
                aiming: &mut self.aiming,
                set_locomotor: &mut self.set_locomotor,
                firing: &mut self.firing,
                context,
                shot: false,
                approach: &mut self.approach,
                pursue: &mut self.pursue,
                mobile,
                turreted: self.turreted,
                immobile: !self.mobile,
                portable: self.portable,
                follow: self.follow,
            },
        )
    }
    /// updateStateMachine of the child machine; returns its status and whether it fired.
    pub fn step(
        &mut self,
        now: u32,
        context: &impl Context,
        mobile: Option<&mut Mobile>,
    ) -> (i32, bool) {
        let mut b = Bound {
            aiming: &mut self.aiming,
            set_locomotor: &mut self.set_locomotor,
            firing: &mut self.firing,
            context,
            shot: false,
            approach: &mut self.approach,
            pursue: &mut self.pursue,
            mobile,
            turreted: self.turreted,
            immobile: !self.mobile,
            portable: self.portable,
            follow: self.follow,
        };
        let status = self.machine.update(now, &mut b);
        (status, b.shot)
    }
    pub fn stop(&mut self, now: u32, input: Inputs) {
        self.stop_with(now, &input, None);
    }
    /// Deleting the child machine exits its current state.
    pub fn stop_with(&mut self, now: u32, context: &impl Context, mobile: Option<&mut Mobile>) {
        self.machine
            .set(
                sm::DONE,
                now,
                &mut Bound {
                    aiming: &mut self.aiming,
                    set_locomotor: &mut self.set_locomotor,
                    firing: &mut self.firing,
                    context,
                    shot: false,
                    approach: &mut self.approach,
                    pursue: &mut self.pursue,
                    mobile,
                    turreted: self.turreted,
                    immobile: !self.mobile,
                    portable: self.portable,
                    follow: self.follow,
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
            self.stop_with(now, context, None);
            return false;
        }
        let mut b = Bound {
            aiming: &mut self.aiming,
            set_locomotor: &mut self.set_locomotor,
            firing: &mut self.firing,
            context,
            shot: false,
            approach: &mut self.approach,
            pursue: &mut self.pursue,
            mobile: None,
            turreted: self.turreted,
            immobile: !self.mobile,
            portable: self.portable,
            follow: self.follow,
        };
        self.machine.update(now, &mut b);
        b.shot
    }
}
