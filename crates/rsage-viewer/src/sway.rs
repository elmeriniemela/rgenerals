//! Client body sway of hovering and winged locomotors (presentation only):
//! `Drawable::calcPhysicsXformHoverOrWings` and `applyPhysicsXform`. Treads, wheels,
//! motorcycle and thrust appearances are not ported.
use std::collections::BTreeMap;

/// `DrawableLocoInfo`'s HOVER/WINGS fields.
#[derive(Debug, Default, Clone, Copy)]
struct LocoInfo {
    pitch: f32,
    pitch_rate: f32,
    roll: f32,
    roll_rate: f32,
    accel_pitch: f32,
    accel_pitch_rate: f32,
    accel_roll: f32,
    accel_roll_rate: f32,
    yaw_modulator: f32,
    pitch_modulator: f32,
}
#[derive(Debug, Default)]
pub struct Sway {
    /// Each drawable's loco info and, when applied this frame, its total pitch,
    /// roll and yaw.
    states: BTreeMap<u32, (LocoInfo, Option<[f32; 3]>)>,
}
impl Sway {
    pub fn reset(&mut self) {
        self.states.clear();
    }
    /// One client frame after the logic frame.
    pub fn step(&mut self, core: &rsage_sim::objects::World) {
        self.states.retain(|&id, _| core.object(id).is_some());
        for o in core.objects() {
            let id = o.actor.id;
            let Some(input) = core.client_physics(id) else {
                if let Some((_, xform)) = self.states.get_mut(&id) {
                    *xform = None;
                }
                continue;
            };
            let (info, xform) = self.states.entry(id).or_default();
            *xform = Some(calc(info, &input));
        }
    }
    /// `applyPhysicsXform`: the drawn transform turned by Rotate_Y(pitch),
    /// Rotate_X(-roll) and Rotate_Z(yaw) (HOVER/WINGS keep a zero Z offset).
    pub fn apply(&self, id: u32, mut m: rsage_sim::matrix::Matrix) -> rsage_sim::matrix::Matrix {
        if let Some((_, Some([pitch, roll, yaw]))) = self.states.get(&id) {
            m.rotate_y(*pitch);
            m.rotate_x(-roll);
            m.rotate_z(*yaw);
        }
        m
    }
}
/// `calcPhysicsXformHoverOrWings` plus `calcPhysicsXform`'s denormal hotfix.
fn calc(l: &mut LocoInfo, input: &rsage_sim::locomotor::ClientPhysics) -> [f32; 3] {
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
    [pitch, roll, yaw].map(|v| if v.abs() < 1e-20 { 0.0 } else { v })
}
/// Both acceleration angles share the pitch limits.
fn clamp_pitch(v: f32, s: &rsage_sim::locomotor::Sway) -> f32 {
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
    /// Source-derived: a banking turn rolls the body toward the lateral velocity
    /// and the spring/damper settles it back to level once the motive force stops.
    #[test]
    fn wings_roll_into_lateral_velocity_and_settle() {
        let sway = rsage_sim::locomotor::Sway {
            pitch_stiffness: 0.5,
            roll_stiffness: 0.4,
            pitch_damping: 0.9,
            roll_damping: 0.8,
            lateral_vel: 0.2,
            pitch_by_z_vel: 1.0,
            ..Default::default()
        };
        let mut info = LocoInfo::default();
        let mut input = rsage_sim::locomotor::ClientPhysics {
            sway: &sway,
            direction: [1.0, 0.0],
            velocity: [5.0, 1.0, 0.0],
            acceleration: [0.0; 3],
            motive: true,
        };
        let mut rolls = vec![];
        for _ in 0..3 {
            rolls.push(calc(&mut info, &input)[1]);
        }
        // Each frame reads the roll before that frame's velocity term adds to it.
        for (actual, expected) in rolls.into_iter().zip([0.0, -0.12, -0.176]) {
            assert!((actual - expected).abs() < 1e-6, "{actual} {expected}");
        }
        input.motive = false;
        let mut last = 0.0;
        for _ in 0..120 {
            last = calc(&mut info, &input)[1];
        }
        assert!(last.abs() < 1e-3, "{last}");
    }
}
