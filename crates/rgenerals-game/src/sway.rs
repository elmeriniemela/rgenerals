//! Client chassis and body motion of locomotor-driven objects (presentation only):
//! `Drawable::calcPhysicsXform` for the FOUR_WHEELS (`calcPhysicsXformWheels`),
//! TREADS (`calcPhysicsXformTreads`), HOVER and WINGS
//! (`calcPhysicsXformHoverOrWings`), MOTORCYCLE (`calcPhysicsXformMotorcycle`) and
//! THRUST (`calcPhysicsXformThrust`) appearances, and `applyPhysicsXform`.
use rgenerals_sim::locomotor::{Appearance, ClientPhysics, Sway as Params};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::f32::consts::PI;

/// The client update module this file ports.
pub const UPDATE: &str = "SwayClientUpdate";

/// `TWheelInfo`: the suspension's tire height offsets, the smoothed front wheel
/// angle and how long the object was last in the air.
#[derive(Debug, Default, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WheelInfo {
    pub front_left: f32,
    pub front_right: f32,
    pub rear_left: f32,
    pub rear_right: f32,
    pub angle: f32,
    pub frames_airborne_counter: i32,
    pub frames_airborne: i32,
}
/// `DrawableLocoInfo`.
#[derive(Debug, Default, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct LocoInfo {
    pitch: f32,
    pitch_rate: f32,
    roll: f32,
    roll_rate: f32,
    accel_pitch: f32,
    accel_pitch_rate: f32,
    accel_roll: f32,
    accel_roll_rate: f32,
    overlap_z: f32,
    overlap_z_vel: f32,
    yaw_modulator: f32,
    pitch_modulator: f32,
    wheels: WheelInfo,
    /// THRUST's `m_yaw` and `m_wobble` (false: 1, rising; true: -1, falling).
    yaw: f32,
    wobble_down: bool,
}
/// `PhysicsXformInfo`: total pitch, roll, yaw and Z offset.
#[derive(Debug, Default, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
struct Xform {
    pitch: f32,
    roll: f32,
    yaw: f32,
    z: f32,
}
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Sway {
    /// Each drawable's loco info (allocated by its first calcPhysicsXform and kept
    /// across locomotor changes) and, when applied this frame, its xform.
    states: BTreeMap<u32, (LocoInfo, Option<Xform>)>,
    /// GameClientRandomValue, independent of the authoritative streams.
    random: u32,
    /// FloatUpdate's instance matrix of each floating drawable: yaw and pitch.
    #[serde(skip)]
    floats: BTreeMap<u32, [f32; 2]>,
    /// The templates with a SwayClientUpdate, and each such drawable's sway.
    #[serde(skip)]
    pub swaying: Vec<bool>,
    /// The view's camera for `Drawable::isVisible` (the scene's sphere cull); None
    /// counts every drawable as seen.
    #[serde(skip)]
    pub view: Option<crate::camera::Camera>,
    trees: BTreeMap<u32, TreeSway>,
}
/// SwayClientUpdate: the sway phase, its step, the current, limit and lean angles,
/// the breeze version it follows, whether it still sways, and the instance matrix
/// its rotations accumulate in.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct TreeSway {
    value: f32,
    delta: f32,
    angle: f32,
    limit: f32,
    lean: f32,
    version: Option<u32>,
    swaying: bool,
    instance: rgenerals_sim::matrix::Matrix,
}
impl Default for Sway {
    fn default() -> Self {
        Self {
            states: BTreeMap::new(),
            random: SEED,
            floats: BTreeMap::new(),
            swaying: vec![],
            view: None,
            trees: BTreeMap::new(),
        }
    }
}
const SEED: u32 = 0x2545_f491;
impl Sway {
    /// A save's loco infos (Drawable::xfer's `m_locoInfo`) and SwayClientUpdate
    /// states, keeping this setup's templates.
    pub fn load(&mut self, saved: &serde_json::Value) {
        if let Ok(loaded) = Self::deserialize(saved) {
            let swaying = std::mem::take(&mut self.swaying);
            *self = Self { swaying, ..loaded };
        }
    }
    pub fn reset(&mut self) {
        self.states.clear();
        self.random = SEED;
        self.floats.clear();
        self.trees.clear();
    }
    /// One client frame after the logic frame.
    pub fn step(&mut self, core: &rgenerals_sim::objects::World) {
        self.states.retain(|&id, _| core.object(id).is_some());
        self.floats.clear();
        // FloatUpdate::update: the logic frame's sway, Rotate_Y(yaw) then Rotate_X(pitch).
        let angle = core.tick() as f32;
        let sway = [(angle * 0.0291).sin() * 0.05, (angle * 0.0515).sin() * 0.05];
        self.trees.retain(|&id, _| core.object(id).is_some());
        let breeze = core.breeze();
        for o in core.objects() {
            let id = o.actor.id;
            if core.floats(id) {
                self.floats.insert(id, sway);
            }
            if self.swaying.get(o.template).copied().unwrap_or(false) {
                let t = self.trees.entry(id).or_insert(TreeSway {
                    value: 0.0,
                    delta: 0.0,
                    angle: 0.0,
                    limit: 0.0,
                    lean: 0.0,
                    version: None,
                    swaying: true,
                    instance: rgenerals_sim::matrix::IDENTITY,
                });
                // ToppleUpdate::applyTopplingForce stops the sway.
                if core.toppling(id) {
                    t.swaying = false;
                }
                let radius = core.bounding_circle_radius(o.template).unwrap_or(0.0);
                let seen = (self.view.as_ref()).is_none_or(|c| c.sees(o.position, radius));
                tree_sway(t, &breeze, core.burned(id), seen, &mut self.random);
            }
            let Some(input) = core.client_physics(id) else {
                if let Some((_, xform)) = self.states.get_mut(&id) {
                    *xform = None;
                }
                continue;
            };
            let (info, xform) = self.states.entry(id).or_default();
            *xform = Some(calc(info, &input, &mut self.random));
        }
    }
    /// SwayClientUpdate's `m_swaying`.
    #[cfg(test)]
    pub fn swaying(&self, id: u32) -> bool {
        self.trees.get(&id).is_some_and(|t| t.swaying)
    }
    /// `Drawable::getWheelInfo`: None until a calcPhysicsXform allocated the info.
    pub fn wheels(&self, id: u32) -> Option<WheelInfo> {
        self.states.get(&id).map(|(info, _)| info.wheels)
    }
    /// `applyPhysicsXform`: the drawn transform raised by the Z offset and turned by
    /// Rotate_Y(pitch), Rotate_X(-roll) and Rotate_Z(yaw).
    pub fn apply(
        &self,
        id: u32,
        mut m: rgenerals_sim::matrix::Matrix,
    ) -> rgenerals_sim::matrix::Matrix {
        if let Some((_, Some(x))) = self.states.get(&id) {
            m.translate(0.0, 0.0, x.z);
            m.rotate_y(x.pitch);
            m.rotate_x(-x.roll);
            m.rotate_z(x.yaw);
        }
        if let Some(&[yaw, pitch]) = self.floats.get(&id) {
            m.rotate_y(yaw);
            m.rotate_x(pitch);
        }
        if let Some(t) = self.trees.get(&id) {
            m.post_mul(&t.instance);
        }
        m
    }
}
/// SwayClientUpdate::clientUpdate under ScriptEngine's BreezeInfo (SET_TREE_SWAY
/// bumps its version): a new breeze rolls the limit, step and lean within
/// the randomness; each frame the phase steps and the instance matrix turns by the
/// angle's change against the breeze direction. A burned tree stops for good.
/// A new breeze is always taken up, even off screen, "so that things offscreen won't
/// 'pop' when first viewed"; otherwise only drawables in view sway.
fn tree_sway(
    t: &mut TreeSway,
    info: &crate::tree::Breeze,
    burned: bool,
    seen: bool,
    random: &mut u32,
) {
    if !t.swaying {
        return;
    }
    if t.version == Some(info.version) && !seen {
        return;
    }
    if t.version != Some(info.version) {
        // updateSway.
        if info.randomness == 0.0 {
            t.value = 0.0;
        }
        let delta = info.randomness * 0.5;
        t.limit = info.intensity * random_real(random, 1.0 - delta, 1.0 + delta);
        t.delta = 2.0 * PI / info.period as f32 * random_real(random, 1.0 - delta, 1.0 + delta);
        t.lean = info.lean * random_real(random, 1.0 - delta, 1.0 + delta);
        t.version = Some(info.version);
    }
    t.value += t.delta;
    if t.value > 2.0 * PI {
        t.value -= 2.0 * PI;
    }
    let target = t.value.cos() * t.limit + t.lean;
    let change = target - t.angle;
    let (dx, dy) = (info.direction.sin(), info.direction.cos());
    t.instance.in_place_pre_rotate_x(-change * dx);
    t.instance.in_place_pre_rotate_y(change * dy);
    t.angle = target;
    if burned {
        t.swaying = false;
    }
}
/// `calcPhysicsXform` plus its denormal hotfix.
fn calc(l: &mut LocoInfo, input: &ClientPhysics, random: &mut u32) -> Xform {
    let mut x = Xform::default();
    match input.appearance {
        Appearance::HoverOrWings => hover_or_wings(l, input, &mut x),
        Appearance::Treads => treads(l, input, &mut x, random),
        Appearance::Wheels(w) => wheels(l, input, w, &mut x, random),
        Appearance::Motorcycle(w) => motorcycle(l, input, w, &mut x, random),
        Appearance::Thrust => thrust(l, input.sway, &mut x),
    }
    for v in [&mut x.pitch, &mut x.roll, &mut x.yaw, &mut x.z] {
        if v.abs() < 1e-20 {
            *v = 0.0;
        }
    }
    x
}
/// Xorshift client randomness: `GameClientRandomValue(lo, hi)` (inclusive).
fn random_int(random: &mut u32, lo: i32, hi: i32) -> i32 {
    *random ^= *random << 13;
    *random ^= *random >> 17;
    *random ^= *random << 5;
    lo + (*random % (hi - lo + 1) as u32) as i32
}
/// `GameClientRandomValueReal(lo, hi)`.
fn random_real(random: &mut u32, lo: f32, hi: f32) -> f32 {
    let t = random_int(random, 0, 0xffff) as f32 / 65535.0;
    lo + (hi - lo) * t
}
fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len == 0.0 {
        return v;
    }
    v.map(|c| c / len)
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
/// The terrain's pitch and roll under the chassis (`dot * PI/2` along the
/// direction and its perpendicular).
fn ground_angles(input: &ClientPhysics, normal: [f32; 3]) -> (f32, f32) {
    let [dx, dy] = input.direction;
    let pitch = (normal[0] * dx + normal[1] * dy) * (PI / 2.0);
    let roll = (normal[0] * -dy + normal[1] * dx) * (PI / 2.0);
    (pitch, roll)
}
/// The shared chassis spring/damper: suspension toward the ground angles (when the
/// ground can push back), then acceleration recoil toward zero, the totals, the
/// motive force's acceleration reaction and the recoil limits.
fn chassis(l: &mut LocoInfo, input: &ClientPhysics, ground: (f32, f32), push: bool, x: &mut Xform) {
    let s = input.sway;
    if push {
        l.pitch_rate += -s.pitch_stiffness * (l.pitch - ground.0) + -s.pitch_damping * l.pitch_rate;
        if l.pitch_rate > 0.0 {
            l.pitch_rate *= 0.5;
        }
        l.roll_rate += -s.roll_stiffness * (l.roll - ground.1) + -s.roll_damping * l.roll_rate;
    }
    l.pitch += l.pitch_rate * s.uniform_axial_damping;
    l.roll += l.roll_rate * s.uniform_axial_damping;
    l.accel_pitch_rate +=
        -s.pitch_stiffness * l.accel_pitch + -s.pitch_damping * l.accel_pitch_rate;
    l.accel_pitch += l.accel_pitch_rate;
    l.accel_roll_rate += -s.roll_stiffness * l.accel_roll + -s.roll_damping * l.accel_roll_rate;
    l.accel_roll += l.accel_roll_rate;
    x.pitch = l.pitch + l.accel_pitch;
    x.roll = l.roll + l.accel_roll;
    if input.motive {
        let ([dx, dy], a) = (input.direction, input.acceleration);
        l.accel_pitch_rate += -(s.forward_accel * (dx * a[0] + dy * a[1]));
        l.accel_roll_rate += -(s.lateral_accel * (-dy * a[0] + dx * a[1]));
    }
    l.accel_pitch = clamp_pitch(l.accel_pitch, s);
    l.accel_roll = clamp_pitch(l.accel_roll, s);
}
/// `calcPhysicsXformTreads`: the chassis follows the ground, or the object it is
/// crushing (rising onto it, vibrating with speed), and drops back with fake gravity.
fn treads(l: &mut LocoInfo, input: &ClientPhysics, x: &mut Xform, random: &mut u32) {
    const OVERLAP_SHRINK_FACTOR: f32 = 0.8;
    const FLATTENED_OBJECT_HEIGHT: f32 = 0.5;
    const LEAVE_OVERLAP_PITCH_KICK: f32 = PI / 128.0;
    const OVERLAP_ROUGH_VIBRATION_FACTOR: f32 = 5.0;
    const MAX_ROUGH_VIBRATION: f32 = 0.5;
    let mut normal = input.normal;
    let mut overlap_z = 0.0;
    let v = input.velocity;
    if let Some(o) = &input.overlap {
        let [dx, dy] = o.offset;
        let center_dist_sqr = dx * dx + dy * dy;
        let max_center_dist = (o.radius + input.bounding_radius) * OVERLAP_SHRINK_FACTOR;
        if center_dist_sqr < max_center_dist * max_center_dist {
            let center_dist = center_dist_sqr.sqrt();
            let amount = (1.0 - center_dist / max_center_dist).clamp(0.0, 1.0);
            let rough = ((v[0] * v[0] + v[1] * v[1]) * OVERLAP_ROUGH_VIBRATION_FACTOR)
                .min(MAX_ROUGH_VIBRATION);
            let height = if o.flat {
                FLATTENED_OBJECT_HEIGHT
            } else {
                o.height
            };
            if amount < FLATTENED_OBJECT_HEIGHT && !o.flat {
                overlap_z = height * 2.0 * amount;
                // A vector along the "surface", not the actual geometry.
                let along = [dx / center_dist, dy / center_dist, 0.2];
                let up = normalize([
                    random_real(random, -rough, rough),
                    random_real(random, -rough, rough),
                    1.0,
                ]);
                let perpendicular = cross(along, up);
                normal = normalize(cross(perpendicular, along));
            } else {
                // Sitting on top of the object.
                overlap_z = height;
                normal = normalize([
                    random_real(random, -rough, rough),
                    random_real(random, -rough, rough),
                    1.0,
                ]);
            }
        }
    } else if input.previous_overlap && l.overlap_z > 0.0 {
        // Leaving an overlap into the air kicks the pitch.
        l.pitch_rate += LEAVE_OVERLAP_PITCH_KICK;
    }
    let ground = ground_angles(input, normal);
    let push = input.overlap.is_some() || l.overlap_z <= 0.0;
    chassis(l, input, ground, push, x);
    if overlap_z > l.overlap_z {
        l.overlap_z = overlap_z;
        l.overlap_z_vel = 0.0;
    }
    let z = l.overlap_z / 2.0;
    if l.overlap_z > 0.0 {
        l.overlap_z_vel -= 0.2;
        l.overlap_z += l.overlap_z_vel;
    }
    if l.overlap_z <= 0.0 {
        l.overlap_z = 0.0;
        l.overlap_z_vel = 0.0;
    }
    x.z = z;
}
/// `calcPhysicsXformWheels`: random bounce with speed, the chassis spring and,
/// with HasSuspension, each tire's height offset and the smoothed wheel angle;
/// the chassis rises by its tilt against the ground.
fn wheels(
    l: &mut LocoInfo,
    input: &ClientPhysics,
    w: &rgenerals_sim::locomotor::Wheels,
    x: &mut Xform,
    random: &mut u32,
) {
    const WHEEL_SMOOTHNESS: f32 = 10.0;
    const SPRING_FACTOR: f32 = 0.9;
    let max_extension = w.max_extension;
    let ground = ground_angles(input, input.normal);
    let (length, width) = (input.major, input.minor);
    if input.airborne {
        let wheel = &mut l.wheels;
        if w.suspension {
            // Wheels extend when airborne.
            wheel.frames_airborne = 0;
            wheel.frames_airborne_counter += 1;
            let target = if input.height > -max_extension {
                max_extension
            } else {
                0.0
            };
            wheel.rear_left += (target - wheel.rear_left) / 2.0;
            wheel.rear_right += (target - wheel.rear_right) / 2.0;
        }
        let pitch_height = length * (l.pitch + l.accel_pitch - ground.0).sin();
        let roll_height = width * (l.roll + l.accel_roll - ground.1).sin();
        // Keep the same orientation while flying through the air.
        x.z = pitch_height.abs() / 4.0 + roll_height.abs() / 4.0;
        return;
    }
    let v = input.velocity;
    bounce(l, input, w, random);
    chassis(l, input, ground, true, x);
    x.z = 0.0;
    let pitch_height = length * (x.pitch - ground.0).sin();
    let roll_height = width * (x.roll - ground.1).sin();
    if w.suspension {
        let wheel = &mut l.wheels;
        wheel.frames_airborne = wheel.frames_airborne_counter;
        wheel.frames_airborne_counter = 0;
        let mut angle = match input.turning {
            -1 => -w.turn_angle,
            1 => w.turn_angle,
            _ => 0.0,
        };
        if forward_speed_2d(v, input.direction) < 0.0 {
            // Moving backwards turns the wheels the other way.
            angle = -angle;
        }
        wheel.angle += (angle - wheel.angle) / WHEEL_SMOOTHNESS;
        let (mut fl, mut fr, mut rl, mut rr);
        if pitch_height < 0.0 {
            // The front rises.
            fl = SPRING_FACTOR * (pitch_height / 3.0 + pitch_height / 2.0);
            fr = fl;
            rl = -pitch_height / 2.0 + pitch_height / 4.0;
            rr = rl;
        } else {
            // The back rises.
            fl = -pitch_height / 4.0 + pitch_height / 2.0;
            fr = fl;
            rl = SPRING_FACTOR * (-pitch_height / 2.0 + -pitch_height / 3.0);
            rr = rl;
        }
        if roll_height > 0.0 {
            // The right side rises.
            fr += -SPRING_FACTOR * (roll_height / 3.0 + roll_height / 2.0);
            rr += -SPRING_FACTOR * (roll_height / 3.0 + roll_height / 2.0);
            rl += roll_height / 2.0 - roll_height / 4.0;
            fl += roll_height / 2.0 - roll_height / 4.0;
        } else {
            fr += -roll_height / 2.0 + roll_height / 4.0;
            rr += -roll_height / 2.0 + roll_height / 4.0;
            rl += SPRING_FACTOR * (roll_height / 3.0 + roll_height / 2.0);
            fl += SPRING_FACTOR * (roll_height / 3.0 + roll_height / 2.0);
        }
        for (current, new) in [
            (&mut wheel.front_left, fl),
            (&mut wheel.front_right, fr),
            (&mut wheel.rear_left, rl),
            (&mut wheel.rear_right, rr),
        ] {
            // Going down is damped a bit; going up is immediate.
            if new < *current {
                *current += (new - *current) / 2.0;
            } else {
                *current = new;
            }
            if *current < max_extension {
                *current = max_extension;
            }
        }
    }
    // Past 22 degrees the chassis rises more.
    let pitch = (x.pitch - ground.0).abs();
    let divisor = if pitch > PI / 8.0 {
        ((4.0 * PI / 8.0) + (pitch - PI / 8.0)) / pitch
    } else {
        4.0
    };
    x.z += pitch_height.abs() / divisor;
    x.z += roll_height.abs() / divisor;
}
/// The random BounceAmount kick above a tenth of the top speed, scaled by the
/// speed fraction, while the chassis is nearly still.
fn bounce(
    l: &mut LocoInfo,
    input: &ClientPhysics,
    w: &rgenerals_sim::locomotor::Wheels,
    random: &mut u32,
) {
    let v = input.velocity;
    let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let max_speed = input.max_speed;
    if speed > max_speed / 10.0 {
        let factor = speed / max_speed;
        let kick = w.bounce * factor;
        if l.pitch_rate.abs() < factor * w.bounce / 4.0
            && l.roll_rate.abs() < factor * w.bounce / 8.0
        {
            let (pitch, roll) = match random_int(random, 0, 3) {
                0 => (-kick, -kick / 2.0),
                1 => (kick, -kick / 2.0),
                2 => (-kick, kick / 2.0),
                _ => (kick, kick / 2.0),
            };
            l.pitch_rate += pitch;
            l.roll_rate += roll;
        }
    }
}
/// `calcPhysicsXformMotorcycle`: the wheels xform for one front and one rear wheel.
/// It differs from FOUR_WHEELS in these ways:
/// - In the air the chassis keeps animating and levels out toward zero.
/// - It never halves a rising pitch rate.
/// - The tires follow the pitch only.
/// - The airborne Z offset is reset before it is used, and the suspension block
///   runs in the air too, overriding the rear wheel's extension.
/// - The roll "clamp" (`> 0.5 && < -0.5`) can never pass, so the drawn roll is zero.
fn motorcycle(
    l: &mut LocoInfo,
    input: &ClientPhysics,
    w: &rgenerals_sim::locomotor::Wheels,
    x: &mut Xform,
    random: &mut u32,
) {
    const WHEEL_SMOOTHNESS: f32 = 10.0;
    const SPRING_FACTOR: f32 = 0.9;
    let s = input.sway;
    let max_extension = w.max_extension;
    let ground = ground_angles(input, input.normal);
    let (length, width) = (input.major, input.minor);
    let airborne = input.airborne;
    if airborne && w.suspension {
        // Wheels extend when airborne.
        let wheel = &mut l.wheels;
        wheel.frames_airborne = 0;
        wheel.frames_airborne_counter += 1;
        let target = if input.height > -max_extension {
            max_extension
        } else {
            0.0
        };
        wheel.rear_left += (target - wheel.rear_left) / 2.0;
        wheel.rear_right = wheel.rear_left;
    }
    if !airborne {
        bounce(l, input, w, random);
    }
    // The ground pushes back only when touching it; in the air the chassis levels.
    let (pitch_to, roll_to) = if airborne { (0.0, 0.0) } else { ground };
    l.pitch_rate += -s.pitch_stiffness * (l.pitch - pitch_to) + -s.pitch_damping * l.pitch_rate;
    l.roll_rate += -s.roll_stiffness * (l.roll - roll_to) + -s.roll_damping * l.roll_rate;
    l.pitch += l.pitch_rate * s.uniform_axial_damping;
    l.roll += l.roll_rate * s.uniform_axial_damping;
    l.accel_pitch_rate +=
        -s.pitch_stiffness * l.accel_pitch + -s.pitch_damping * l.accel_pitch_rate;
    l.accel_pitch += l.accel_pitch_rate;
    l.accel_roll_rate += -s.roll_stiffness * l.accel_roll + -s.roll_damping * l.accel_roll_rate;
    l.accel_roll += l.accel_roll_rate;
    x.pitch = l.pitch + l.accel_pitch;
    let unclamped = l.roll + l.accel_roll;
    #[allow(clippy::impossible_comparisons)]
    let roll = if unclamped > 0.5 && unclamped < -0.5 {
        unclamped
    } else {
        0.0
    };
    x.roll = roll;
    if input.motive {
        let ([dx, dy], a) = (input.direction, input.acceleration);
        l.accel_pitch_rate += -(s.forward_accel * (dx * a[0] + dy * a[1]));
        l.accel_roll_rate += -(s.lateral_accel * (-dy * a[0] + dx * a[1]));
    }
    l.accel_pitch = clamp_pitch(l.accel_pitch, s);
    l.accel_roll = clamp_pitch(l.accel_roll, s);
    x.z = 0.0;
    let pitch_height = length * (x.pitch - ground.0).sin();
    let roll_height = width * (x.roll - ground.1).sin();
    if w.suspension {
        let wheel = &mut l.wheels;
        wheel.frames_airborne = wheel.frames_airborne_counter;
        wheel.frames_airborne_counter = 0;
        let mut angle = match input.turning {
            -1 => -w.turn_angle,
            1 => w.turn_angle,
            _ => 0.0,
        };
        if forward_speed_2d(input.velocity, input.direction) < 0.0 {
            angle = -angle;
        }
        wheel.angle += (angle - wheel.angle) / WHEEL_SMOOTHNESS;
        let (front, rear) = if pitch_height < 0.0 {
            // The front rises.
            (
                SPRING_FACTOR * (pitch_height / 3.0 + pitch_height / 2.0),
                -pitch_height / 2.0 + pitch_height / 4.0,
            )
        } else {
            // The back rises.
            (
                -pitch_height / 4.0 + pitch_height / 2.0,
                SPRING_FACTOR * (-pitch_height / 2.0 + -pitch_height / 3.0),
            )
        };
        for (left, right, new) in [
            (&mut wheel.front_left, &mut wheel.front_right, front),
            (&mut wheel.rear_left, &mut wheel.rear_right, rear),
        ] {
            // Going down is damped a bit; going up is immediate.
            if new < *left {
                *left += (new - *left) / 2.0;
            } else {
                *left = new;
            }
            if *left < max_extension {
                *left = max_extension;
            }
            *right = *left;
        }
    }
    let pitch = (x.pitch - ground.0).abs();
    let divisor = if pitch > PI / 8.0 {
        ((4.0 * PI / 8.0) + (pitch - PI / 8.0)) / pitch
    } else {
        4.0
    };
    if !airborne {
        x.z += pitch_height.abs() / divisor;
        x.z += roll_height.abs() / divisor;
    }
}
/// `calcPhysicsXformThrust`: pitch and yaw wobble together between ThrustMinWobble
/// and ThrustMaxWobble by ThrustWobbleRate (half steps near the ends), and the roll
/// spins by ThrustRoll each frame (the SCUD Storm's missiles).
fn thrust(l: &mut LocoInfo, s: &Params, x: &mut Xform) {
    let rate = s.wobble_rate;
    if rate != 0.0 {
        let step = if !l.wobble_down {
            if l.pitch < s.max_wobble - rate * 2.0 {
                rate
            } else {
                rate / 2.0
            }
        } else if l.pitch >= s.min_wobble + rate * 2.0 {
            -rate
        } else {
            -rate / 2.0
        };
        l.pitch += step;
        l.yaw += step;
        if !l.wobble_down && l.pitch >= s.max_wobble {
            l.wobble_down = true;
        } else if l.wobble_down && l.pitch <= s.min_wobble {
            l.wobble_down = false;
        }
        x.pitch = l.pitch;
        x.yaw = l.yaw;
    }
    if s.thrust_roll != 0.0 {
        l.roll += s.thrust_roll;
        x.roll = l.roll;
    }
}
/// `PhysicsBehavior::getForwardSpeed2D`'s signed component-wise magnitude.
pub fn forward_speed_2d(v: [f32; 3], dir: [f32; 2]) -> f32 {
    let (x, y) = (v[0] * dir[0], v[1] * dir[1]);
    let speed = (x * x + y * y).sqrt();
    if x + y >= 0.0 { speed } else { -speed }
}
/// `calcPhysicsXformHoverOrWings` (no Z offset).
fn hover_or_wings(l: &mut LocoInfo, input: &ClientPhysics, x: &mut Xform) {
    let s = input.sway;
    let ([dx, dy], v, a) = (input.direction, input.velocity, input.acceleration);
    l.pitch_rate += -s.pitch_stiffness * l.pitch + -s.pitch_damping * l.pitch_rate;
    l.roll_rate += -s.roll_stiffness * l.roll + -s.roll_damping * l.roll_rate;
    l.pitch += l.pitch_rate * s.uniform_axial_damping;
    l.roll += l.roll_rate * s.uniform_axial_damping;
    l.accel_pitch_rate +=
        -s.pitch_stiffness * l.accel_pitch + -s.pitch_damping * l.accel_pitch_rate;
    l.accel_pitch += l.accel_pitch_rate;
    l.accel_roll_rate += -s.roll_stiffness * l.accel_roll + -s.roll_damping * l.accel_roll_rate;
    l.accel_roll += l.accel_roll_rate;
    let mut pitch = l.pitch + l.accel_pitch;
    let roll = l.roll + l.accel_roll;
    if input.motive {
        if s.pitch_by_z_vel != 0.0 && v[2].abs() > 0.001 {
            l.pitch -= s.pitch_by_z_vel * v[2].atan2((v[0] * v[0] + v[1] * v[1]).sqrt());
        }
        l.pitch += -(s.forward_vel * (dx * v[0] + dy * v[1]));
        l.roll += -(s.lateral_vel * (-dy * v[0] + dx * v[1]));
        l.accel_pitch_rate += -(s.forward_accel * (dx * a[0] + dy * a[1]));
        l.accel_roll_rate += -(s.lateral_accel * (-dy * a[0] + dx * a[1]));
    }
    l.accel_pitch = clamp_pitch(l.accel_pitch, s);
    l.accel_roll = clamp_pitch(l.accel_roll, s);
    l.yaw_modulator += s.rudder_rate;
    let yaw = s.rudder_degree * l.yaw_modulator.sin();
    l.pitch_modulator += s.elevator_rate;
    pitch += s.elevator_degree * l.pitch_modulator.cos();
    *x = Xform {
        pitch,
        roll,
        yaw,
        z: 0.0,
    };
}
/// Both acceleration angles share the pitch limits.
fn clamp_pitch(v: f32, s: &Params) -> f32 {
    if v > s.decel_pitch_limit {
        s.decel_pitch_limit
    } else if v < -s.accel_pitch_limit {
        -s.accel_pitch_limit
    } else {
        v
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use rgenerals_sim::locomotor::{Overlap, Wheels};
    fn input<'a>(sway: &'a Params, appearance: Appearance<'a>) -> ClientPhysics<'a> {
        ClientPhysics {
            sway,
            appearance,
            direction: [1.0, 0.0],
            velocity: [0.0; 3],
            acceleration: [0.0; 3],
            motive: false,
            normal: [0.0, 0.0, 1.0],
            height: 0.0,
            airborne: false,
            major: 10.0,
            minor: 5.0,
            bounding_radius: 11.0,
            max_speed: 30.0,
            turning: 0,
            overlap: None,
            previous_overlap: false,
        }
    }
    /// Source-derived: a banking turn rolls the body toward the lateral velocity
    /// and the spring/damper settles it back to level once the motive force stops.
    #[test]
    fn wings_roll_into_lateral_velocity_and_settle() {
        let sway = Params {
            pitch_stiffness: 0.5,
            roll_stiffness: 0.4,
            pitch_damping: 0.9,
            roll_damping: 0.8,
            lateral_vel: 0.2,
            pitch_by_z_vel: 1.0,
            ..Default::default()
        };
        let mut info = LocoInfo::default();
        let mut input = ClientPhysics {
            velocity: [5.0, 1.0, 0.0],
            motive: true,
            ..input(&sway, Appearance::HoverOrWings)
        };
        let mut random = SEED;
        let mut rolls = vec![];
        for _ in 0..3 {
            rolls.push(calc(&mut info, &input, &mut random).roll);
        }
        // Each frame reads the roll before that frame's velocity term adds to it.
        for (actual, expected) in rolls.into_iter().zip([0.0, -0.12, -0.176]) {
            assert!((actual - expected).abs() < 1e-6, "{actual} {expected}");
        }
        input.motive = false;
        let mut last = 0.0;
        for _ in 0..120 {
            last = calc(&mut info, &input, &mut random).roll;
        }
        assert!(last.abs() < 1e-3, "{last}");
    }
    /// Source-derived calcPhysicsXformTreads: on a slope the chassis settles to the
    /// ground pitch; braking (negative forward acceleration under motive force)
    /// pitches the nose by ForwardAccelerationPitchFactor within the limits.
    /// Synthetic: a save keeps the loco infos, tree sways and random state, and the
    /// loading setup keeps its own SwayClientUpdate templates.
    #[test]
    fn a_save_keeps_loco_infos_and_tree_sways() {
        let mut saved = Sway::default();
        let info = LocoInfo {
            pitch: 0.1,
            roll_rate: -0.02,
            ..Default::default()
        };
        saved.states.insert(7, (info, Some(Xform::default())));
        saved.random = 99;
        saved.swaying = vec![true];
        let value = serde_json::to_value(&saved).unwrap();
        let mut loaded = Sway {
            swaying: vec![false, true],
            ..Default::default()
        };
        loaded.load(&value);
        assert_eq!(serde_json::to_value(&loaded).unwrap(), value);
        assert_eq!(loaded.swaying, [false, true]);
    }
    #[test]
    fn treads_follow_the_slope_and_dip_when_braking() {
        let sway = Params {
            pitch_stiffness: 0.05,
            roll_stiffness: 0.025,
            pitch_damping: 0.8,
            roll_damping: 0.3,
            forward_accel: 0.5,
            accel_pitch_limit: 5f32.to_radians(),
            decel_pitch_limit: 5f32.to_radians(),
            ..Default::default()
        };
        let slope = normalize([0.2, 0.0, 1.0]);
        let mut input = ClientPhysics {
            normal: slope,
            ..input(&sway, Appearance::Treads)
        };
        let (mut info, mut random) = (LocoInfo::default(), SEED);
        let mut x = Xform::default();
        for _ in 0..600 {
            x = calc(&mut info, &input, &mut random);
        }
        let ground = slope[0] * PI / 2.0;
        assert!((x.pitch - ground).abs() < 1e-3, "{} {ground}", x.pitch);
        assert_eq!(x.z, 0.0);
        input.motive = true;
        input.acceleration = [-1.0, 0.0, 0.0];
        for _ in 0..30 {
            x = calc(&mut info, &input, &mut random);
        }
        // The total reads the recoil pitch before this frame's limit applies.
        assert!(x.pitch - info.pitch > 0.0);
        assert_eq!(info.accel_pitch, sway.decel_pitch_limit);
    }
    /// Source-derived: driving onto a crushed object raises the chassis by half the
    /// overlap height (flattened things count as 0.5 high), then fake gravity drops
    /// it back once the overlap ends, kicking the pitch.
    #[test]
    fn treads_ride_up_over_crushed_objects_and_drop_back() {
        let sway = Params::default();
        let car = Overlap {
            offset: [2.0, 0.0],
            radius: 10.0,
            height: 8.0,
            flat: false,
        };
        let mut input = ClientPhysics {
            overlap: Some(car),
            ..input(&sway, Appearance::Treads)
        };
        let (mut info, mut random) = (LocoInfo::default(), SEED);
        let x = calc(&mut info, &input, &mut random);
        // Centers 2 apart within 0.8 * 21: amount over 0.5 means sitting on top.
        assert_eq!(x.z, 4.0);
        input.overlap = Some(Overlap { flat: true, ..car });
        let x = calc(&mut info, &input, &mut random);
        // The higher overlap stays and falls (-0.2 per frame, accelerating).
        assert!((x.z - 7.8 / 2.0).abs() < 1e-5, "{}", x.z);
        input.overlap = None;
        input.previous_overlap = true;
        let before = info.pitch_rate;
        calc(&mut info, &input, &mut random);
        assert!(info.pitch_rate > before);
        input.previous_overlap = false;
        let mut frames = 0;
        while calc(&mut info, &input, &mut random).z > 0.0 {
            frames += 1;
            assert!(frames < 30);
        }
        assert_eq!(info.overlap_z, 0.0);
    }
    /// Source-derived calcPhysicsXformWheels: with HasSuspension a nose-up chassis
    /// lowers the front tires and raises the rear ones (dropping by half a step at
    /// most per frame), the wheel angle smooths toward FrontWheelTurnAngle (mirrored
    /// in reverse) and an airborne truck extends its rear wheels.
    #[test]
    fn wheels_suspend_tires_steer_and_extend_in_the_air() {
        let sway = Params::default();
        let wheels = Wheels {
            min_turn_speed: 0.0,
            pivot: 0.0,
            can_reverse: true,
            bounding_radius: 11.0,
            major_radius: 10.0,
            turn_angle: 0.5,
            suspension: true,
            bounce: 0.0,
            max_extension: -2.3,
            motorcycle: false,
        };
        let mut input = ClientPhysics {
            turning: 1,
            velocity: [5.0, 0.0, 0.0],
            ..input(&sway, Appearance::Wheels(&wheels))
        };
        let (mut info, mut random) = (LocoInfo::default(), SEED);
        info.pitch = -0.2;
        calc(&mut info, &input, &mut random);
        let w = info.wheels;
        assert!((w.angle - 0.05).abs() < 1e-6, "{}", w.angle);
        assert!(w.front_left < 0.0 && w.front_left == w.front_right);
        assert!(w.rear_left > 0.0 && w.rear_left == w.rear_right);
        assert!(w.front_left >= -2.3);
        input.velocity = [-5.0, 0.0, 0.0];
        calc(&mut info, &input, &mut random);
        assert!(info.wheels.angle < 0.05);
        input.airborne = true;
        input.height = 10.0;
        let before = info.wheels;
        let x = calc(&mut info, &input, &mut random);
        assert_eq!(info.wheels.frames_airborne_counter, 1);
        assert_eq!(info.wheels.front_left, before.front_left);
        assert!((info.wheels.rear_left - (before.rear_left - 2.3) / 2.0).abs() < 1e-6);
        assert!(x.z > 0.0);
        input.airborne = false;
        calc(&mut info, &input, &mut random);
        assert_eq!(info.wheels.frames_airborne, 1);
    }
    /// Source-derived: above a tenth of the top speed a still chassis gets a random
    /// BounceAmount kick scaled by the speed fraction.
    #[test]
    fn wheels_bounce_with_speed() {
        let sway = Params::default();
        let wheels = Wheels {
            min_turn_speed: 0.0,
            pivot: 0.0,
            can_reverse: false,
            bounding_radius: 11.0,
            major_radius: 10.0,
            turn_angle: 0.0,
            suspension: false,
            bounce: 0.03,
            max_extension: 0.0,
            motorcycle: false,
        };
        let mut input = ClientPhysics {
            velocity: [2.0, 0.0, 0.0],
            ..input(&sway, Appearance::Wheels(&wheels))
        };
        let (mut info, mut random) = (LocoInfo::default(), SEED);
        calc(&mut info, &input, &mut random);
        assert_eq!(info.pitch_rate, 0.0);
        input.velocity = [15.0, 0.0, 0.0];
        calc(&mut info, &input, &mut random);
        assert!(info.pitch != 0.0 || info.roll != 0.0);
    }
    /// Source-derived calcPhysicsXformMotorcycle: the drawn roll is always zero (the
    /// impossible roll clamp), the tires follow the pitch only, and in the air the
    /// chassis levels toward zero with no Z offset.
    #[test]
    fn motorcycle_never_rolls_and_levels_in_the_air() {
        let sway = Params {
            lateral_accel: 0.5,
            accel_pitch_limit: 0.5,
            decel_pitch_limit: 0.5,
            ..Default::default()
        };
        let wheels = Wheels {
            min_turn_speed: 0.0,
            pivot: 0.0,
            can_reverse: false,
            bounding_radius: 11.0,
            major_radius: 10.0,
            turn_angle: 0.1,
            suspension: true,
            bounce: 0.0,
            max_extension: -1.8,
            motorcycle: true,
        };
        let mut input = ClientPhysics {
            motive: true,
            acceleration: [0.0, 1.0, 0.0],
            ..input(&sway, Appearance::Motorcycle(&wheels))
        };
        let (mut info, mut random) = (LocoInfo::default(), SEED);
        info.pitch = -0.2;
        for _ in 0..3 {
            let x = calc(&mut info, &input, &mut random);
            assert_eq!(x.roll, 0.0);
            assert!(x.z > 0.0);
        }
        assert!(info.accel_roll != 0.0, "the lateral reaction still runs");
        let w = info.wheels;
        assert!(w.front_left == w.front_right && w.rear_left == w.rear_right);
        input.airborne = true;
        input.height = 10.0;
        let before = (info.pitch, info.wheels.rear_left);
        let x = calc(&mut info, &input, &mut random);
        assert_eq!(x.z, 0.0);
        assert!(
            info.pitch.abs() < before.0.abs(),
            "{} {}",
            info.pitch,
            before.0
        );
        // The suspension block runs in the air too, overriding the extension.
        assert!(info.wheels.rear_left >= -1.8 && info.wheels.rear_left != before.1);
        // The airborne counter is read back into frames_airborne the same frame.
        assert_eq!(info.wheels.frames_airborne, 1);
        assert_eq!(info.wheels.frames_airborne_counter, 0);
    }
    /// Source-derived calcPhysicsXformThrust: ThrustRoll spins the roll every frame,
    /// and pitch and yaw wobble between ThrustMinWobble and ThrustMaxWobble with half
    /// steps near the ends.
    #[test]
    fn thrust_rolls_and_wobbles() {
        let sway = Params {
            thrust_roll: 0.06,
            wobble_rate: 0.1,
            min_wobble: -0.2,
            max_wobble: 0.2,
            ..Default::default()
        };
        let input = input(&sway, Appearance::Thrust);
        let (mut info, mut random) = (LocoInfo::default(), SEED);
        let mut pitches = vec![];
        for frame in 1..=8 {
            let x = calc(&mut info, &input, &mut random);
            assert!((x.roll - 0.06 * frame as f32).abs() < 1e-5);
            assert_eq!(x.pitch, x.yaw);
            pitches.push((x.pitch * 100.0).round() as i32);
        }
        assert_eq!(pitches, [5, 10, 15, 20, 10, 0, -10, -15]);
    }

    /// Source-derived SwayClientUpdate: the first frame rolls the sway within the
    /// default breeze's randomness, each frame the angle follows cos(phase) * limit +
    /// lean and the instance matrix leans the treetop along the breeze direction; a
    /// burned tree freezes where it is.
    #[test]
    fn a_tree_sways_with_the_breeze_until_it_burns() {
        let mut t = TreeSway {
            value: 0.0,
            delta: 0.0,
            angle: 0.0,
            limit: 0.0,
            lean: 0.0,
            version: None,
            swaying: true,
            instance: rgenerals_sim::matrix::IDENTITY,
        };
        let mut random = SEED;
        let info = crate::tree::Breeze::default();
        tree_sway(&mut t, &info, false, true, &mut random);
        assert!((t.limit / info.intensity - 1.0).abs() <= 0.1 + 1e-6);
        assert!((t.delta * info.period as f32 / (2.0 * PI) - 1.0).abs() <= 0.1 + 1e-6);
        let expected = t.delta.cos() * t.limit + t.lean;
        assert!((t.angle - expected).abs() < 1e-6);
        // The top leans away from straight up by the current angle.
        let up = t.instance.rotate_vector([0.0, 0.0, 1.0]);
        assert!((up[2] - t.angle.cos()).abs() < 1e-4, "{up:?}");
        for _ in 0..10 {
            tree_sway(&mut t, &info, false, true, &mut random);
        }
        // Out of view the sway holds until it is seen or the breeze changes.
        let held = (t.value, t.angle);
        tree_sway(&mut t, &info, false, false, &mut random);
        assert_eq!((t.value, t.angle), held);
        let gust = crate::tree::Breeze {
            version: info.version + 1,
            ..info
        };
        tree_sway(&mut t, &gust, false, false, &mut random);
        assert_eq!(t.version, Some(gust.version));
        tree_sway(&mut t, &info, false, true, &mut random);
        let phase = t.value;
        tree_sway(&mut t, &info, true, true, &mut random);
        assert!(!t.swaying);
        let (angle, instance) = (t.angle, t.instance);
        tree_sway(&mut t, &info, false, true, &mut random);
        assert_eq!(
            (t.angle, t.instance, t.value),
            (angle, instance, phase + t.delta)
        );
    }

    /// Local integration on Winding River: a Crusader crossing the KandaharBridge
    /// tilts to the deck (getLayerHeight's normal on the object's layer), level over
    /// the river instead of rearing up to the riverbanks below.
    #[test]
    fn stock_crusader_rides_level_over_a_bridge_deck() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 600,
            "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "AmericaTankCrusader",
                "position": [2320.0, 482.0, 0.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group",
                    "new_group": true, "objects": [1]}},
                {"tick": 1, "player": 1, "message": {"type": "do_move_to",
                    "position": [1740.0, 478.0, 0.0]}}],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true},
        });
        let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let mut sway = Sway::default();
        let mut over_river = 0;
        for _ in 0..600 {
            player.single_step();
            let core = player.world.core();
            sway.step(core);
            let p = core.object(1).unwrap().position;
            if (p[0] - 2060.0).abs() > 150.0 {
                continue;
            }
            over_river += 1;
            let x = sway.states[&1].1.unwrap();
            assert!(x.pitch.abs() < 0.1 && x.roll.abs() < 0.1, "{p:?} {x:?}");
        }
        assert!(over_river > 30, "{over_river}");
    }
}
