//! `W3DRopeDraw` for ChinookCombatDropState's GenericRope drawables. Each rope hangs
//! from its RopeStart bone at the drop's start, in ceil(length / RopeWobbleLen)
//! segments, each with a random wobble axis. A segment is two Line3DClass lines, one
//! opaque at half RopeWidth and a soft one at half opacity. The rope grows with the
//! drop; once the state exits it gets a falling speed and expires five seconds later.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::{LineStyle, Particles, Scene, Shader};
use std::f32::consts::TAU;

/// The draw module this file ports.
#[cfg(test)]
pub const DRAW: &str = "W3DRopeDraw";

/// One rope drawable's `W3DRopeDraw` state.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rope {
    top: [f32; 3],
    length: f32,
    width: f32,
    color: [f32; 3],
    /// RopeWobbleAmplitude and RopeWobbleRate.
    amplitude: f32,
    rate: f32,
    /// Each segment's wobble axis.
    axes: Vec<[f32; 2]>,
    phase: f32,
    z_offset: f32,
    speed: f32,
    max_speed: f32,
    accel: f32,
    /// `setExpirationDate`: the frame the drawable goes.
    expires: Option<u32>,
}
impl Rope {
    /// `initRopeParms` and `buildSegments`.
    fn new(
        top: [f32; 3],
        max_length: f32,
        data: &rgenerals_sim::ai::chinook::Data,
        rng: &mut super::Random,
    ) -> Self {
        let max = max_length.max(1.0);
        let [wobble_len, amplitude, rate] = data.rope_wobble;
        let segments = (max / wobble_len.min(max)).ceil().max(1.0) as usize;
        let axes = (0..segments)
            .map(|_| {
                let axis = rng.real(0.0, TAU);
                [axis.cos(), axis.sin()]
            })
            .collect();
        Rope {
            top,
            length: 0.0,
            width: data.rope_width,
            color: data.rope_color,
            amplitude,
            rate,
            axes,
            phase: 0.0,
            z_offset: 0.0,
            speed: 0.0,
            max_speed: 0.0,
            accel: 0.0,
            expires: None,
        }
    }
    /// `doDrawModule`: the segment end points for this frame, then the wobble phase,
    /// fall offset and speed advance.
    pub fn points(&mut self) -> Vec<[f32; 3]> {
        let deflection = self.phase.sin() * self.amplitude;
        let [x, y, z] = self.top;
        let each = self.length / self.axes.len() as f32;
        let mut points = vec![[x, y, z + self.z_offset]];
        for axis in &self.axes {
            let last = points.last().unwrap()[2];
            points.push([
                x + deflection * axis[0],
                y + deflection * axis[1],
                last - each,
            ]);
        }
        self.phase += self.rate;
        if self.phase > TAU {
            self.phase -= TAU;
        }
        self.z_offset += self.speed;
        self.speed = (self.speed + self.accel).clamp(-self.max_speed, self.max_speed);
        points
    }
}

impl Particles {
    /// One frame of every combat drop rope.
    pub(super) fn rope_frame(&mut self, scene: &Scene) {
        let core = scene.core;
        let now = self.frame;
        let mut live = vec![];
        for o in core.objects() {
            let id = o.actor.id;
            let Some((data, ropes, gravity)) = core.combat_drop_ropes(id) else {
                continue;
            };
            for (i, view) in ropes.iter().enumerate() {
                let key = (id, i);
                live.push(key);
                match self
                    .ropes
                    .iter_mut()
                    .find(|(k, r)| *k == key && r.expires.is_none())
                {
                    // setRopeCurLen after each of the state's updates.
                    Some((_, rope)) => rope.length = view.length,
                    None => {
                        let rope = Rope::new(view.top, view.max_length, data, &mut self.rng);
                        self.ropes.push((key, rope));
                    }
                }
            }
            // ChinookCombatDropState::onExit: a little kick down, falling at gravity
            // up to RopeDropSpeed, gone after LOGICFRAMES_PER_SECOND * 5.
            for (key, rope) in &mut self.ropes {
                if key.0 == id && rope.expires.is_none() && !live.contains(key) {
                    rope.speed = gravity * 30.0;
                    rope.max_speed = data.rope_drop_speed;
                    rope.accel = gravity;
                    rope.expires = Some(now + 30 * 5);
                }
            }
        }
        // A Chinook that is gone left its ropes falling at the stock defaults.
        for (key, rope) in &mut self.ropes {
            if rope.expires.is_none() && !live.contains(key) {
                rope.speed = -30.0;
                rope.max_speed = f32::MAX;
                rope.accel = -1.0;
                rope.expires = Some(now + 30 * 5);
            }
        }
        self.ropes
            .retain(|(_, r)| r.expires.is_none_or(|e| now < e));
        for (_, rope) in &mut self.ropes {
            let points = rope.points();
            for (width, alpha) in [(rope.width * 0.5, 1.0), (rope.width, 0.5)] {
                let style = LineStyle {
                    texture: "vfx-white".into(),
                    shader: Shader::Alpha,
                    width,
                    color: rope.color,
                    alpha,
                    tile: 0.0,
                    offset: [0.0; 2],
                    always: false,
                };
                self.lines.push((style, points.clone()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived W3DRopeDraw: a 25-unit rope with RopeWobbleLen 10 hangs in three
    /// segments from its top, wobbles by sin(phase) * amplitude along each axis, and
    /// falls faster each frame once given a speed.
    #[test]
    fn rope_hangs_in_wobble_segments_and_falls() {
        let data = rgenerals_sim::ai::chinook::Data {
            rope_width: 0.5,
            rope_wobble: [10.0, 0.25, 0.1],
            ..Default::default()
        };
        let mut rng = super::super::Random(7);
        let mut rope = Rope::new([0.0, 0.0, 100.0], 25.0, &data, &mut rng);
        assert_eq!(rope.axes.len(), 3);
        rope.length = 24.0;
        let first = rope.points();
        assert_eq!(first.len(), 4);
        assert_eq!(first[0], [0.0, 0.0, 100.0]);
        assert!((first[3][2] - 76.0).abs() < 1e-4 && first[3][0] == 0.0);
        let second = rope.points();
        let d = (0.1f32).sin() * 0.25;
        let a = rope.axes[0];
        assert!((second[1][0] - d * a[0]).abs() < 1e-6);
        rope.speed = -2.0;
        rope.max_speed = 10.0;
        rope.accel = -1.0;
        rope.points();
        rope.points();
        assert!((rope.z_offset + 5.0).abs() < 1e-6, "{}", rope.z_offset);
    }
}
