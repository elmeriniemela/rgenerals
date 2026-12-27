//! Original zero-minimum-speed TWO_LEGS / FOUR_WHEELS ground controllers.
//! The caller supplies legal ground goals and path distance. This is not Pathfinder.
use crate::physics::Physics;
use rgenerals_compat::{checksum::Crc, numeric::atan2, random::Random};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

/// `Locomotor::fixInvalidPosition`: recover a ground mover that clipped a
/// cliff. Callers exempt dozers and ALLOW_INVALID_POSITION.
pub fn fix_invalid_position(
    now: u32,
    position: [f32; 3],
    angle: f32,
    physics: &mut Physics,
    mut passable: impl FnMut([f32; 3]) -> bool,
) -> bool {
    let mut away = [0.0_f32; 2];
    for y in -1..=1 {
        for x in -1..=1 {
            let p = [
                position[0] + x as f32 * 10.0,
                position[1] + y as f32 * 10.0,
                position[2],
            ];
            if !passable(p) {
                away[0] -= x as f32;
                away[1] -= y as f32;
            }
        }
    }
    let length = (away[0] * away[0] + away[1] * away[1]).sqrt();
    if length == 0.0 {
        return false;
    }
    let normal = away.map(|v| v / length);
    let velocity = physics.snapshot().velocity;
    let dot = velocity[0] * normal[0] + velocity[1] * normal[1];
    if dot > 0.25 {
        return false;
    }
    let direction = [
        rgenerals_compat::numeric::cos(angle),
        rgenerals_compat::numeric::sin(angle),
    ];
    if dot < 0.0 {
        let amount = (-dot).sqrt() * physics.mass();
        physics
            .apply_motive_force(
                [normal[0] * amount, normal[1] * amount, 0.0],
                direction,
                now,
            )
            .expect("finite recovery force");
    }
    let mass = physics.mass();
    physics
        .apply_motive_force(
            [away[0] * mass / 5.0, away[1] * mass / 5.0, 0.0],
            direction,
            now,
        )
        .expect("finite recovery force");
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheels: Option<Wheels>,
    /// TREADS appearance (`moveTowardsPositionTreads`); no reversing.
    #[serde(default)]
    pub treads: bool,
    /// CLIMBER appearance (`moveTowardsPositionClimb`: cliff-climbing infantry).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub climber: bool,
    /// A TREADS TurnPivotOffset and the bounding circle radius it scales.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tread_pivot: Option<(f32, f32)>,
    pub speed: f32,
    pub damaged_speed: f32,
    pub turn_rate: f32,
    pub damaged_turn_rate: f32,
    pub acceleration: f32,
    pub damaged_acceleration: f32,
    pub braking: f32,
    pub wander_width: f32,
    pub wander_length: f32,
    /// WanderAboutPointRadius (AI_WANDER_IN_PLACE).
    #[serde(default)]
    pub wander_about_point_radius: f32,
    pub downhill_only: bool,
    pub allow_airborne_motive: bool,
    pub stick_to_ground: bool,
    pub airborne_friction: bool,
    /// `Extra2DFriction` per frame.
    #[serde(default)]
    pub extra_2d_friction: f32,
    /// HOVER appearance with SURFACE_RELATIVE_HEIGHT lift (Chinook).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air: Option<Air>,
    /// THRUST appearance (missiles): `moveTowardsPositionThrust`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thrust: Option<Thrust>,
    /// HOVER appearance with NO_Z_MOTIVE_FORCE on the ground (the Dragon Tank's
    /// InchForwardLocomotor): `moveTowardsPositionHover` with this MinSpeed and no
    /// lift.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground_hover: Option<f32>,
    /// The client-only chassis and body motion of `Drawable::calcPhysicsXform`.
    #[serde(default)]
    pub sway: Sway,
    /// `LocomotorWorksWhenDead`: a dead AI keeps driving it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub works_when_dead: bool,
    /// `SlideIntoPlaceTime` (frames): ULTRA_ACCURATE slides into place this close.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub slide_into_place: f32,
    /// `AirborneTargetingHeight`: above this height the object is AIRBORNE_TARGET.
    #[serde(default = "never_airborne")]
    pub airborne_targeting_height: f32,
}
/// LocomotorTemplate's INT_MAX AirborneTargetingHeight default.
pub fn never_airborne() -> f32 {
    i32::MAX as f32
}
/// THRUST controller inputs (see `thrust.rs`): the missile locomotors are AIR-only,
/// accelerate along the heading and steer by turning the heading toward the velocity.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thrust {
    /// `MaxThrustAngle`: how far the thrust may deviate from the heading.
    pub max_thrust_angle: f32,
    /// `MinSpeed` (healed to 0.01 when absent).
    pub min_speed: f32,
    pub preferred_height: f32,
    pub preferred_height_damping: f32,
}
/// Airborne HOVER and WINGS controller inputs: `moveTowardsPositionOther` and
/// `handleBehaviorZ` for Z_SURFACE_RELATIVE_HEIGHT (over the water surface where the
/// ground is under water); pitch/roll is client presentation (`sway`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Air {
    pub lift: f32,
    pub damaged_lift: f32,
    pub preferred_height: f32,
    pub preferred_height_damping: f32,
    pub speed_limit_z: f32,
    /// WINGS appearance (jets): MinSpeed and CirclingRadius.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wings: Option<Wings>,
    /// ZAxisBehavior RELATIVE_TO_HIGHEST_LAYER (the drones): on the ground layer the
    /// preferred height is over the highest layer below, such as a bridge deck.
    #[serde(default)]
    pub highest_layer: bool,
    /// ZAxisBehavior ABSOLUTE_HEIGHT (the dam flood's WaterWaveLocomotor): the
    /// preferred height is over zero, not the surface.
    #[serde(default)]
    pub absolute: bool,
    /// Appearance OTHER (WaterWaveLocomotor): moves as HOVER (`moveTowardsPositionOther`)
    /// but holds position with maintainCurrentPositionOther's 2D velocity scrub.
    #[serde(default)]
    pub other: bool,
    /// HOVER's `MinSpeed` (a mod's drone); WINGS keep theirs in `wings`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub min_speed: f32,
}
/// LocomotorTemplate's pitch/roll presentation fields (angles in radians). Only the
/// client reads them; the simulation never does.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Sway {
    pub accel_pitch_limit: f32,
    pub decel_pitch_limit: f32,
    pub pitch_stiffness: f32,
    pub roll_stiffness: f32,
    pub pitch_damping: f32,
    pub roll_damping: f32,
    pub pitch_by_z_vel: f32,
    pub forward_vel: f32,
    pub lateral_vel: f32,
    pub forward_accel: f32,
    pub lateral_accel: f32,
    pub uniform_axial_damping: f32,
    pub rudder_degree: f32,
    pub rudder_rate: f32,
    pub elevator_degree: f32,
    pub elevator_rate: f32,
    /// ThrustRoll, ThrustWobbleRate, ThrustMinWobble and ThrustMaxWobble (plain
    /// reals per frame) for `calcPhysicsXformThrust`.
    #[serde(default)]
    pub thrust_roll: f32,
    #[serde(default)]
    pub wobble_rate: f32,
    #[serde(default)]
    pub min_wobble: f32,
    #[serde(default)]
    pub max_wobble: f32,
}
/// The LocomotorTemplate constructor's defaults.
impl Default for Sway {
    fn default() -> Self {
        Self {
            accel_pitch_limit: 0.0,
            decel_pitch_limit: 0.0,
            pitch_stiffness: 0.1,
            roll_stiffness: 0.1,
            pitch_damping: 0.9,
            roll_damping: 0.9,
            pitch_by_z_vel: 0.0,
            forward_vel: 0.0,
            lateral_vel: 0.0,
            forward_accel: 0.0,
            lateral_accel: 0.0,
            uniform_axial_damping: 1.0,
            rudder_degree: 0.0,
            rudder_rate: 0.0,
            elevator_degree: 0.0,
            elevator_rate: 0.0,
            thrust_roll: 0.0,
            wobble_rate: 0.0,
            min_wobble: 0.0,
            max_wobble: 0.0,
        }
    }
}
/// The current locomotor's `getAppearance` among those with a client xform.
#[derive(Debug, Clone, Copy)]
pub enum Appearance<'a> {
    HoverOrWings,
    Wheels(&'a Wheels),
    /// LOCO_MOTORCYCLE: moves as FOUR_WHEELS, draws `calcPhysicsXformMotorcycle`.
    Motorcycle(&'a Wheels),
    Treads,
    Thrust,
}
/// The object a crusher currently overlaps (`PhysicsBehavior::getCurrentOverlap`),
/// as `calcPhysicsXformTreads` reads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Overlap {
    /// From the crusher's position to the overlapped object's (x, y).
    pub offset: [f32; 2],
    /// The overlapped object's bounding circle radius.
    pub radius: f32,
    /// `getMaxHeightAbovePosition`.
    pub height: f32,
    /// LOW_OVERLAPPABLE, INFANTRY or both ends crushed: driven over flat.
    pub flat: bool,
}
/// One frame's `Drawable::calcPhysicsXform` inputs (`World::client_physics`).
#[derive(Debug, Clone, Copy)]
pub struct ClientPhysics<'a> {
    pub sway: &'a Sway,
    pub appearance: Appearance<'a>,
    /// `getUnitDirectionVector2D`.
    pub direction: [f32; 2],
    pub velocity: [f32; 3],
    /// `getAcceleration`: last frame's acceleration.
    pub acceleration: [f32; 3],
    pub motive: bool,
    /// `getLayerHeight`'s normal under the object and the object's height above it.
    pub normal: [f32; 3],
    pub height: f32,
    /// `isSignificantlyAboveTerrain`.
    pub airborne: bool,
    /// The geometry's major and minor radius and the bounding circle radius.
    pub major: f32,
    pub minor: f32,
    pub bounding_radius: f32,
    /// `getCurLocomotorSpeed`.
    pub max_speed: f32,
    /// `getTurning`: -1 negative, 0 none, +1 positive.
    pub turning: i32,
    /// The current overlap (not SHRUBBERY) and whether there was a previous one.
    pub overlap: Option<Overlap>,
    pub previous_overlap: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Wings {
    pub min_speed: f32,
    pub circling_radius: f32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wheels {
    pub min_turn_speed: f32,
    pub pivot: f32,
    pub can_reverse: bool,
    pub bounding_radius: f32,
    pub major_radius: f32,
    /// `FrontWheelTurnAngle` (radians), `HasSuspension`, `BounceAmount` (radians per
    /// frame) and `MaximumWheelExtension`: only the client reads them
    /// (`Drawable::calcPhysicsXformWheels`).
    #[serde(default)]
    pub turn_angle: f32,
    #[serde(default)]
    pub suspension: bool,
    #[serde(default)]
    pub bounce: f32,
    #[serde(default)]
    pub max_extension: f32,
    /// Appearance MOTORCYCLE rather than FOUR_WHEELS.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub motorcycle: bool,
}
impl Definition {
    pub fn validate(&self) -> bool {
        if let Some(t) = &self.thrust {
            return self.air.is_none()
                && self.wheels.is_none()
                && !self.treads
                && self.speed > 0.0
                && self.damaged_speed > 0.0
                && t.min_speed > 0.0
                && [
                    self.speed,
                    self.damaged_speed,
                    self.turn_rate,
                    self.damaged_turn_rate,
                    self.acceleration,
                    self.damaged_acceleration,
                    self.braking,
                    t.max_thrust_angle,
                    t.min_speed,
                    t.preferred_height,
                    t.preferred_height_damping,
                ]
                .iter()
                .all(|v| v.is_finite() && (0.0..=99_999.0).contains(v));
        }
        self.air.as_ref().is_none_or(|a| {
            self.wheels.is_none()
                && !self.treads
                && [
                    a.lift,
                    a.damaged_lift,
                    a.preferred_height_damping,
                    a.speed_limit_z,
                ]
                .iter()
                .all(|v| v.is_finite() && (0.0..=999_999.0).contains(v))
                // A negative PreferredHeight (the countermeasure flare) goes as low as it can.
                && a.preferred_height.is_finite()
                && a.preferred_height.abs() <= 999_999.0
        }) && self.extra_2d_friction.is_finite()
            && self.extra_2d_friction >= 0.0
            && !(self.treads && self.wheels.is_some())
            && self.tread_pivot.is_none_or(|(p, r)| {
                self.treads
                    && p.is_finite()
                    && (-1.0..=1.0).contains(&p)
                    && r.is_finite()
                    && r >= 0.0
            })
            && self.wheels.as_ref().is_none_or(|w| {
                w.min_turn_speed.is_finite()
                    && w.min_turn_speed >= 0.0
                    && w.pivot.is_finite()
                    && (-1.0..=1.0).contains(&w.pivot)
                    && w.bounding_radius.is_finite()
                    && w.bounding_radius > 0.0
                    && w.major_radius.is_finite()
                    && w.major_radius > 0.0
            })
            && [
                self.speed,
                self.damaged_speed,
                self.turn_rate,
                self.damaged_turn_rate,
                self.acceleration,
                self.damaged_acceleration,
                self.wander_width,
                self.wander_about_point_radius,
                // FreeFallLocomotor brakes at 0 (it never moves).
                self.braking,
            ]
            .iter()
            .all(|v| v.is_finite() && (0.0..=99_999.0).contains(v))
            && self.wander_length.is_finite()
            && (0.000001..=99_999.0).contains(&self.wander_length)
    }
}
/// Locomotor.cpp DONUT_TIME_DELAY_SECONDS (2.5) in logic frames.
const DONUT_FRAMES: u32 = 75;
#[derive(Debug, Clone, Serialize, PartialEq, serde::Deserialize)]
pub struct Snapshot {
    pub wheels: Option<WheelState>,
    pub angle_offset: f32,
    pub offset_increment: f32,
    pub offset_increasing: bool,
    pub braking: bool,
    /// Treads' `m_brakingFactor` (wheels keep theirs in `WheelState`).
    pub tread_braking_factor: f32,
    /// -1 negative, 0 none (including final partial turn), +1 positive.
    pub turning: i32,
    /// The CLIMBING and MOVING_BACKWARDS flags of `moveTowardsPositionClimb`.
    #[serde(default)]
    pub climbing: bool,
    #[serde(default)]
    pub climbing_backwards: bool,
}
#[derive(Debug, Clone, Serialize, PartialEq, serde::Deserialize)]
pub struct WheelState {
    pub braking_factor: f32,
    pub moving_backwards: bool,
    pub three_point_turn: bool,
    pub donut_timer: u32,
    /// Planar transform X column: retain multiplication rounding across pivot turns.
    pub rotation: Option<[f32; 2]>,
    pub angle_bits: u32,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Locomotor {
    definition: Definition,
    state: Snapshot,
    /// `m_maxLift`/`m_maxBraking`/`m_maxTurnRate` (BIGNUM until a death behavior
    /// lowers them).
    max_lift: f32,
    max_braking: f32,
    max_turn_rate: f32,
    /// ULTRA_ACCURATE (with PRECISE_Z_POS and ALLOW_INVALID_POSITION).
    ultra_accurate: bool,
    precise_z: bool,
    /// `m_maxSpeed` runtime cap (BIGNUM until set).
    max_speed_cap: f32,
    /// `m_maintainPos` while MAINTAIN_POS_IS_VALID (non-thrust appearances).
    maintain_pos: Option<[f32; 3]>,
    /// The OVER_WATER locomotor flag of `moveTowardsPositionHover`.
    #[serde(default)]
    pub over_water: bool,
    /// Air controllers: the transform's X column after the last setOrientation and
    /// the yaw read back from it, so idle refreshes keep the original rounding.
    air_rotation: Option<([f32; 2], u32)>,
    /// THRUST controllers: heading and the runtime limits the missile AI changes.
    thrust: Option<ThrustState>,
}
/// `Locomotor::m_maxSpeed`/`m_maxAccel`/`m_maxTurnRate` (BIGNUM when unset), the
/// PRECISE_Z_POS flag and the transform's X column (the heading).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ThrustState {
    pub heading: [f32; 3],
    pub max_speed: f32,
    pub max_accel: f32,
    pub max_turn_rate: f32,
    pub precise_z: bool,
    /// `m_maintainPos` while MAINTAIN_POS_IS_VALID.
    pub maintain: Option<[f32; 3]>,
}
/// What the AI hands `locoUpdate_moveTowardsPosition` for a projectile.
#[derive(Debug, Clone, Copy)]
pub struct ThrustInput {
    pub goal: [f32; 3],
    pub path_distance: f32,
    pub desired_speed: f32,
    /// Terrain height under the object (`getLayerHeight`/`getSurfaceHtAtPt`).
    pub surface: f32,
}
#[derive(Debug, Clone, Copy)]
pub struct ThrustResult {
    pub position: [f32; 3],
    pub angle: f32,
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
    /// OBJECT_STATUS_DECK_HEIGHT_OFFSET's getCarrierDeckHeight: the airborne test
    /// measures from the carrier deck.
    pub deck_offset: f32,
    /// handleBehaviorZ's surface: `getSurfaceHtAtPt` (the water over the ground) for
    /// SURFACE_RELATIVE_HEIGHT, the highest layer below for RELATIVE_TO_HIGHEST_LAYER.
    pub surface: f32,
    /// CLIMBER: the ground height one unit from the object toward the goal.
    pub ahead_ground: f32,
}
#[derive(Debug, Clone, Copy)]
pub struct Result {
    pub position: [f32; 3],
    pub angle: f32,
    pub blocked: bool,
    /// A HOVER appearance ran `moveTowardsPositionHover`, which then updates its
    /// OVER_WATER flag and model condition.
    pub hovered: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct ObjectReport {
    pub id: u32,
    pub definition: Definition,
    pub state: Snapshot,
    pub object_braking: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub objects: Vec<ObjectReport>,
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}
/// Locomotor.cpp BIGNUM: the unset maximum for speed, lift and similar limits.
pub const BIGNUM: f32 = 99999.0;
pub(crate) fn normalize(mut angle: f32) -> f32 {
    while angle > PI {
        angle -= 2.0 * PI;
    }
    while angle <= -PI {
        angle += 2.0 * PI;
    }
    angle
}
fn slowdown(speed: f32, braking: f32) -> f32 {
    slowdown_to(speed, 0.0, braking)
}
/// calcSlowDownDist.
fn slowdown_to(speed: f32, desired: f32, braking: f32) -> f32 {
    let delta = speed - desired;
    if delta <= 0.0 {
        return 0.0;
    }
    let distance = (delta * delta / braking.abs()) * 0.5;
    distance * 1.05
}
impl Locomotor {
    pub fn new(definition: Definition, rng: &mut Random) -> std::result::Result<Self, String> {
        if !definition.validate() {
            return Err("invalid ground locomotor definition".into());
        }
        // These three draws occur even with WanderWidthFactor = 0.
        let angle_offset = rng.real(-PI / 6.0, PI / 6.0);
        let offset_increment = (PI / 40.0) * (rng.real(0.8, 1.2) / definition.wander_length);
        let offset_increasing = rng.int(0, 1) != 0;
        let wheels = definition.wheels.as_ref().map(|_| WheelState {
            braking_factor: 1.0,
            moving_backwards: false,
            three_point_turn: false,
            donut_timer: DONUT_FRAMES,
            rotation: None,
            angle_bits: 0,
        });
        let thrust = definition.thrust.as_ref().map(|_| ThrustState {
            heading: [1.0, 0.0, 0.0],
            max_speed: BIGNUM,
            max_accel: BIGNUM,
            max_turn_rate: BIGNUM,
            precise_z: false,
            maintain: None,
        });
        Ok(Self {
            max_lift: BIGNUM,
            max_braking: BIGNUM,
            max_turn_rate: BIGNUM,
            ultra_accurate: false,
            precise_z: false,
            max_speed_cap: BIGNUM,
            maintain_pos: None,
            over_water: false,
            air_rotation: None,
            thrust,
            definition,
            state: Snapshot {
                wheels,
                angle_offset,
                offset_increment,
                offset_increasing,
                braking: false,
                tread_braking_factor: 1.0,
                turning: 0,
                climbing: false,
                climbing_backwards: false,
            },
        })
    }
    pub fn definition(&self) -> &Definition {
        &self.definition
    }
    pub fn snapshot(&self) -> &Snapshot {
        &self.state
    }
    /// `isMovingBackwards`: a wheeled vehicle reversing or a climber backing down.
    pub fn moving_backwards(&self) -> bool {
        self.state.climbing_backwards
            || self
                .state
                .wheels
                .as_ref()
                .is_some_and(|w| w.moving_backwards)
    }
    /// `getMaxSpeedForCondition`: capped by `m_maxSpeed`.
    pub fn max_speed(&self, damaged: bool) -> f32 {
        let speed = if damaged {
            self.definition.damaged_speed
        } else {
            self.definition.speed
        };
        Self::capped(speed, self.max_speed_cap)
    }
    /// `getPreferredHeight`.
    pub fn preferred_height(&self) -> f32 {
        self.definition
            .air
            .as_ref()
            .map_or(0.0, |a| a.preferred_height)
    }
    /// `getMaxTurnRate`.
    pub fn max_turn_rate(&self, damaged: bool) -> f32 {
        self.turn_rate(damaged)
    }
    /// `setPreferredHeight`.
    pub fn set_preferred_height(&mut self, height: f32) {
        if let Some(a) = &mut self.definition.air {
            a.preferred_height = height;
        }
    }
    /// `setMaxSpeed`.
    pub fn set_max_speed(&mut self, speed: f32) {
        self.max_speed_cap = speed;
    }
    /// `getMinSpeed` (WINGS, HOVER or ground HOVER MinSpeed; zero for the other
    /// ported air/ground sets).
    pub fn min_speed(&self) -> f32 {
        let air = self.definition.air.as_ref();
        air.and_then(|a| a.wings.as_ref())
            .map(|w| w.min_speed)
            .or(air.map(|a| a.min_speed))
            .or(self.definition.ground_hover)
            .unwrap_or(0.0)
    }
    /// `getMaxLift` for a takeoff/landing state.
    pub fn max_lift(&self, damaged: bool) -> f32 {
        let air = self.definition.air.as_ref();
        let lift = air.map_or(0.0, |a| if damaged { a.damaged_lift } else { a.lift });
        Self::capped(lift, self.max_lift)
    }
    /// `getMaxTurnRate`: capped by `m_maxTurnRate`, then ULTRA_ACCURATE doubles it
    /// ("monster turning ability").
    fn turn_rate(&self, damaged: bool) -> f32 {
        let turn = if damaged {
            self.definition.damaged_turn_rate
        } else {
            self.definition.turn_rate
        };
        let turn = Self::capped(turn, self.max_turn_rate);
        if self.ultra_accurate {
            turn * 2.0
        } else {
            turn
        }
    }
    /// setUltraAccurate with setUsePreciseZPos/setAllowInvalidPosition (the taxi
    /// states set all three together).
    pub fn set_ultra_accurate(&mut self, on: bool) {
        self.ultra_accurate = on;
        self.precise_z = on;
    }
    /// setUltraAccurate without USE_PRECISE_Z_POS (Spectre).
    pub fn set_ultra_accurate_only(&mut self, on: bool) {
        self.ultra_accurate = on;
    }
    pub fn set_precise_z(&mut self, on: bool) {
        self.precise_z = on;
    }
    /// `setPhysicsOptions`' extra 2D friction (ULTRA_ACCURATE adds 0.5).
    pub fn extra_friction(&self) -> f32 {
        self.definition.extra_2d_friction + if self.ultra_accurate { 0.5 } else { 0.0 }
    }
    fn rotate(&mut self, position: [f32; 3], angle: f32, goal: [f32; 3], rate: f32) -> f32 {
        let desired = atan2(goal[1] - position[1], goal[0] - position[0]);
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
        let rotated = normalize(angle + amount);
        if self.definition.air.is_some() {
            self.air_rotation = Some((
                [
                    rgenerals_compat::numeric::cos(rotated),
                    rgenerals_compat::numeric::sin(rotated),
                ],
                rotated.to_bits(),
            ));
        }
        rotated
    }
    /// Literal ground/no-Z-force branch of locoUpdate_moveTowardsPosition.
    /// Requires a legal terrain position; containment,
    /// status/bonus modifiers, other appearances and nonzero pivots are unported.
    pub fn step(
        &mut self,
        now: u32,
        position: [f32; 3],
        angle: f32,
        physics: &mut Physics,
        ground: f32,
        input: Inputs,
    ) -> Result {
        self.step_on_ground(now, position, angle, physics, ground, input, |_| true)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn step_on_ground(
        &mut self,
        now: u32,
        mut position: [f32; 3],
        mut angle: f32,
        physics: &mut Physics,
        ground: f32,
        input: Inputs,
        mut passable: impl FnMut([f32; 3]) -> bool,
    ) -> Result {
        // locoUpdate_moveTowardsPosition: MAINTAIN_POS_IS_VALID = false.
        self.maintain_pos = None;
        let max_speed = self.max_speed(input.damaged);
        let desired_speed = input.desired_speed.min(max_speed);
        let stop_distance = (max_speed / self.braking()) * max_speed / 2.0;
        if input.path_distance > 10.0 && input.path_distance > stop_distance {
            self.state.braking = false;
            if let Some(w) = &mut self.state.wheels {
                w.braking_factor = 1.0;
            }
            self.state.tread_braking_factor = 1.0;
        }
        if input.stunned {
            return Result {
                position,
                angle,
                blocked: input.blocked,
                hovered: false,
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
        let airborne =
            position[2] - ground - input.deck_offset > -9.0 * physics.definition().gravity;
        physics
            .apply_motive_force(
                [0.0; 3],
                [
                    rgenerals_compat::numeric::cos(angle),
                    rgenerals_compat::numeric::sin(angle),
                ],
                now,
            )
            .expect("zero motive force");
        let mut blocked = input.blocked;
        if blocked {
            let v = physics.snapshot().velocity;
            if desired_speed > (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() {
                blocked = false;
            }
            // Airborne flying objects don't collide.
            if airborne && self.definition.air.is_some() {
                blocked = false;
            }
        }
        if blocked {
            physics.scrub_velocity_2d(desired_speed);
            if self.definition.wander_width == 0.0 {
                let previous_turning = self.state.turning;
                angle = self.rotate_pivot(
                    &mut position,
                    angle,
                    input.goal,
                    self.turn_rate(input.damaged),
                );
                blocked = self.state.turning != 0;
                // This source branch calls rotateObjAroundLocoPivot directly;
                // it does not call PhysicsBehavior::setTurning.
                self.state.turning = previous_turning;
            }
            return Result {
                position,
                angle,
                blocked,
                hovered: false,
            };
        }
        // WINGS never brake: braking would freeze their XY position in flight.
        if self
            .definition
            .air
            .as_ref()
            .is_some_and(|a| a.wings.is_some())
        {
            self.state.braking = false;
        }
        let was_braking = physics.locomotor_braking();
        self.state.turning = 0;
        let mut hovered = false;
        if self.definition.allow_airborne_motive || !airborne {
            let input = Inputs {
                path_distance,
                desired_speed,
                ..input
            };
            // LOCO_HOVER: neither WINGS nor OTHER.
            hovered = self.definition.ground_hover.is_some()
                || (self.definition.air.as_ref()).is_some_and(|a| a.wings.is_none() && !a.other);
            angle = if self.definition.air.is_some() || self.definition.ground_hover.is_some() {
                self.move_hover(now, position, angle, physics, input)
            } else if self.definition.treads {
                self.move_treads(now, &mut position, angle, physics, input)
            } else if self.definition.wheels.is_some() {
                self.move_wheels(now, &mut position, angle, physics, input, &mut passable)
            } else if self.definition.climber {
                self.move_climb(now, position, angle, physics, input)
            } else {
                self.move_legs(now, position, angle, physics, input)
            };
        }
        self.handle_behavior_z(
            now,
            position,
            angle,
            physics,
            input.surface,
            input.damaged,
            input.goal,
        );
        physics.set_locomotor_braking(self.state.braking);
        if was_braking && distance > 0.001 {
            let mut velocity = physics
                .forward_speed_2d([
                    rgenerals_compat::numeric::cos(angle),
                    rgenerals_compat::numeric::sin(angle),
                ])
                .abs();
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
            hovered,
        }
    }
    fn rotate_pivot(
        &mut self,
        position: &mut [f32; 3],
        angle: f32,
        goal: [f32; 3],
        rate: f32,
    ) -> f32 {
        let (pivot_offset, radius) = match (&self.definition.wheels, self.definition.tread_pivot) {
            (Some(w), _) => (w.pivot, w.bounding_radius),
            (None, Some(p)) => p,
            (None, None) => (0.0, 0.0),
        };
        let offset = if self.state.braking {
            0.0
        } else {
            pivot_offset
        };
        if offset == 0.0 {
            let angle = self.rotate(*position, angle, goal, rate);
            if let Some(w) = &mut self.state.wheels {
                w.rotation = Some([
                    rgenerals_compat::numeric::cos(angle),
                    rgenerals_compat::numeric::sin(angle),
                ]);
                w.angle_bits = angle.to_bits();
            }
            return angle;
        }
        let pivot = [
            position[0] + rgenerals_compat::numeric::cos(angle) * (offset * radius),
            position[1] + rgenerals_compat::numeric::sin(angle) * (offset * radius),
        ];
        let dx = goal[0] - pivot[0];
        let dy = goal[1] - pivot[1];
        if dx.abs() < 0.1 && dy.abs() < 0.1 {
            self.state.turning = 0;
            return angle;
        }
        let mut amount = normalize(atan2(dy, dx) - angle);
        self.state.turning = if amount > rate {
            amount = rate;
            1
        } else if amount < -rate {
            amount = -rate;
            -1
        } else {
            0
        };
        let c = rgenerals_compat::numeric::cos(amount);
        let s = rgenerals_compat::numeric::sin(amount);
        // Matrix3D: Translate(pivot), Pre_Rotate_Z, Translate(-pivot), mul.
        let tx = pivot[0] + (c * -pivot[0] + -s * -pivot[1] + 0.0);
        let ty = pivot[1] + (s * -pivot[0] + c * -pivot[1] + 0.0);
        let x = (c * position[0] + -s * position[1] + 0.0 * position[2]) + tx;
        let y = (s * position[0] + c * position[1] + 0.0 * position[2]) + ty;
        position[0] = x;
        position[1] = y;
        let old = self
            .state
            .wheels
            .as_ref()
            .and_then(|w| w.rotation.filter(|_| w.angle_bits == angle.to_bits()))
            .unwrap_or([
                rgenerals_compat::numeric::cos(angle),
                rgenerals_compat::numeric::sin(angle),
            ]);
        let rotation = [
            c * old[0] + -s * old[1] + 0.0,
            s * old[0] + c * old[1] + 0.0,
        ];
        let angle = atan2(rotation[1], rotation[0]);
        if let Some(w) = &mut self.state.wheels {
            w.rotation = Some(rotation);
            w.angle_bits = angle.to_bits();
        }
        angle
    }
    fn move_wheels(
        &mut self,
        now: u32,
        position: &mut [f32; 3],
        angle: f32,
        physics: &mut Physics,
        mut input: Inputs,
        passable: &mut impl FnMut([f32; 3]) -> bool,
    ) -> f32 {
        let d = self.definition.wheels.as_ref().unwrap().clone();
        let max_speed = self.max_speed(input.damaged);
        let turn_rate = self.turn_rate(input.damaged);
        let turn_speed = d.min_turn_speed.max(max_speed / 4.0);
        let mut desired_angle = atan2(input.goal[1] - position[1], input.goal[0] - position[0]);
        let mut rel = normalize(desired_angle - angle);
        let mut actual = physics.forward_speed_2d([
            rgenerals_compat::numeric::cos(angle),
            rgenerals_compat::numeric::sin(angle),
        ]);
        let mut backwards = false;
        let mut three_point = false;
        let w = self.state.wheels.as_mut().unwrap();
        if actual == 0.0 {
            w.moving_backwards = false;
            if d.can_reverse && rel.abs() > PI / 2.0 {
                w.moving_backwards = true;
                w.three_point_turn = input.path_distance > 5.0 * d.major_radius;
            }
        }
        if w.moving_backwards {
            if rel.abs() < PI / 2.0 {
                w.moving_backwards = false;
            } else {
                backwards = true;
                w.three_point_turn = input.path_distance > 5.0 * d.major_radius;
                three_point = w.three_point_turn;
                if !three_point {
                    desired_angle = normalize(desired_angle - PI);
                    rel = normalize(desired_angle - angle);
                }
            }
        }
        if rel.abs() > PI / 20.0 && input.desired_speed > turn_speed {
            input.desired_speed = turn_speed;
        }
        let mut goal_speed = input.desired_speed;
        if backwards {
            actual = -actual;
        }
        let slowdown_time = actual / self.braking() + 1.0;
        let slowdown_distance = (actual / 1.5) * slowdown_time + actual;
        let effective_slowdown = slowdown_distance.max(10.0);
        if rel.abs() > PI / 12.0 {
            let distance = 15.0 * (goal_speed + actual) / 2.0;
            let factor = (((goal_speed + actual) / 2.0) / turn_speed).min(1.0);
            let amount = 15.0 * factor * turn_rate / 4.0;
            let target = if rel < 0.0 {
                angle - amount
            } else {
                angle + amount
            };
            let offset = [
                rgenerals_compat::numeric::cos(target) * distance,
                rgenerals_compat::numeric::sin(target) * distance,
            ];
            let half = [
                position[0] + offset[0] / 2.0,
                position[1] + offset[1] / 2.0,
                position[2],
            ];
            let next = [
                position[0] + offset[0],
                position[1] + offset[1],
                position[2],
            ];
            if !passable(half) || !passable(next) {
                let angle = self.rotate_pivot(position, angle, input.goal, turn_rate);
                physics
                    .apply_motive_force(
                        [0.0; 3],
                        [
                            rgenerals_compat::numeric::cos(angle),
                            rgenerals_compat::numeric::sin(angle),
                        ],
                        now,
                    )
                    .unwrap();
                return angle;
            }
        }
        if input.path_distance < effective_slowdown && !self.state.braking && !input.no_slow_down {
            self.state.braking = true;
            self.state.wheels.as_mut().unwrap().braking_factor = 1.1;
        }
        if input.path_distance > 10.0 && input.path_distance > 2.0 * slowdown_distance {
            self.state.braking = false;
        }
        let w = self.state.wheels.as_mut().unwrap();
        if input.path_distance > 40.0 {
            w.donut_timer = now + DONUT_FRAMES;
        } else if w.donut_timer < now {
            self.state.braking = true;
        }
        if self.state.braking {
            // The original computes/clamps the squared ratio, then overwrites it.
            w.braking_factor = 1.0;
            goal_speed = if slowdown_distance > input.path_distance {
                (actual - self.braking()).max(0.0)
            } else if slowdown_distance > input.path_distance * 0.75 {
                (actual - self.braking() / 2.0).max(0.0)
            } else {
                actual
            };
        }
        let amount = (actual / turn_speed).abs().min(1.0) * turn_rate;
        let mut goal = input.goal;
        if backwards && !three_point {
            goal[0] = position[0] + -(input.goal[0] - position[0]);
            goal[1] = position[1] + -(input.goal[1] - position[1]);
        }
        let angle = self.rotate_pivot(position, angle, goal, amount);
        let delta = if backwards {
            -goal_speed + actual
        } else {
            goal_speed - actual
        };
        if delta != 0.0 {
            let max_accel = if input.damaged {
                self.definition.damaged_acceleration
            } else {
                self.definition.acceleration
            };
            let brake = self.state.wheels.as_ref().unwrap().braking_factor * self.braking();
            let accel = if backwards {
                if delta < 0.0 { -max_accel } else { brake }
            } else if delta > 0.0 {
                max_accel
            } else {
                -brake
            };
            let mass = physics.definition().mass;
            let mut force = mass * accel;
            let needed = mass * delta;
            if force.abs() > needed.abs() {
                force = needed;
            }
            physics
                .apply_motive_force(
                    [
                        force * rgenerals_compat::numeric::cos(angle),
                        force * rgenerals_compat::numeric::sin(angle),
                        0.0,
                    ],
                    [
                        rgenerals_compat::numeric::cos(angle),
                        rgenerals_compat::numeric::sin(angle),
                    ],
                    now,
                )
                .unwrap();
        }
        angle
    }
    /// moveTowardsPositionTreads; a pivot rotates the object around its TurnPivotOffset
    /// (the relative angle is still measured from the center).
    fn move_treads(
        &mut self,
        now: u32,
        position: &mut [f32; 3],
        angle: f32,
        physics: &mut Physics,
        input: Inputs,
    ) -> f32 {
        let relative =
            normalize(atan2(input.goal[1] - position[1], input.goal[0] - position[0]) - angle);
        let angle = self.rotate_pivot(position, angle, input.goal, self.turn_rate(input.damaged));
        let position = *position;
        let coefficient = (relative.abs() / (PI / 4.0)).min(1.0);
        let dx = position[0] - input.goal[0];
        let dy = position[1] - input.goal[1];
        let mut goal_speed = (1.0 - coefficient) * input.desired_speed;
        let actual = physics.forward_speed_2d([
            rgenerals_compat::numeric::cos(angle),
            rgenerals_compat::numeric::sin(angle),
        ]);
        let slowdown_time = actual / self.braking();
        let slowdown_distance = (actual / 1.5) * slowdown_time;
        if dx * dx + dy * dy < (2.0 * 10.0) * (2.0 * 10.0) && coefficient > 0.05 {
            goal_speed = actual * 0.6;
        }
        if input.path_distance < slowdown_distance && !self.state.braking && !input.no_slow_down {
            self.state.braking = true;
            self.state.tread_braking_factor = 1.1;
        }
        if input.path_distance > 10.0 && input.path_distance > 2.0 * slowdown_distance {
            self.state.braking = false;
        }
        if self.state.braking {
            let ratio = slowdown_distance / input.path_distance;
            self.state.tread_braking_factor = (ratio * ratio).min(5.0);
            goal_speed = if slowdown_distance > input.path_distance {
                (actual - self.braking()).max(0.0)
            } else if slowdown_distance > input.path_distance * 0.75 {
                (actual - self.braking() / 2.0).max(0.0)
            } else {
                actual
            };
        }
        let delta = goal_speed - actual;
        if delta != 0.0 {
            let acceleration = if delta > 0.0 {
                if input.damaged {
                    self.definition.damaged_acceleration
                } else {
                    self.definition.acceleration
                }
            } else {
                -self.state.tread_braking_factor * self.braking()
            };
            let mass = physics.definition().mass;
            let mut force = mass * acceleration;
            let needed = mass * delta;
            if force.abs() > needed.abs() {
                force = needed;
            }
            physics
                .apply_motive_force(
                    [
                        force * rgenerals_compat::numeric::cos(angle),
                        force * rgenerals_compat::numeric::sin(angle),
                        0.0,
                    ],
                    [
                        rgenerals_compat::numeric::cos(angle),
                        rgenerals_compat::numeric::sin(angle),
                    ],
                    now,
                )
                .expect("bounded locomotor force");
        }
        angle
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
        let actual_speed = physics.forward_speed_2d([
            rgenerals_compat::numeric::cos(angle),
            rgenerals_compat::numeric::sin(angle),
        ]);
        let mut desired_angle = atan2(input.goal[1] - position[1], input.goal[0] - position[0]);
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
            position[0] + rgenerals_compat::numeric::cos(desired_angle) * 1000.0,
            position[1] + rgenerals_compat::numeric::sin(desired_angle) * 1000.0,
            position[2],
        ];
        let angle = self.rotate(position, angle, turn_goal, self.turn_rate(input.damaged));
        let coefficient = (relative_angle.abs() / (PI / 4.0)).min(1.0);
        let mut goal_speed = (1.0 - coefficient) * input.desired_speed;
        if input.path_distance < slowdown(actual_speed, self.braking()) && !input.no_slow_down {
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
                -self.braking()
            };
            let mut force = mass * acceleration;
            let maximum = mass * delta;
            if force.abs() > maximum.abs() {
                force = maximum;
            }
            physics
                .apply_motive_force(
                    [
                        force * rgenerals_compat::numeric::cos(angle),
                        force * rgenerals_compat::numeric::sin(angle),
                        0.0,
                    ],
                    [
                        rgenerals_compat::numeric::cos(angle),
                        rgenerals_compat::numeric::sin(angle),
                    ],
                    now,
                )
                .expect("bounded locomotor force");
        }
        angle
    }
    /// moveTowardsPositionClimb: legs without wandering that slow on steep ground
    /// while CLIMBING (more than a cell of height to the goal, until within a unit)
    /// and back down a slope that falls away toward the goal.
    fn move_climb(
        &mut self,
        now: u32,
        position: [f32; 3],
        angle: f32,
        physics: &mut Physics,
        input: Inputs,
    ) -> f32 {
        let mut desired_speed = input.desired_speed;
        let dz = position[2] - input.goal[2];
        if dz * dz > 10.0 * 10.0 {
            self.state.climbing = true;
        }
        if dz.abs() < 1.0 {
            self.state.climbing = false;
        }
        let mut backwards = false;
        if self.state.climbing {
            if input.ahead_ground < position[2] - 0.1 {
                backwards = true;
            }
            let slope = (input.ahead_ground - position[2]).abs().max(1.0);
            if slope > 1.0 {
                desired_speed /= slope * 4.0;
            }
        }
        self.state.climbing_backwards = backwards;
        let mut desired_angle = atan2(input.goal[1] - position[1], input.goal[0] - position[0]);
        let mut relative_angle = normalize(desired_angle - angle);
        if backwards {
            desired_angle = normalize(desired_angle - PI);
            relative_angle = normalize(desired_angle - angle);
        }
        let turn_goal = [
            position[0] + rgenerals_compat::numeric::cos(desired_angle) * 1000.0,
            position[1] + rgenerals_compat::numeric::sin(desired_angle) * 1000.0,
            position[2],
        ];
        let angle = self.rotate(position, angle, turn_goal, self.turn_rate(input.damaged));
        let coefficient = (relative_angle.abs() / (PI / 4.0)).min(1.0);
        let mut goal_speed = (1.0 - coefficient) * desired_speed;
        let mut actual_speed = physics.forward_speed_2d([
            rgenerals_compat::numeric::cos(angle),
            rgenerals_compat::numeric::sin(angle),
        ]);
        if backwards {
            actual_speed = -actual_speed;
        }
        if input.path_distance < slowdown(actual_speed, self.braking()) && !input.no_slow_down {
            goal_speed = 0.0;
        }
        let delta = if backwards {
            actual_speed - goal_speed
        } else {
            goal_speed - actual_speed
        };
        if delta != 0.0 {
            let mass = physics.definition().mass;
            let max_acceleration = if input.damaged {
                self.definition.damaged_acceleration
            } else {
                self.definition.acceleration
            };
            let acceleration = match (backwards, delta > 0.0) {
                (true, _) if delta < 0.0 => -max_acceleration,
                (true, _) => self.braking(),
                (false, true) => max_acceleration,
                (false, false) => -self.braking(),
            };
            let mut force = mass * acceleration;
            let maximum = mass * delta;
            if force.abs() > maximum.abs() {
                force = maximum;
            }
            physics
                .apply_motive_force(
                    [
                        force * rgenerals_compat::numeric::cos(angle),
                        force * rgenerals_compat::numeric::sin(angle),
                        0.0,
                    ],
                    [
                        rgenerals_compat::numeric::cos(angle),
                        rgenerals_compat::numeric::sin(angle),
                    ],
                    now,
                )
                .expect("bounded locomotor force");
        }
        angle
    }
    /// moveTowardsPositionHover: the OTHER 2D motion (the caller keeps OVER_WATER).
    fn move_hover(
        &mut self,
        now: u32,
        position: [f32; 3],
        angle: f32,
        physics: &mut Physics,
        input: Inputs,
    ) -> f32 {
        let actual_speed = physics.forward_speed_2d([
            rgenerals_compat::numeric::cos(angle),
            rgenerals_compat::numeric::sin(angle),
        ]);
        // The force direction is the unit vector captured before rotating.
        let mut force_direction = [
            rgenerals_compat::numeric::cos(angle),
            rgenerals_compat::numeric::sin(angle),
        ];
        let mut goal_speed = input.desired_speed;
        let slide = self.definition.slide_into_place;
        let (gx, gy) = (input.goal[0] - position[0], input.goal[1] - position[1]);
        let angle = if self.ultra_accurate
            && gy.abs() <= goal_speed * slide
            && gx.abs() <= goal_speed * slide
        {
            // ULTRA_ACCURATE and very close: don't turn, slide straight in.
            self.state.turning = 0;
            let length = (gx * gx + gy * gy).sqrt();
            if length > 0.0 {
                force_direction = [gx / length, gy / length];
            }
            angle
        } else {
            self.rotate(position, angle, input.goal, self.turn_rate(input.damaged))
        };
        let min_speed = self.min_speed();
        if !input.no_slow_down
            && input.path_distance < slowdown_to(actual_speed, min_speed, self.braking())
        {
            goal_speed = min_speed;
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
                -self.braking()
            };
            let mut force = mass * acceleration;
            let maximum = mass * delta;
            if force.abs() > maximum.abs() {
                force = maximum;
            }
            physics
                .apply_motive_force(
                    [force * force_direction[0], force * force_direction[1], 0.0],
                    [
                        rgenerals_compat::numeric::cos(angle),
                        rgenerals_compat::numeric::sin(angle),
                    ],
                    now,
                )
                .expect("bounded locomotor force");
        }
        angle
    }
    /// handleBehaviorZ for Z_SURFACE_RELATIVE_HEIGHT; NO_Z_MOTIVE_FORCE does nothing.
    /// `surface` is the ground or water height (`getSurfaceHtAtPt`) or the layer's.
    #[allow(clippy::too_many_arguments)]
    fn handle_behavior_z(
        &mut self,
        now: u32,
        position: [f32; 3],
        angle: f32,
        physics: &mut Physics,
        surface: f32,
        damaged: bool,
        goal: [f32; 3],
    ) {
        let Some(air) = &self.definition.air else {
            return;
        };
        // PRECISE_Z_POS (set with ULTRA_ACCURATE) aims for the goal's height.
        if air.preferred_height == 0.0 && !self.precise_z {
            return;
        }
        let mut preferred = if self.precise_z {
            goal[2]
        } else if air.absolute {
            air.preferred_height
        } else {
            air.preferred_height + surface
        };
        let delta = (preferred - position[2]) * air.preferred_height_damping;
        preferred = position[2] + delta;
        let lift = self.lift_to_use(position[2], preferred, physics, damaged);
        if lift != 0.0 {
            physics
                .apply_motive_force(
                    [0.0, 0.0, lift * physics.definition().mass],
                    [
                        rgenerals_compat::numeric::cos(angle),
                        rgenerals_compat::numeric::sin(angle),
                    ],
                    now,
                )
                .expect("bounded locomotor lift");
        }
    }
    /// calcLiftToUseAtPt without the ultra-accurate cheating branch.
    fn lift_to_use(&self, z: f32, preferred: f32, physics: &Physics, damaged: bool) -> f32 {
        let air = self.definition.air.as_ref().unwrap();
        let gravity = physics.definition().gravity;
        let gross = if damaged { air.damaged_lift } else { air.lift };
        // getMaxLift: the template lift capped by m_maxLift.
        let gross = Self::capped(gross, self.max_lift);
        let net = (gross + gravity).max(0.0);
        let vz = physics.snapshot().velocity[2];
        let max_accel = if self.ultra_accurate {
            if vz < 0.0 { 2.0 * net } else { -2.0 * net }
        } else if vz < 0.0 {
            net
        } else {
            gravity
        };
        let desired = if max_accel.abs() > 0.001 {
            let dz = preferred - z;
            let brake_distance = vz * vz / max_accel.abs();
            if brake_distance.abs() > dz.abs() {
                max_accel
            } else if vz.abs() > air.speed_limit_z {
                air.speed_limit_z - vz
            } else {
                2.0 * (dz - vz)
            }
        } else {
            0.0
        };
        let lift = desired - gravity;
        if self.ultra_accurate {
            // In ultra-accurate mode cheating (and negative lift) is allowed.
            const UP_FACTOR: f32 = 3.0;
            if lift > UP_FACTOR * gross {
                UP_FACTOR * gross
            } else if lift < -gross {
                -gross
            } else {
                lift
            }
        } else if lift > gross {
            // A death behavior's negative maximum lift wins over the zero floor.
            gross
        } else {
            lift.max(0.0)
        }
    }
    pub fn thrust_heading(&self) -> Option<[f32; 3]> {
        self.thrust.as_ref().map(|s| s.heading)
    }
    pub fn thrust_state_mut(&mut self) -> Option<&mut ThrustState> {
        self.thrust.as_mut()
    }
    /// `buildTransformMatrix(pos, dir)`: set the heading; returns the yaw.
    pub fn set_heading(&mut self, direction: [f32; 3]) -> f32 {
        let (x, yaw) = crate::thrust::oriented(direction);
        self.thrust.as_mut().expect("thrust locomotor").heading = x;
        yaw
    }
    /// `getBraking`: the template braking capped by `m_maxBraking`.
    fn braking(&self) -> f32 {
        Self::capped(self.definition.braking, self.max_braking)
    }
    /// `setMaxLift` (HelicopterSlowDeathBehavior lowers it below gravity).
    pub fn set_max_lift(&mut self, lift: f32) {
        self.max_lift = lift;
    }
    /// `setMaxBraking`.
    pub fn set_max_braking(&mut self, braking: f32) {
        self.max_braking = braking;
    }
    /// `setMaxTurnRate` (JetSlowDeathBehavior stops a falling jet's turning).
    pub fn set_max_turn_rate(&mut self, turn_rate: f32) {
        self.max_turn_rate = turn_rate;
        if let Some(t) = &mut self.thrust {
            t.max_turn_rate = turn_rate;
        }
    }
    /// `getLocomotorWorksWhenDead`.
    pub fn works_when_dead(&self) -> bool {
        self.definition.works_when_dead
    }
    /// `getMaxAcceleration` and friends: the template value capped by the runtime limit.
    fn capped(template: f32, limit: f32) -> f32 {
        if template > limit { limit } else { template }
    }
    /// `locoUpdate_moveTowardsPosition` for a THRUST projectile (never blocked,
    /// never stunned, not ultra accurate), including the projectile braking cheat.
    pub fn step_thrust(
        &mut self,
        now: u32,
        mut position: [f32; 3],
        physics: &mut Physics,
        input: ThrustInput,
        damaged: bool,
    ) -> ThrustResult {
        self.thrust.as_mut().expect("thrust locomotor").maintain = None;
        let state = self.thrust.expect("thrust locomotor");
        let mut desired_speed = input.desired_speed;
        let max_speed = self.thrust_max_speed(damaged);
        if desired_speed > max_speed {
            desired_speed = max_speed;
        }
        let braking = Self::capped(self.braking(), BIGNUM);
        let distance_to_stop = (max_speed / braking) * max_speed / 2.0;
        let mut path_distance = input.path_distance;
        if path_distance > 10.0 && path_distance > distance_to_stop {
            self.state.braking = false;
        }
        let (dx, dy, dz) = (
            input.goal[0] - position[0],
            input.goal[1] - position[1],
            input.goal[2] - position[2],
        );
        let planar = (dx * dx + dy * dy).sqrt();
        if planar > path_distance {
            path_distance = planar;
        }
        let gravity = physics.definition().gravity;
        let treat_as_airborne = position[2] - input.surface > -(3.0 * 3.0) * gravity;
        let was_braking = physics.locomotor_braking();
        // A zero acceleration flags the object as driven by a locomotor.
        let direction = |heading: [f32; 3]| {
            let (_, yaw) = crate::thrust::oriented(heading);
            [
                rgenerals_compat::numeric::cos(yaw),
                rgenerals_compat::numeric::sin(yaw),
            ]
        };
        physics
            .apply_motive_force([0.0; 3], direction(state.heading), now)
            .expect("bounded locomotor force");
        self.state.turning = 0;
        if self.definition.allow_airborne_motive || !treat_as_airborne {
            self.move_thrust(
                now,
                position,
                physics,
                input.goal,
                path_distance,
                desired_speed,
                input.surface,
                damaged,
            );
        }
        physics.set_locomotor_braking(self.state.braking);
        if was_braking {
            // Projectiles never stop braking once they start, and cheat in 3D.
            physics.set_locomotor_braking(true);
            let min_velocity = 10.0 / 30.0;
            let distance = (dx * dx + dy * dy + dz * dz).sqrt();
            let v = physics.snapshot().velocity;
            let mut velocity = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if velocity < min_velocity {
                velocity = min_velocity;
            }
            if velocity > distance {
                velocity = distance;
            }
            if distance > 0.001 {
                let inverse = 1.0 / distance;
                position[0] += dx * inverse * velocity;
                position[1] += dy * inverse * velocity;
                position[2] += dz * inverse * velocity;
            }
        }
        let heading = self.thrust.expect("thrust locomotor").heading;
        ThrustResult {
            position,
            angle: crate::thrust::oriented(heading).1,
        }
    }
    /// `moveTowardsPositionThrust`.
    #[allow(clippy::too_many_arguments)]
    fn move_thrust(
        &mut self,
        now: u32,
        position: [f32; 3],
        physics: &mut Physics,
        goal: [f32; 3],
        path_distance: f32,
        desired: f32,
        surface: f32,
        damaged: bool,
    ) {
        use crate::thrust::{length2, thrust_direction, try_to_rotate};
        let state = self.thrust.expect("thrust locomotor");
        let thrust = self.definition.thrust.clone().expect("thrust definition");
        let max_forward = self.thrust_max_speed(damaged);
        // BaseType clamp(low, value, high): the low bound wins first.
        let desired = if desired < thrust.min_speed {
            thrust.min_speed
        } else if desired > max_forward {
            max_forward
        } else {
            desired
        };
        let heading = state.heading;
        let velocity = physics.snapshot().velocity;
        let forward_speed = {
            let (vx, vy, vz) = (
                velocity[0] * heading[0],
                velocity[1] * heading[1],
                velocity[2] * heading[2],
            );
            let speed = (vx * vx + vy * vy + vz * vz).sqrt();
            if vx + vy + vz >= 0.0 { speed } else { -speed }
        };
        let braking = self.braking();
        let mut desired = desired;
        if braking > 0.0 {
            let slow = {
                let delta = forward_speed - thrust.min_speed;
                if delta <= 0.0 {
                    0.0
                } else {
                    (delta * delta / braking.abs()) * 0.5 * 1.05
                }
            };
            if path_distance < slow {
                desired = thrust.min_speed;
            }
        }
        let mut local_goal = goal;
        if thrust.preferred_height != 0.0 && !state.precise_z {
            local_goal[2] = thrust.preferred_height + surface;
            let mut delta = local_goal[2] - position[2];
            delta *= thrust.preferred_height_damping;
            local_goal[2] = position[2] + delta;
        }
        let forward_delta = desired - forward_speed;
        let acceleration = if damaged {
            self.definition.damaged_acceleration
        } else {
            self.definition.acceleration
        };
        let max_accel = if forward_delta > 0.0 || braking == 0.0 {
            Self::capped(acceleration, state.max_accel)
        } else {
            -braking
        };
        let turn = if damaged {
            self.definition.damaged_turn_rate
        } else {
            self.definition.turn_rate
        };
        let mut max_turn = Self::capped(turn, state.max_turn_rate);
        let desired_direction = thrust_direction(
            position,
            heading,
            velocity,
            physics.definition().gravity,
            local_goal,
            max_accel,
        );
        let max_thrust_angle = if max_turn > 0.0 {
            thrust.max_thrust_angle
        } else {
            0.0
        };
        let (thrust_angle, thrust_direction) =
            try_to_rotate(max_thrust_angle, heading, desired_direction);
        let mut heading = heading;
        let magnitude = length2(velocity).sqrt();
        // isNearlyZero (a NaN magnitude still turns, like the original's negation).
        let nearly_zero = magnitude.abs() < 0.001;
        if !nearly_zero {
            let mut aim = velocity;
            let mut adjust = true;
            if physics.locomotor_braking() {
                // Align to the target: that is where we are going anyway.
                aim = [
                    goal[0] - position[0],
                    goal[1] - position[1],
                    goal[2] - position[2],
                ];
                if (aim[0] * aim[0] + aim[1] * aim[1] + aim[2] * aim[2]).abs() < 0.001 {
                    adjust = false;
                }
                max_turn *= 3.0;
            }
            if adjust {
                let (angle, direction) = try_to_rotate(max_turn, heading, aim);
                if angle != 0.0 {
                    let (x, _) = crate::thrust::oriented(direction);
                    heading = x;
                    self.thrust.as_mut().expect("thrust locomotor").heading = x;
                }
            }
        }
        if forward_delta != 0.0 || thrust_angle != 0.0 {
            let max_forward = if max_forward <= 0.0 {
                0.01
            } else {
                max_forward
            };
            let damping = (max_accel / max_forward).clamp(0.0, 1.0);
            let velocity = physics.snapshot().velocity;
            let accel = [
                thrust_direction[0] * max_accel - velocity[0] * damping,
                thrust_direction[1] * max_accel - velocity[1] * damping,
                thrust_direction[2] * max_accel - velocity[2] * damping,
            ];
            let mass = physics.definition().mass;
            let (_, yaw) = crate::thrust::oriented(heading);
            physics
                .apply_motive_force(
                    [mass * accel[0], mass * accel[1], mass * accel[2]],
                    [
                        rgenerals_compat::numeric::cos(yaw),
                        rgenerals_compat::numeric::sin(yaw),
                    ],
                    now,
                )
                .expect("bounded locomotor force");
        }
    }
    /// `getMaxSpeedForCondition` with the runtime `m_maxSpeed` limit.
    pub fn thrust_max_speed(&self, damaged: bool) -> f32 {
        let limit = self.thrust.as_ref().map_or(BIGNUM, |t| t.max_speed);
        Self::capped(self.max_speed(damaged), limit)
    }
    /// `locoUpdate_maintainCurrentPosition` for THRUST: remember the position once,
    /// stop braking, then `maintainCurrentPositionThrust` moves toward it at MinSpeed.
    pub fn maintain_thrust(
        &mut self,
        now: u32,
        position: [f32; 3],
        physics: &mut Physics,
        surface: f32,
        damaged: bool,
    ) -> ThrustResult {
        let state = self.thrust.as_mut().expect("thrust locomotor");
        let goal = *state.maintain.get_or_insert(position);
        self.state.braking = false;
        let min_speed = self.definition.thrust.as_ref().expect("thrust").min_speed;
        self.move_thrust(
            now, position, physics, goal, 0.0, min_speed, surface, damaged,
        );
        let heading = self.thrust.expect("thrust locomotor").heading;
        ThrustResult {
            position,
            angle: crate::thrust::oriented(heading).1,
        }
    }
    /// Thing::setTransformMatrix refreshes cached yaw after PhysicsBehavior::update.
    pub fn orientation_after_physics(&mut self, angle: f32) -> f32 {
        if let Some(w) = &mut self.state.wheels {
            let rotation = w
                .rotation
                .filter(|_| w.angle_bits == angle.to_bits())
                .unwrap_or([
                    rgenerals_compat::numeric::cos(angle),
                    rgenerals_compat::numeric::sin(angle),
                ]);
            let refreshed = atan2(rotation[1], rotation[0]);
            w.rotation = Some(rotation);
            w.angle_bits = refreshed.to_bits();
            refreshed
        } else if self.definition.air.is_some() {
            let rotation = self
                .air_rotation
                .filter(|(_, bits)| *bits == angle.to_bits())
                .map_or(
                    [
                        rgenerals_compat::numeric::cos(angle),
                        rgenerals_compat::numeric::sin(angle),
                    ],
                    |(r, _)| r,
                );
            let refreshed = atan2(rotation[1], rotation[0]);
            self.air_rotation = Some((rotation, refreshed.to_bits()));
            refreshed
        } else {
            atan2(
                rgenerals_compat::numeric::sin(angle),
                rgenerals_compat::numeric::cos(angle),
            )
        }
    }
    /// `locoUpdate_moveTowardsAngle` for locomotors with a zero minimum speed (every
    /// ported one): rotate around the locomotor pivot toward a point 1000 units along
    /// `goal_angle` at the turn rate, then handleBehaviorZ. Returns the new position
    /// (a wheel pivot can move it) and angle.
    #[allow(clippy::too_many_arguments)]
    pub fn move_towards_angle(
        &mut self,
        now: u32,
        mut position: [f32; 3],
        angle: f32,
        goal_angle: f32,
        physics: &mut Physics,
        surface: f32,
        damaged: bool,
    ) -> ([f32; 3], f32) {
        if let Some(t) = &mut self.thrust {
            t.maintain = None;
        }
        let goal = [
            position[0] + rgenerals_compat::numeric::cos(goal_angle) * 1000.0,
            position[1] + rgenerals_compat::numeric::sin(goal_angle) * 1000.0,
            position[2],
        ];
        self.maintain_pos = None;
        let rate = self.turn_rate(damaged);
        let angle = self.rotate_pivot(&mut position, angle, goal, rate);
        self.handle_behavior_z(now, position, angle, physics, surface, damaged, position);
        (position, angle)
    }
    /// locoUpdate_moveTowardsAngle for a held rider out of the world: only the turn
    /// applies (Locomotor physics skips DISABLED_HELD objects). Returns the heading.
    pub fn turn_held(
        &mut self,
        mut position: [f32; 3],
        angle: f32,
        goal_angle: f32,
        damaged: bool,
    ) -> f32 {
        let goal = [
            position[0] + rgenerals_compat::numeric::cos(goal_angle) * 1000.0,
            position[1] + rgenerals_compat::numeric::sin(goal_angle) * 1000.0,
            position[2],
        ];
        self.maintain_pos = None;
        let rate = self.turn_rate(damaged);
        self.rotate_pivot(&mut position, angle, goal, rate)
    }
    /// locoUpdate_maintainCurrentPosition for HOVER and WINGS: the maintain position,
    /// then maintainCurrentPositionHover/Wings and handleBehaviorZ toward it. Returns
    /// the (WINGS circling) heading.
    pub fn maintain_air(
        &mut self,
        now: u32,
        position: [f32; 3],
        angle: f32,
        physics: &mut Physics,
        surface: f32,
        damaged: bool,
    ) -> f32 {
        let maintain = *self.maintain_pos.get_or_insert(position);
        self.state.braking = false;
        self.state.turning = 0;
        let wings = self.definition.air.as_ref().and_then(|a| a.wings.clone());
        if let Some(w) = wings {
            // maintainCurrentPositionWings: circle the maintain position.
            let mut angle = angle;
            if physics.motive(now) && position[2] > surface {
                let mut radius = w.circling_radius;
                if radius == 0.0 {
                    // calcMinTurnRadius.
                    let rate = self.turn_rate(damaged);
                    radius = if rate > 0.0 {
                        w.min_speed / rate
                    } else {
                        BIGNUM
                    };
                }
                let (dx, dy) = (maintain[0] - position[0], maintain[1] - position[1]);
                let mut toward = if dx.abs() < 0.001 && dy.abs() < 0.001 {
                    angle
                } else {
                    atan2(dy, dx)
                };
                let mut aim = PI - PI / 8.0;
                if radius < 0.0 {
                    radius = -radius;
                    aim = -aim;
                }
                toward += aim;
                let desired = [
                    maintain[0] + rgenerals_compat::numeric::cos(toward) * radius,
                    maintain[1] + rgenerals_compat::numeric::sin(toward) * radius,
                    maintain[2],
                ];
                let input = Inputs {
                    goal: desired,
                    path_distance: 0.0,
                    desired_speed: w.min_speed,
                    damaged,
                    blocked: false,
                    stunned: false,
                    no_slow_down: false,
                    deck_offset: 0.0,
                    surface,
                    ahead_ground: 0.0,
                };
                angle = self.move_hover(now, position, angle, physics, input);
            }
            self.handle_behavior_z(now, position, angle, physics, surface, damaged, maintain);
            return angle;
        }
        if self.definition.air.as_ref().is_some_and(|a| a.other) {
            // maintainCurrentPositionOther: stop.
            if physics.motive(now) {
                physics.scrub_velocity_2d(0.0);
            }
        } else if physics.motive(now) {
            let actual_speed = physics.forward_speed_2d([
                rgenerals_compat::numeric::cos(angle),
                rgenerals_compat::numeric::sin(angle),
            ]);
            let min_speed = 1.0e-10_f32;
            let delta = min_speed - actual_speed;
            if delta.abs() > min_speed {
                let mass = physics.definition().mass;
                let acceleration = if delta > 0.0 {
                    if damaged {
                        self.definition.damaged_acceleration
                    } else {
                        self.definition.acceleration
                    }
                } else {
                    -self.braking()
                };
                let mut force = mass * acceleration;
                let maximum = mass * delta;
                if force.abs() > maximum.abs() {
                    force = maximum;
                }
                physics
                    .apply_motive_force(
                        [
                            force * rgenerals_compat::numeric::cos(angle),
                            force * rgenerals_compat::numeric::sin(angle),
                            0.0,
                        ],
                        [
                            rgenerals_compat::numeric::cos(angle),
                            rgenerals_compat::numeric::sin(angle),
                        ],
                        now,
                    )
                    .expect("bounded locomotor force");
            }
        }
        self.handle_behavior_z(now, position, angle, physics, surface, damaged, maintain);
        angle
    }
    /// `m_donutTimer = now + DONUT_TIME_DELAY_SECONDS * LOGICFRAMES_PER_SECOND`
    /// (startMove and locoUpdate_maintainCurrentPosition); only wheels read it.
    pub fn restart_donut(&mut self, now: u32) {
        if let Some(w) = self.state.wheels.as_mut() {
            w.donut_timer = w.donut_timer.max(now + DONUT_FRAMES);
        }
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
        if let Some(a) = &self.definition.air {
            crc.update(&a.preferred_height.to_bits().to_le_bytes());
        }
        crc.update(&[u8::from(self.ultra_accurate), u8::from(self.precise_z)]);
        if let Some(w) = &self.state.wheels {
            crc.update(b"wheels-v1");
            for v in [
                w.braking_factor.to_bits(),
                u32::from(w.moving_backwards),
                u32::from(w.three_point_turn),
                w.donut_timer,
                w.rotation.map_or(0, |r| r[0].to_bits()),
                w.rotation.map_or(0, |r| r[1].to_bits()),
                w.angle_bits,
            ] {
                crc.update(&v.to_le_bytes());
            }
        }
        if let Some((r, bits)) = self.air_rotation {
            crc.update(b"air-rotation-v1");
            for v in [r[0].to_bits(), r[1].to_bits(), bits] {
                crc.update(&v.to_le_bytes());
            }
        }
        for v in [self.state.angle_offset, self.state.offset_increment] {
            crc.update(&v.to_bits().to_le_bytes());
        }
        crc.update(&[
            u8::from(self.state.offset_increasing),
            u8::from(self.state.braking),
        ]);
        crc.update(&self.state.turning.to_le_bytes());
        if self.definition.treads {
            crc.update(&self.state.tread_braking_factor.to_bits().to_le_bytes());
        }
        if let Some(t) = &self.thrust {
            crc.update(b"thrust-v1");
            let maintain = t.maintain.unwrap_or([f32::NAN; 3]);
            for v in t
                .heading
                .iter()
                .chain(&[t.max_speed, t.max_accel, t.max_turn_rate])
                .chain(&maintain)
            {
                crc.update(&v.to_bits().to_le_bytes());
            }
            crc.update(&[u8::from(t.precise_z)]);
        }
    }
}
