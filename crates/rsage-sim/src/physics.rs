//! PhysicsBehavior translation/force/friction path, original Zero Hour source.
//! No rotations, bouncing, object collision response, projectiles or containment.
use crate::scheduler::{SLEEP_FOREVER, SLEEP_NONE};
use rsage_compat::checksum::Crc;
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
}
impl Definition {
    pub fn validate(&self) -> bool {
        self.mass.is_finite()
            && (0.0001..=100_000.0).contains(&self.mass)
            && self.gravity.is_finite()
            && (-100.0..=0.0).contains(&self.gravity)
            && [
                self.forward_friction,
                self.lateral_friction,
                self.aerodynamic_friction,
                self.min_fall_speed,
                self.fall_damage_factor,
            ]
            .iter()
            .all(|v| v.is_finite() && (0.0..=100_000.0).contains(v))
    }
}
/// Explicit external force inputs for diagnostic scenarios, not GameMessages or
/// a substitute for move orders. Values are forces applied once at the given tick.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForceRecord {
    pub tick: u32,
    pub object: u32,
    pub force: [f32; 3],
}
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Snapshot {
    pub velocity: [f32; 3],
    pub acceleration: [f32; 3],
    pub previous_acceleration: [f32; 3],
    pub motive_expires: u32,
    pub ever_run: bool,
    pub was_airborne: bool,
}
#[derive(Debug, Clone)]
pub struct Physics {
    definition: Definition,
    state: Snapshot,
    locomotor_braking: bool,
}
#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub struct Inputs {
    pub held: bool,
    pub braking: bool,
    pub stick_to_ground: bool,
    pub allow_to_fall: bool,
    pub friction_when_airborne: bool,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Result {
    pub position: [f32; 3],
    pub sleep: u32,
    pub landed: bool,
    /// Original falling-damage amount; application/callback remains a boundary.
    pub falling_damage: f32,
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
    pub forces: Vec<ForceRecord>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locomotors: Option<crate::locomotor::Report>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Frame {
    pub tick: u32,
    pub report: Report,
}
impl Physics {
    pub fn new(definition: Definition) -> std::result::Result<Self, String> {
        if !definition.validate() {
            return Err("invalid physics definition".into());
        }
        Ok(Self {
            definition,
            state: Snapshot::default(),
            locomotor_braking: false,
        })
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
        let inverse_mass = 1.0 / self.definition.mass;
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
    }
    pub fn sleep_time(&self, now: u32, position: [f32; 3], ground: f32) -> u32 {
        if self.state.velocity == [0.0; 3]
            && self.state.acceleration == [0.0; 3]
            && !self.motive(now)
            && position[2] - ground <= 0.0
            && self.state.ever_run
        {
            SLEEP_FOREVER
        } else {
            SLEEP_NONE
        }
    }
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
        if !inputs.held {
            self.state.acceleration[2] += self.definition.gravity;
            let significant = position[2] - initial_ground > -9.0 * self.definition.gravity;
            if inputs.friction_when_airborne || !significant {
                if self.state.velocity[0] != 0.0 || self.state.velocity[1] != 0.0 {
                    let v = self.state.velocity;
                    let lateral_dot = v[0] * -direction[1] + v[1] * direction[0];
                    let lx = lateral_dot * -direction[1];
                    let ly = lateral_dot * direction[0];
                    let lf =
                        self.definition.mass * self.definition.lateral_friction.clamp(0.01, 0.99);
                    let mut force = [-(lf * lx), -(lf * ly), 0.0];
                    if !self.motive(now) {
                        let dot = v[0] * direction[0] + v[1] * direction[1];
                        let fx = dot * direction[0];
                        let fy = dot * direction[1];
                        let ff = self.definition.mass
                            * self.definition.forward_friction.clamp(0.01, 0.99);
                        force[0] += -(ff * fx);
                        force[1] += -(ff * fy);
                    }
                    // Internal friction does not wake/modify scheduler state.
                    self.apply_force(force, direction, now)
                        .expect("bounded physics friction");
                }
            } else {
                let aero = -self.definition.aerodynamic_friction.clamp(0.0, 0.99);
                for i in 0..3 {
                    self.state.acceleration[i] += self.state.velocity[i] * aero;
                }
            }
            for (i, coordinate) in position.iter_mut().enumerate() {
                self.state.velocity[i] += self.state.acceleration[i];
                if self.state.velocity[i].abs() < 0.001 {
                    self.state.velocity[i] = 0.0;
                }
                if i == 2 || !inputs.braking {
                    *coordinate += self.state.velocity[i];
                }
            }
            let ground_z = ground(position[0], position[1]);
            active_vz = self.state.velocity[2];
            if position[2] <= ground_z {
                let dz = ground_z - position[2];
                self.state.velocity[2] += dz;
                if self.state.velocity[2] > 0.0 {
                    self.state.velocity[2] = 0.0;
                }
                position[2] = ground_z;
            } else if inputs.stick_to_ground && !inputs.allow_to_fall {
                position[2] = ground_z;
            }
        }
        self.state.acceleration = [0.0; 3];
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
            net_speed * self.definition.mass * self.definition.fall_damage_factor
        } else {
            0.0
        };
        self.state.ever_run = true;
        self.state.was_airborne = airborne_end;
        Result {
            position,
            landed,
            falling_damage,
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
        word(self.state.motive_expires);
        word(self.state.ever_run as u32);
        word(self.state.was_airborne as u32);
    }
}
