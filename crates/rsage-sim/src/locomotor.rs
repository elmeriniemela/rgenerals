//! Original zero-minimum-speed, zero-pivot TWO_LEGS ground controller.
//! The caller supplies legal ground goals and path distance. This is not Pathfinder.
use crate::physics::Physics;
use rsage_compat::{checksum::Crc, random::Random};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub speed: f32,
    pub damaged_speed: f32,
    pub turn_rate: f32,
    pub damaged_turn_rate: f32,
    pub acceleration: f32,
    pub damaged_acceleration: f32,
    pub braking: f32,
    pub wander_width: f32,
    pub wander_length: f32,
    pub downhill_only: bool,
    pub allow_airborne_motive: bool,
    pub stick_to_ground: bool,
    pub airborne_friction: bool,
}
impl Definition {
    pub fn validate(&self) -> bool {
        [
            self.speed,
            self.damaged_speed,
            self.turn_rate,
            self.damaged_turn_rate,
            self.acceleration,
            self.damaged_acceleration,
            self.wander_width,
        ]
        .iter()
        .all(|v| v.is_finite() && (0.0..=99_999.0).contains(v))
            && [self.braking, self.wander_length]
                .iter()
                .all(|v| v.is_finite() && (0.000001..=99_999.0).contains(v))
    }
}
/// Diagnostic goal-provider input; separate from original GameMessages.
/// A null goal invokes maintainCurrentPosition. Position goals use the original
/// POSITION_EXPLICIT distance (zero), including its braking-position correction.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProbeRecord {
    pub tick: u32,
    pub object: u32,
    pub goal: Option<[f32; 3]>,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Snapshot {
    pub angle_offset: f32,
    pub offset_increment: f32,
    pub offset_increasing: bool,
    pub braking: bool,
    /// -1 negative, 0 none (including final partial turn), +1 positive.
    pub turning: i32,
}
#[derive(Debug, Clone)]
pub struct Locomotor {
    definition: Definition,
    state: Snapshot,
}
#[derive(Debug, Clone, Copy)]
pub struct Inputs {
    pub goal: [f32; 3],
    pub path_distance: f32,
    pub desired_speed: f32,
    pub damaged: bool,
    pub blocked: bool,
    pub stunned: bool,
    pub no_slow_down: bool,
}
#[derive(Debug, Clone, Copy)]
pub struct Result {
    pub position: [f32; 3],
    pub angle: f32,
    pub blocked: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct ObjectReport {
    pub id: u32,
    pub definition: Definition,
    pub state: Snapshot,
    pub goal: Option<[f32; 3]>,
    pub object_braking: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub objects: Vec<ObjectReport>,
    pub probes: Vec<ProbeRecord>,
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
fn slowdown(speed: f32, braking: f32) -> f32 {
    let delta = speed; // supported LEGS templates have MinSpeed = 0
    if delta <= 0.0 {
        return 0.0;
    }
    let distance = (delta * delta / braking.abs()) * 0.5;
    distance * 1.05
}
impl Locomotor {
    pub fn new(definition: Definition, rng: &mut Random) -> std::result::Result<Self, String> {
        if !definition.validate() {
            return Err("invalid legs locomotor definition".into());
        }
        // These three draws occur even with WanderWidthFactor = 0.
        let angle_offset = rng.real(-PI / 6.0, PI / 6.0);
        let offset_increment = (PI / 40.0) * (rng.real(0.8, 1.2) / definition.wander_length);
        let offset_increasing = rng.int(0, 1) != 0;
        Ok(Self {
            definition,
            state: Snapshot {
                angle_offset,
                offset_increment,
                offset_increasing,
                braking: false,
                turning: 0,
            },
        })
    }
    pub fn definition(&self) -> &Definition {
        &self.definition
    }
    pub fn snapshot(&self) -> &Snapshot {
        &self.state
    }
    pub fn max_speed(&self, damaged: bool) -> f32 {
        if damaged {
            self.definition.damaged_speed
        } else {
            self.definition.speed
        }
    }
    fn turn_rate(&self, damaged: bool) -> f32 {
        if damaged {
            self.definition.damaged_turn_rate
        } else {
            self.definition.turn_rate
        }
    }
    fn rotate(&mut self, position: [f32; 3], angle: f32, goal: [f32; 3], rate: f32) -> f32 {
        let desired = (goal[1] - position[1]).atan2(goal[0] - position[0]);
        let mut amount = normalize(desired - angle);
        self.state.turning = if amount > rate {
            amount = rate;
            1
        } else if amount < -rate {
            amount = -rate;
            -1
        } else {
            0
        };
        normalize(angle + amount)
    }
    /// Literal ground/no-Z-force branch of locoUpdate_moveTowardsPosition.
    /// Requires a legal terrain position; invalid-position recovery, containment,
    /// status/bonus modifiers, other appearances and nonzero pivots are unported.
    pub fn step(
        &mut self,
        now: u32,
        mut position: [f32; 3],
        mut angle: f32,
        physics: &mut Physics,
        ground: f32,
        input: Inputs,
    ) -> Result {
        let max_speed = self.max_speed(input.damaged);
        let desired_speed = input.desired_speed.min(max_speed);
        let stop_distance = (max_speed / self.definition.braking) * max_speed / 2.0;
        if input.path_distance > 10.0 && input.path_distance > stop_distance {
            self.state.braking = false;
        }
        if input.stunned {
            return Result {
                position,
                angle,
                blocked: input.blocked,
            };
        }
        let dx = input.goal[0] - position[0];
        let dy = input.goal[1] - position[1];
        let distance = (dx * dx + dy * dy).sqrt();
        let mut path_distance = input.path_distance;
        if distance > path_distance {
            if distance > 2.0 * path_distance {
                self.state.braking = true;
            }
            path_distance = distance;
        }
        let airborne = position[2] - ground > -9.0 * physics.definition().gravity;
        physics
            .apply_motive_force([0.0; 3], [angle.cos(), angle.sin()], now)
            .expect("zero motive force");
        let mut blocked = input.blocked;
        if blocked {
            let v = physics.snapshot().velocity;
            if desired_speed > (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() {
                blocked = false;
            }
        }
        if blocked {
            physics.scrub_velocity_2d(desired_speed);
            if self.definition.wander_width == 0.0 {
                let previous_turning = self.state.turning;
                angle = self.rotate(position, angle, input.goal, self.turn_rate(input.damaged));
                blocked = self.state.turning != 0;
                // This source branch calls rotateObjAroundLocoPivot directly;
                // it does not call PhysicsBehavior::setTurning.
                self.state.turning = previous_turning;
            }
            return Result {
                position,
                angle,
                blocked,
            };
        }
        let was_braking = physics.locomotor_braking();
        self.state.turning = 0;
        if self.definition.allow_airborne_motive || !airborne {
            angle = self.move_legs(
                now,
                position,
                angle,
                physics,
                Inputs {
                    path_distance,
                    desired_speed,
                    ..input
                },
            );
        }
        physics.set_locomotor_braking(self.state.braking);
        if was_braking && distance > 0.001 {
            let mut velocity = physics.forward_speed_2d([angle.cos(), angle.sin()]).abs();
            if velocity < 10.0 / 30.0 {
                velocity = 10.0 / 30.0;
            }
            if velocity > distance {
                velocity = distance;
            }
            let inverse_distance = 1.0 / distance;
            position[0] += (dx * inverse_distance) * velocity;
            position[1] += (dy * inverse_distance) * velocity;
        }
        Result {
            position,
            angle,
            blocked,
        }
    }
    fn move_legs(
        &mut self,
        now: u32,
        position: [f32; 3],
        angle: f32,
        physics: &mut Physics,
        input: Inputs,
    ) -> f32 {
        if self.definition.downhill_only && position[2] < input.goal[2] {
            return angle;
        }
        let actual_speed = physics.forward_speed_2d([angle.cos(), angle.sin()]);
        let mut desired_angle = (input.goal[1] - position[1]).atan2(input.goal[0] - position[0]);
        if self.definition.wander_width != 0.0 {
            let limit = PI / 8.0 * self.definition.wander_width;
            if self.state.offset_increasing {
                self.state.angle_offset += self.state.offset_increment * actual_speed;
                if self.state.angle_offset > limit {
                    self.state.offset_increasing = false;
                }
            } else {
                self.state.angle_offset -= self.state.offset_increment * actual_speed;
                if self.state.angle_offset < -limit {
                    self.state.offset_increasing = true;
                }
            }
            desired_angle = normalize(desired_angle + self.state.angle_offset);
        }
        let relative_angle = normalize(desired_angle - angle);
        // moveTowardsAngle constructs a point 1000 units away, then atan2s it
        // again. Keep the rounding in that round trip.
        let turn_goal = [
            position[0] + desired_angle.cos() * 1000.0,
            position[1] + desired_angle.sin() * 1000.0,
            position[2],
        ];
        let angle = self.rotate(position, angle, turn_goal, self.turn_rate(input.damaged));
        let coefficient = (relative_angle.abs() / (PI / 4.0)).min(1.0);
        let mut goal_speed = (1.0 - coefficient) * input.desired_speed;
        if input.path_distance < slowdown(actual_speed, self.definition.braking)
            && !input.no_slow_down
        {
            goal_speed = 0.0;
        }
        let delta = goal_speed - actual_speed;
        if delta != 0.0 {
            let mass = physics.definition().mass;
            let acceleration = if delta > 0.0 {
                if input.damaged {
                    self.definition.damaged_acceleration
                } else {
                    self.definition.acceleration
                }
            } else {
                -self.definition.braking
            };
            let mut force = mass * acceleration;
            let maximum = mass * delta;
            if force.abs() > maximum.abs() {
                force = maximum;
            }
            physics
                .apply_motive_force(
                    [force * angle.cos(), force * angle.sin(), 0.0],
                    [angle.cos(), angle.sin()],
                    now,
                )
                .expect("bounded locomotor force");
        }
        angle
    }
    pub fn maintain(&mut self, now: u32, physics: &mut Physics) {
        self.state.braking = false;
        self.state.turning = 0;
        if physics.motive(now) {
            physics.scrub_velocity_2d(0.0);
        }
        // maintain clears the locomotor flag; the original object BRAKING status
        // persists until a later move update sets it again.
    }
    pub fn hash_state(&self, crc: &mut Crc) {
        for v in [self.state.angle_offset, self.state.offset_increment] {
            crc.update(&v.to_bits().to_le_bytes());
        }
        crc.update(&[
            u8::from(self.state.offset_increasing),
            u8::from(self.state.braking),
        ]);
        crc.update(&self.state.turning.to_le_bytes());
    }
}
