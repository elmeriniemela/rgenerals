//! FXList Tracer and ViewShake nuggets; W3DTracerDraw and W3DView::shake.
use super::*;

/// The FXList nuggets and draw module this file ports.
pub const TRACER: &str = "Tracer";
pub const VIEW_SHAKE: &str = "ViewShake";
#[cfg(test)]
pub const DRAW: &str = "W3DTracerDraw";

fn real(fields: &[Entry], name: &str, default: f32) -> f32 {
    last(fields, name)
        .and_then(|v| reals(v).first().copied())
        .unwrap_or(default)
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Data {
    speed: f32,
    decay: f32,
    length: f32,
    width: f32,
    color: [f32; 3],
    probability: f32,
}
impl Data {
    pub fn parse(entries: &[Entry]) -> Vec<Self> {
        entries
            .iter()
            .filter(|e| e.token == TRACER)
            .filter_map(|e| {
                let Value::Block { fields, .. } = &e.value else {
                    return None;
                };
                let color = last(fields, "Color").map(reals).unwrap_or_default();
                Some(Self {
                    speed: real(fields, "Speed", 0.0),
                    decay: real(fields, "DecayAt", 1.0),
                    length: real(fields, "Length", 10.0),
                    width: real(fields, "Width", 1.0),
                    probability: real(fields, "Probability", 1.0),
                    color: std::array::from_fn(|i| color.get(i).copied().unwrap_or(255.0) / 255.0),
                })
            })
            .collect()
    }
}
pub fn shakes(entries: &[Entry]) -> Vec<usize> {
    entries
        .iter()
        .filter(|e| e.token == VIEW_SHAKE)
        .filter_map(|e| {
            let Value::Block { fields, .. } = &e.value else {
                return None;
            };
            let name = last(fields, "Type").and_then(text).unwrap_or("NORMAL");
            [
                "SUBTLE",
                "NORMAL",
                "STRONG",
                "SEVERE",
                "CINE_EXTREME",
                "CINE_INSANE",
            ]
            .iter()
            .position(|s| name.eq_ignore_ascii_case(s))
        })
        .collect()
}
#[derive(Debug)]
pub struct ShakeData {
    intensity: [f32; 6],
    range: f32,
    maximum: f32,
}
impl Default for ShakeData {
    fn default() -> Self {
        Self {
            intensity: [0.5, 1.0, 2.5, 5.0, 8.0, 12.0],
            range: 150.0,
            maximum: 10.0,
        }
    }
}
impl ShakeData {
    pub fn parse(catalog: &Catalog) -> Self {
        let mut out = Self::default();
        for b in catalog.of_kind("GameData") {
            for (i, n) in [
                "ShakeSubtleIntensity",
                "ShakeNormalIntensity",
                "ShakeStrongIntensity",
                "ShakeSevereIntensity",
                "ShakeCineExtremeIntensity",
                "ShakeCineInsaneIntensity",
            ]
            .iter()
            .enumerate()
            {
                out.intensity[i] = real(&b.fields, n, out.intensity[i]);
            }
            out.range = real(&b.fields, "MaxShakeRange", out.range);
            out.maximum = real(&b.fields, "MaxShakeIntensity", out.maximum);
        }
        out
    }
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Tracer {
    at: [f32; 3],
    dir: [f32; 3],
    speed: f32,
    birth: u32,
    pub death: u32,
    data: Data,
}
impl Particles {
    pub(super) fn tracers(&mut self, name: &str, at: [f32; 3], to: [f32; 3], speed: f32) {
        let lib = self.lib.clone();
        for data in lib.traces.get(name).into_iter().flatten() {
            if data.probability <= self.rng.real(0.0, 1.0) {
                continue;
            }
            let dir = add(to, scale(at, -1.0));
            let distance = (dir.iter().map(|v| v * v).sum::<f32>()).sqrt() - data.length;
            let speed = if data.speed == 0.0 { speed } else { data.speed };
            if speed <= 0.0 {
                continue;
            }
            let frames = if distance >= 0.0 {
                distance / speed
            } else {
                1.0
            };
            let life = (frames * data.decay).ceil().max(1.0) as u32;
            self.traces.push(Tracer {
                at,
                dir: normalize(dir),
                speed,
                birth: self.frame,
                death: self.frame + life,
                data: data.clone(),
            });
        }
    }
    pub fn camera_shake(&mut self, camera: &mut crate::terrain::Camera) {
        let view = camera.target();
        let data = &self.lib.shake;
        for (at, kind) in self.shakes.drain(..) {
            let distance = (at[0] - view[0]).hypot(at[1] - view[2]);
            // The source picks a new direction even when the epicenter is out of range.
            let angle = self.rng.real(0.0, TAU);
            camera.shake_direction = [angle.cos(), angle.sin()];
            if distance <= data.range && data.range > 0.0 {
                camera.shake_intensity += data.intensity[kind] * (1.0 - distance / data.range);
                if camera.shake_intensity > data.maximum {
                    camera.shake_intensity = 3.0;
                }
            }
        }
    }
}
/// Camera-facing line geometry, shared by tracers and laser beams.
#[allow(clippy::too_many_arguments)]
pub(super) fn ribbon(
    points: [[f32; 3]; 2],
    width: f32,
    color: [f32; 4],
    texture: &str,
    uv: [f32; 2],
    eye: [f32; 3],
    lift: f32,
    vertices: &mut Vec<Vertex>,
    batches: &mut Vec<Batch>,
) {
    let a = [points[0][0], points[0][2] + lift, points[0][1]];
    let b = [points[1][0], points[1][2] + lift, points[1][1]];
    let side = scale(
        normalize(cross(add(b, scale(a, -1.0)), add(eye, scale(a, -1.0)))),
        width / 2.0,
    );
    let v = |p, u, t| Vertex {
        position: p,
        uv: [u, t],
        color,
    };
    let start = vertices.len() as u32;
    let (a0, a1, b0, b1) = (
        v(add(a, side), 0.0, uv[0]),
        v(add(a, scale(side, -1.0)), 1.0, uv[0]),
        v(add(b, side), 0.0, uv[1]),
        v(add(b, scale(side, -1.0)), 1.0, uv[1]),
    );
    vertices.extend([a0, a1, b1, a0, b1, b0]);
    batches.push(Batch {
        texture: texture.to_owned(),
        shader: Shader::Additive,
        always: false,
        range: start..vertices.len() as u32,
        smudge: false,
    });
}
pub(super) fn geometry(
    p: &Particles,
    eye: [f32; 3],
    lift: f32,
    v: &mut Vec<Vertex>,
    b: &mut Vec<Batch>,
) {
    for t in &p.traces {
        let age = (p.frame - t.birth + 1) as f32;
        let a = add(t.at, scale(t.dir, t.speed * age));
        let opacity = 1.0 - age / (t.death - t.birth) as f32;
        let opacity = opacity.max(0.0);
        ribbon(
            [a, add(a, scale(t.dir, t.data.length))],
            t.data.width,
            [
                t.data.color[0] * opacity,
                t.data.color[1] * opacity,
                t.data.color[2] * opacity,
                opacity,
            ],
            "vfx-white",
            [0.0, 1.0],
            eye,
            lift,
            v,
            b,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived W3DTracerDraw: the first segment is already one speed
    /// step forward; length extends toward the target and additive RGB fades.
    #[test]
    fn tracer_advances_and_fades_in_additive_geometry() {
        let mut lib = Library::default();
        lib.traces.insert(
            "gun".into(),
            vec![Data {
                speed: 10.0,
                decay: 1.0,
                length: 10.0,
                width: 2.0,
                color: [1.0, 0.5, 0.25],
                probability: 1.0,
            }],
        );
        let mut p = Particles::new(Arc::new(lib));
        p.tracers("gun", [0.0; 3], [100.0, 0.0, 0.0], 1.0);
        assert_eq!(p.traces[0].death, 9);
        let mut v = vec![];
        let mut b = vec![];
        geometry(&p, [0.0, 100.0, 0.0], 0.0, &mut v, &mut b);
        assert_eq!(v[0].position[0], 10.0);
        assert_eq!(v[2].position[0], 20.0);
        assert_eq!(b[0].shader, Shader::Additive);
        let first = v[0].color[0];
        p.frame = 4;
        v.clear();
        b.clear();
        geometry(&p, [0.0, 100.0, 0.0], 0.0, &mut v, &mut b);
        assert_eq!(v[0].position[0], 50.0);
        assert_eq!(v[2].position[0], 60.0);
        assert!(v[0].color[0] < first);
        assert_eq!(v[0].color[1], v[0].color[0] * 0.5);
        p.frame = 8;
        v.clear();
        b.clear();
        geometry(&p, [0.0, 100.0, 0.0], 0.0, &mut v, &mut b);
        assert_eq!(v[0].color, [0.0; 4]);
    }
}
