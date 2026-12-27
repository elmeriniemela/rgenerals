//! PhysicsBehavior translation/force/friction path, original Zero Hour source, with
//! tumbling rotation, ground bounce and kill-when-resting. Object collision responses
//! live in `objects::collide`.
use crate::matrix::Matrix;
use crate::scheduler::{SLEEP_FOREVER, SLEEP_NONE};
use rgenerals_compat::checksum::Crc;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub mass: f32,
    pub gravity: f32,
    pub forward_friction: f32,
    pub lateral_friction: f32,
    pub aerodynamic_friction: f32,
    pub min_fall_speed: f32,
    pub fall_damage_factor: f32,
    /// `AllowBouncing`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub allow_bounce: bool,
    /// `KillWhenRestingOnGround`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub kill_when_resting: bool,
    /// `PitchRollYawFactor` (original default 2).
    #[serde(default = "default_factor", skip_serializing_if = "is_default_factor")]
    pub pitch_roll_yaw_factor: f32,
    /// `CenterOfMassOffset`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub center_of_mass_offset: f32,
    /// GameData `GroundStiffness` (original default 0.5).
    #[serde(
        default = "default_stiffness",
        skip_serializing_if = "is_default_stiffness"
    )]
    pub ground_stiffness: f32,
    /// `AllowCollideForce = No` (flame and toxin fields).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_collide_force: bool,
    /// ShockResistance, ShockMaxYaw, ShockMaxPitch and ShockMaxRoll.
    #[serde(default = "default_shock")]
    pub shock: [f32; 4],
}
/// PhysicsBehaviorModuleData's shock defaults (DEFAULT_SHOCK_YAW/PITCH/ROLL).
pub const DEFAULT_SHOCK: [f32; 4] = [0.0, 0.05, 0.025, 0.025];
fn default_shock() -> [f32; 4] {
    DEFAULT_SHOCK
}
fn is_false(v: &bool) -> bool {
    !*v
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}
fn default_factor() -> f32 {
    2.0
}
fn is_default_factor(v: &f32) -> bool {
    *v == 2.0
}
fn default_stiffness() -> f32 {
    0.5
}
fn is_default_stiffness(v: &f32) -> bool {
    *v == 0.5
}
impl Definition {
    /// Mass is parsePositiveNonZeroReal; frictions are clamped where they are read
    /// (`getForwardFriction`), so any finite value loads, as a mod's negative
    /// ForwardFriction does.
    pub fn validate(&self) -> bool {
        self.mass.is_finite()
            && self.mass > 0.0
            && self.gravity.is_finite()
            && self.gravity <= 0.0
            && [
                self.forward_friction,
                self.lateral_friction,
                self.aerodynamic_friction,
                self.min_fall_speed,
                self.fall_damage_factor,
                self.pitch_roll_yaw_factor,
                self.ground_stiffness,
                self.center_of_mass_offset,
            ]
            .iter()
            .all(|v| v.is_finite())
    }
}
#[derive(Debug, Clone, Default, Serialize, PartialEq, serde::Deserialize)]
pub struct Snapshot {
    pub velocity: [f32; 3],
    pub acceleration: [f32; 3],
    pub previous_acceleration: [f32; 3],
    pub motive_expires: u32,
    pub ever_run: bool,
    pub was_airborne: bool,
    /// Yaw, pitch and roll rates (radians per frame), before `PitchRollYawFactor`.
    #[serde(default, skip_serializing_if = "is_still")]
    pub rates: [f32; 3],
    /// Current `m_mass` (`setMass`) and `m_extraFriction` (`setExtraFriction`).
    pub extras: (f32, f32),
    /// `ALLOW_BOUNCE` as last set.
    pub bounce: bool,
    /// `ALLOW_TO_FALL`: a ground-stuck object falls until it lands once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_to_fall: bool,
    /// IS_IN_FREEFALL: disable the rider and animate freefall until ground contact.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_freefall: bool,
    /// APPLY_FRICTION2D_WHEN_AIRBORNE as set by `setAllowAirborneFriction`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub airborne_friction: bool,
    /// `m_currentOverlap` and `m_previousOverlap`: the object being crushed, set by
    /// `addOverlap` during collisions and shifted each update.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_overlap: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_overlap: Option<u32>,
    /// IS_STUNNED: set by a shockwave, cleared once the object is nearly still or
    /// no longer significantly above the terrain.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stunned: bool,
}
/// STUN_RELIEF_EPSILON.
const STUN_RELIEF_EPSILON: f32 = 0.5;
fn is_still(v: &[f32; 3]) -> bool {
    *v == [0.0; 3]
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Physics {
    definition: Definition,
    state: Snapshot,
    locomotor_braking: bool,
    /// The object's rotation once tumbling or tilted (`None`: yaw only, derived from
    /// the object's direction each step).
    rotation: Option<Matrix>,
}
#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub struct Inputs {
    pub held: bool,
    pub braking: bool,
    pub stick_to_ground: bool,
    pub friction_when_airborne: bool,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Result {
    pub position: [f32; 3],
    pub sleep: u32,
    pub landed: bool,
    /// Original falling-damage amount (DAMAGE_FALLING from the object itself).
    pub falling_damage: f32,
    /// `Get_Z_Rotation` of the new transform when this step rotated the object.
    pub orientation: Option<f32>,
    /// `KillWhenRestingOnGround` fired: the caller kills the object.
    pub kill: bool,
    /// The stun ended this step (MODELCONDITION_STUNNED clears).
    pub stun_cleared: bool,
    /// A stunned object reached the ground (STUNNED_FLAILING becomes STUNNED).
    pub stun_grounded: bool,
    /// A stunned object bounced: `testStunnedUnitForDestruction`, with whether it
    /// lies upside down.
    pub stun_landing: Option<bool>,
}
#[derive(Debug, Clone, Serialize)]
pub struct ObjectReport {
    pub id: u32,
    pub definition: Definition,
    pub state: Snapshot,
}
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub objects: Vec<ObjectReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locomotors: Option<crate::locomotor::Report>,
}
impl Physics {
    pub fn new(definition: Definition) -> std::result::Result<Self, String> {
        if !definition.validate() {
            return Err("invalid physics definition".into());
        }
        let state = Snapshot {
            extras: (definition.mass, 0.0),
            bounce: definition.allow_bounce,
            ..Default::default()
        };
        Ok(Self {
            definition,
            state,
            locomotor_braking: false,
            rotation: None,
        })
    }
    /// The tumbling object's rotation (the transform's rotation part).
    pub fn rotation(&self) -> Option<&Matrix> {
        self.rotation.as_ref()
    }
    pub fn set_mass(&mut self, mass: f32) {
        self.state.extras.0 = mass;
    }
    pub fn set_extra_friction(&mut self, friction: f32) {
        self.state.extras.1 = friction;
    }
    pub fn set_allow_to_fall(&mut self, allow: bool) {
        self.state.allow_to_fall = allow;
    }
    pub fn set_in_freefall(&mut self, freefall: bool) {
        self.state.in_freefall = freefall;
    }
    pub fn set_allow_bounce(&mut self, allow: bool) {
        self.state.bounce = allow;
    }
    /// `setRollRate`.
    pub fn set_roll_rate(&mut self, roll: f32) {
        self.state.rates[2] = roll;
    }
    /// `setYawRate`.
    pub fn set_yaw_rate(&mut self, yaw: f32) {
        self.state.rates[0] = yaw;
    }
    /// `setAllowAirborneFriction` (APPLY_FRICTION2D_WHEN_AIRBORNE).
    pub fn set_airborne_friction(&mut self, allow: bool) {
        self.state.airborne_friction = allow;
    }
    /// `setPitchRate`.
    pub fn set_pitch_rate(&mut self, pitch: f32) {
        self.state.rates[1] = pitch;
    }
    /// `setYawRate`, `setRollRate`, `setPitchRate`.
    pub fn set_rates(&mut self, yaw: f32, roll: f32, pitch: f32) {
        self.state.rates = [yaw, pitch, roll];
    }
    /// `setAngles`: a fresh transform at `position` from yaw, pitch and roll.
    /// Returns the transform's `Get_Z_Rotation`.
    pub fn set_angles(&mut self, position: [f32; 3], yaw: f32, pitch: f32, roll: f32) -> f32 {
        let mut m = crate::matrix::IDENTITY;
        m.translate(position[0], position[1], position[2]);
        m.in_place_pre_rotate_x(-roll);
        m.in_place_pre_rotate_y(pitch);
        m.in_place_pre_rotate_z(yaw);
        let angle = m.z_rotation();
        self.rotation = Some(m);
        angle
    }
    /// Thing::setTransform preserves the supplied bone rotation.
    pub fn set_rotation(&mut self, transform: Matrix) {
        self.rotation = Some(transform);
    }
    /// The object was reoriented to a plain yaw (`Thing::setOrientation`).
    pub fn clear_rotation(&mut self) {
        self.rotation = None;
    }
    /// `applyYPRDamping`.
    fn damp(&mut self, factor: f32) {
        for rate in &mut self.state.rates {
            *rate *= factor;
        }
    }
    fn has_rates(&self) -> bool {
        self.state.rates != [0.0; 3]
    }
    pub fn definition(&self) -> &Definition {
        &self.definition
    }
    pub fn snapshot(&self) -> &Snapshot {
        &self.state
    }
    /// `PhysicsBehavior::transferVelocityTo`: add this velocity to `that`.
    pub fn add_velocity(&mut self, velocity: [f32; 3]) {
        for (v, a) in self.state.velocity.iter_mut().zip(velocity) {
            *v += a;
        }
    }
    /// `getMass`.
    pub fn mass(&self) -> f32 {
        self.state.extras.0
    }
    /// `getVelocityMagnitude`.
    pub fn velocity_magnitude(&self) -> f32 {
        let v = self.state.velocity;
        (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
    }
    /// PhysicsBehavior::resetDynamicPhysics, used before controlled rappelling.
    pub fn reset_dynamic_physics(&mut self) {
        self.state.acceleration = [0.0; 3];
        self.state.previous_acceleration = [0.0; 3];
        self.state.velocity = [0.0; 3];
        self.state.rates = [0.0; 3];
    }
    pub fn scrub_velocity_z(&mut self, velocity: f32) {
        self.state.velocity[2] = velocity;
    }
    /// onCollide's `m_vel = 0` against an immobile object.
    pub fn stop(&mut self) {
        self.state.velocity = [0.0; 3];
    }
    pub fn locomotor_braking(&self) -> bool {
        self.locomotor_braking
    }
    pub fn set_locomotor_braking(&mut self, value: bool) {
        self.locomotor_braking = value;
    }
    /// Original quirk: signed sqrt of the squared component-wise products,
    /// rather than the signed dot product's magnitude.
    pub fn forward_speed_2d(&self, direction: [f32; 2]) -> f32 {
        let vx = self.state.velocity[0] * direction[0];
        let vy = self.state.velocity[1] * direction[1];
        let speed = (vx * vx + vy * vy).sqrt();
        if vx + vy >= 0.0 { speed } else { -speed }
    }
    /// `clearAcceleration`.
    /// `setStunned`.
    pub fn set_stunned(&mut self, stunned: bool) {
        self.state.stunned = stunned;
    }
    /// `getIsStunned`.
    pub fn stunned(&self) -> bool {
        self.state.stunned
    }
    pub fn clear_acceleration(&mut self) {
        self.state.acceleration = [0.0; 3];
    }
    /// `applyRandomRotation` with its three drawn modifiers (yaw, pitch, roll): bouncing
    /// on and the Shock maxima added to the rates.
    pub fn apply_random_rotation(&mut self, modifiers: [f32; 3]) {
        self.state.bounce = true;
        let [_, yaw, pitch, roll] = self.definition.shock;
        self.state.rates[0] += yaw * modifiers[0];
        self.state.rates[1] += pitch * modifiers[1];
        self.state.rates[2] += roll * modifiers[2];
    }
    pub fn scrub_velocity_2d(&mut self, mut desired: f32) {
        if desired < 0.001 {
            self.state.velocity[0] = 0.0;
            self.state.velocity[1] = 0.0;
        } else {
            let v = self.state.velocity;
            let current = (v[0] * v[0] + v[1] * v[1]).sqrt();
            if desired > current {
                return;
            }
            desired /= current;
            self.state.velocity[0] *= desired;
            self.state.velocity[1] *= desired;
        }
    }
    pub fn motive(&self, now: u32) -> bool {
        self.state.motive_expires > now
    }
    /// The direction supplied is the object's original 2D unit direction vector.
    /// External callers wake the update module even for a zero force.
    pub fn apply_force(
        &mut self,
        force: [f32; 3],
        direction: [f32; 2],
        now: u32,
    ) -> std::result::Result<(), String> {
        if force
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 1_000_000.0)
        {
            return Err("invalid physics force".into());
        }
        let mut modified = force;
        if self.motive(now) {
            let dot = force[0] * -direction[1] + force[1] * direction[0];
            modified[0] = dot * -direction[1];
            modified[1] = dot * direction[0];
        }
        let inverse_mass = 1.0 / self.state.extras.0;
        for (a, f) in self.state.acceleration.iter_mut().zip(modified) {
            *a += f * inverse_mass;
        }
        Ok(())
    }
    pub fn apply_motive_force(
        &mut self,
        force: [f32; 3],
        direction: [f32; 2],
        now: u32,
    ) -> std::result::Result<(), String> {
        // Validate before changing expiry, including failed diagnostic input.
        if force
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 1_000_000.0)
        {
            return Err("invalid physics force".into());
        }
        self.state.motive_expires = 0;
        self.apply_force(force, direction, now)?;
        self.state.motive_expires = now.wrapping_add(10);
        Ok(())
    }
    pub fn reset(&mut self) {
        self.state.acceleration = [0.0; 3];
        self.state.previous_acceleration = [0.0; 3];
        self.state.velocity = [0.0; 3];
        self.state.rates = [0.0; 3];
    }
    /// `calcSleepTime`.
    pub fn sleep_time(&self, now: u32, position: [f32; 3], ground: f32) -> u32 {
        if self.state.velocity == [0.0; 3]
            && self.state.acceleration == [0.0; 3]
            && !self.has_rates()
            && !self.motive(now)
            && position[2] - ground <= 0.0
            && self.state.current_overlap.is_none()
            && self.state.previous_overlap.is_none()
            && self.state.ever_run
        {
            SLEEP_FOREVER
        } else {
            SLEEP_NONE
        }
    }
    /// `getForwardFriction`/`getLateralFriction` (floor 0.01) and
    /// `getAerodynamicFriction` (floor 0), all capped at 0.99, with the extra friction.
    fn friction(&self, base: f32, floor: f32) -> f32 {
        (base + self.state.extras.1).clamp(floor, 0.99)
    }
    /// `handleBounce`: the upward force for a bounce off the ground, if any.
    fn handle_bounce(
        &mut self,
        old_z: f32,
        new_z: f32,
        ground_z: f32,
        object: &Matrix,
    ) -> (Option<f32>, Option<bool>) {
        if !(self.state.bounce && new_z <= ground_z) {
            return (None, None);
        }
        let stiffness = self.definition.ground_stiffness.clamp(0.01, 0.99);
        let vz = self.state.velocity[2];
        let mut desired = 0.0;
        if old_z > ground_z && vz < 0.0 {
            desired = vz.abs() * stiffness;
        }
        let force = self.state.extras.0 * desired;
        self.damp(0.7);
        // testStunnedUnitForDestruction reads the transform after setAngles: rolled
        // over when it was upside down.
        let z = object.z_vector()[2];
        let upside_down = if vz < 0.0 { z <= 0.0 } else { z < 0.0 };
        if vz < 0.0 {
            // setAngles(yaw, 0, roll flipped when upside down): only its Z rotation
            // survives the righting after the bounce, but the round trip through
            // sin and cos is reproduced.
            let roll = if object.z_vector()[2] > 0.0 {
                0.0
            } else {
                std::f32::consts::PI
            };
            let position = object.translation();
            let yaw = object.z_rotation();
            self.set_angles(position, yaw, 0.0, roll);
        }
        if force > 0.0 {
            (Some(force), self.state.stunned.then_some(upside_down))
        } else {
            // m_originalAllowBounce is never initialized in the original; zero here.
            self.state.bounce = false;
            (None, None)
        }
    }
    /// `PhysicsBehavior::update`. `position` and `direction` are the object's; the
    /// rotation part of its transform is the tumbling state or plain yaw.
    pub fn step(
        &mut self,
        now: u32,
        mut position: [f32; 3],
        direction: [f32; 2],
        inputs: Inputs,
        ground: impl Fn(f32, f32) -> f32,
    ) -> Result {
        let initial_ground = ground(position[0], position[1]);
        let airborne_start = position[2] - initial_ground > 0.0;
        if !self.state.ever_run {
            self.state.was_airborne = airborne_start;
        }
        self.state.previous_acceleration = self.state.acceleration;
        let mut active_vz = 0.0;
        let mut orientation = None;
        let mut bounce_force = None;
        let (mut stun_cleared, mut stun_grounded, mut stun_landing) = (false, false, None);
        if !inputs.held {
            let object = {
                let mut m = self.rotation.unwrap_or(Matrix([
                    [direction[0], -direction[1], 0.0, 0.0],
                    [direction[1], direction[0], 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                ]));
                m.0[0][3] = position[0];
                m.0[1][3] = position[1];
                m.0[2][3] = position[2];
                m
            };
            let mut mtx = object;
            self.state.acceleration[2] += self.definition.gravity;
            let significant = position[2] - initial_ground > -9.0 * self.definition.gravity;
            if inputs.friction_when_airborne || self.state.airborne_friction || !significant {
                self.damp(1.0 - 0.15);
                if self.state.velocity[0] != 0.0 || self.state.velocity[1] != 0.0 {
                    let v = self.state.velocity;
                    let lateral_dot = v[0] * -direction[1] + v[1] * direction[0];
                    let lx = lateral_dot * -direction[1];
                    let ly = lateral_dot * direction[0];
                    let lf =
                        self.state.extras.0 * self.friction(self.definition.lateral_friction, 0.01);
                    let mut force = [-(lf * lx), -(lf * ly), 0.0];
                    if !self.motive(now) {
                        let dot = v[0] * direction[0] + v[1] * direction[1];
                        let fx = dot * direction[0];
                        let fy = dot * direction[1];
                        let ff = self.state.extras.0
                            * self.friction(self.definition.forward_friction, 0.01);
                        force[0] += -(ff * fx);
                        force[1] += -(ff * fy);
                    }
                    // Internal friction does not wake/modify scheduler state.
                    self.apply_force(force, direction, now)
                        .expect("bounded physics friction");
                }
            } else {
                let aero = -self.friction(self.definition.aerodynamic_friction, 0.0);
                for i in 0..3 {
                    self.state.acceleration[i] += self.state.velocity[i] * aero;
                }
                self.damp(1.0 + aero);
            }
            for i in 0..3 {
                self.state.velocity[i] += self.state.acceleration[i];
                if self.state.velocity[i].abs() < 0.001 {
                    self.state.velocity[i] = 0.0;
                }
            }
            let old_z = mtx.0[2][3];
            for (i, row) in mtx.0.iter_mut().enumerate() {
                if i == 2 || !inputs.braking {
                    row[3] += self.state.velocity[i];
                }
            }
            if self.state.stunned
                && (self
                    .state
                    .velocity
                    .iter()
                    .all(|v| v.abs() < STUN_RELIEF_EPSILON)
                    || !significant)
            {
                self.state.stunned = false;
                stun_cleared = true;
            }
            if self.has_rates() {
                let factor = self.definition.pitch_roll_yaw_factor;
                let [yaw_rate, mut pitch_rate, roll_rate] = self.state.rates.map(|r| r * factor);
                let offset = self.definition.center_of_mass_offset;
                if offset != 0.0 {
                    let (x, y, z) = (mtx.0[0][0], mtx.0[1][0], mtx.0[2][0]);
                    let xy = (x * x + y * y).sqrt();
                    let pitch_angle = rgenerals_compat::numeric::atan2(z, xy);
                    let remaining = if offset > 0.0 {
                        std::f32::consts::FRAC_PI_2 - pitch_angle
                    } else {
                        -std::f32::consts::FRAC_PI_2 + pitch_angle
                    };
                    pitch_rate *= rgenerals_compat::numeric::sin(remaining);
                }
                mtx.rotate_x(roll_rate);
                mtx.rotate_y(pitch_rate);
                mtx.rotate_z(yaw_rate);
            }
            let ground_z = ground(mtx.0[0][3], mtx.0[1][3]);
            (bounce_force, stun_landing) =
                self.handle_bounce(old_z, mtx.0[2][3], ground_z, &object);
            active_vz = self.state.velocity[2];
            if mtx.0[2][3] <= ground_z {
                let dz = ground_z - mtx.0[2][3];
                self.state.velocity[2] += dz;
                if self.state.velocity[2] > 0.0 {
                    self.state.velocity[2] = 0.0;
                }
                mtx.0[2][3] = ground_z;
                // This flag is always cleared once the object hits the ground.
                self.state.allow_to_fall = false;
                stun_grounded = self.state.stunned;
            } else if inputs.stick_to_ground && !self.state.allow_to_fall && !self.state.in_freefall
            {
                mtx.0[2][3] = ground_z;
            }
            if bounce_force.is_some() {
                // The object is righted after a bounce: setAngles(Get_Z_Rotation, 0, 0)
                // at the (possibly already reset) transform, then the new translation.
                let current = self.rotation.unwrap_or(object);
                let yaw = current.z_rotation();
                self.set_angles([0.0; 3], yaw, 0.0, 0.0);
                let mut after = self.rotation.unwrap();
                after.0[0][3] = mtx.0[0][3];
                after.0[1][3] = mtx.0[1][3];
                after.0[2][3] = mtx.0[2][3];
                mtx = after;
            }
            if self.rotation.is_some() || self.has_rates() || bounce_force.is_some() {
                self.rotation = Some(mtx);
                orientation = Some(mtx.z_rotation());
            }
            position = mtx.translation();
        }
        self.state.acceleration = [0.0; 3];
        // The collisions later this frame set the overlap again.
        self.state.previous_overlap = self.state.current_overlap.take();
        if let (Some(force), true) = (bounce_force, self.state.bounce) {
            self.apply_force([0.0, 0.0, force], direction, now)
                .expect("bounded bounce force");
        }
        let ground_z = ground(position[0], position[1]);
        let airborne_end = position[2] - ground_z > 0.0;
        let landed = self.state.was_airborne && !airborne_end;
        let net_speed = -active_vz - self.definition.min_fall_speed;
        let v = self.state.velocity;
        let falling_damage = if landed
            && net_speed > 0.0
            && (v[0].abs() <= 0.01 || (active_vz / v[0]).abs() >= 3.0)
            && (v[1].abs() <= 0.01 || (active_vz / v[1]).abs() >= 3.0)
        {
            net_speed * self.state.extras.0 * self.definition.fall_damage_factor
        } else {
            0.0
        };
        let kill =
            self.definition.kill_when_resting && !airborne_end && v.iter().all(|c| c.abs() < 0.01);
        self.state.ever_run = true;
        self.state.was_airborne = airborne_end;
        if !airborne_end {
            self.state.in_freefall = false;
        }
        Result {
            position,
            landed,
            falling_damage,
            orientation,
            kill,
            stun_cleared,
            stun_grounded,
            stun_landing,
            sleep: self.sleep_time(now, position, ground_z),
        }
    }
    pub fn hash_state(&self, crc: &mut Crc) {
        let mut word = |v: u32| crc.update(&v.to_le_bytes());
        for v in self
            .state
            .velocity
            .into_iter()
            .chain(self.state.acceleration)
            .chain(self.state.previous_acceleration)
        {
            word(v.to_bits());
        }
        for v in self.state.rates {
            word(v.to_bits());
        }
        word(self.state.extras.0.to_bits());
        word(self.state.extras.1.to_bits());
        word(u32::from(self.state.bounce));
        if let Some(m) = &self.rotation {
            for v in m.0.iter().flatten() {
                word(v.to_bits());
            }
        }
        word(self.state.motive_expires);
        word(self.state.ever_run as u32);
        word(self.state.was_airborne as u32);
        word(u32::from(self.state.allow_to_fall));
        word(u32::from(self.state.in_freefall));
        word(self.state.current_overlap.unwrap_or(0));
        word(self.state.previous_overlap.unwrap_or(0));
    }
    /// `addOverlap`: remember the object being crushed this frame.
    pub fn add_overlap(&mut self, other: u32) {
        self.state.current_overlap = Some(other);
    }
}
