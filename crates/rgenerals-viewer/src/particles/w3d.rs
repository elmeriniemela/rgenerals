//! WW3D's own particle emitters: a model whose render object is a W3D_CHUNK_EMITTER
//! prototype (`ParticleEmitterClass`, part_emt.cpp) with its world-space
//! `ParticleBufferClass` (part_buf.cpp), drawn as `PointGroupClass` triangles or
//! quads. The stock users are W3DModelDraw states whose Model is such a file, as
//! WaterSpray's EXHydrant. Presentation only.
use super::*;
use rgenerals_assets::w3d::emitter::{self, EmitterDef, Property, Randomizer};
use std::collections::VecDeque;

/// `TheW3DFrameLengthInMsec`: WW3D's sync time steps 33 ms a drawn frame.
pub const FRAME_MS: u32 = 33;
/// part_buf.cpp MAX_RANDOM_ENTRIES.
const MAX_RANDOM_ENTRIES: usize = 32;

/// `Reset_Colors`/`Reset_Opacity`/`Reset_Size`/`Reset_Frames`: keyframe times in
/// milliseconds clipped at the lifetime, per-millisecond deltas (the last toward the
/// first clipped key, else constant) and the per-slot random table.
#[derive(Debug, Clone)]
struct Keys<const N: usize> {
    times: Vec<u32>,
    values: Vec<[f32; N]>,
    deltas: Vec<[f32; N]>,
    random: Vec<[f32; N]>,
}
impl<const N: usize> Keys<N> {
    fn new(
        p: &Property<[f32; N]>,
        max_age: u32,
        eps: f32,
        entries: usize,
        rng: &mut Random,
    ) -> Self {
        let rand_zero = p.rand.iter().all(|r| r.abs() < eps);
        if rand_zero && p.keys.is_empty() {
            return Keys {
                times: vec![0],
                values: vec![p.start],
                deltas: vec![[0.0; N]],
                random: vec![[0.0; N]],
            };
        }
        let n = (p.keys.iter())
            .take_while(|(t, _)| ((t * 1000.0) as u32) < max_age)
            .count();
        let mut times = vec![0];
        let mut values = vec![p.start];
        for (t, v) in &p.keys[..n] {
            times.push((t * 1000.0) as u32);
            values.push(*v);
        }
        let mut deltas: Vec<[f32; N]> = (0..n)
            .map(|i| {
                let dt = (times[i + 1] - times[i]) as f32;
                std::array::from_fn(|c| (values[i + 1][c] - values[i][c]) / dt)
            })
            .collect();
        deltas.push(match p.keys.get(n) {
            None => [0.0; N],
            Some((t, v)) => {
                let dt = t * 1000.0 - times[n] as f32;
                std::array::from_fn(|c| (v[c] - values[n][c]) / dt)
            }
        });
        let random = if rand_zero {
            vec![[0.0; N]]
        } else {
            (0..entries)
                .map(|_| std::array::from_fn(|c| rng.real(-1.0, 1.0) * p.rand[c]))
                .collect()
        };
        Keys {
            times,
            values,
            deltas,
            random,
        }
    }
    fn at(&self, age: u32, slot: usize) -> [f32; N] {
        let k = self.times.iter().rposition(|t| *t <= age).unwrap_or(0);
        let r = self.random[slot & (self.random.len() - 1)];
        let dt = (age - self.times[k]) as f32;
        std::array::from_fn(|c| self.values[k][c] + self.deltas[k][c] * dt + r[c])
    }
}
fn scalar(p: &Property<f32>, scale: f32) -> Property<[f32; 1]> {
    Property {
        start: [p.start * scale],
        rand: [p.rand * scale],
        keys: p.keys.iter().map(|(t, v)| (*t, [v * scale])).collect(),
    }
}

/// `Reset_Rotations`: rotations per millisecond, their integrated orientation at
/// each key, and the per-slot rotation and orientation spreads.
#[derive(Debug, Clone)]
struct Rotation {
    keys: Keys<1>,
    half: Vec<f32>,
    orientation: Vec<f32>,
    random: Vec<f32>,
    initial: Vec<f32>,
}
impl Rotation {
    fn new(def: &EmitterDef, max_age: u32, entries: usize, rng: &mut Random) -> Option<Self> {
        const EPS: f32 = 2.777_777_8e-4;
        let p = &def.rotation;
        let orient_zero = def.orientation_random.abs() < EPS;
        let rotation_zero = p.rand.abs() < EPS;
        if orient_zero && rotation_zero && p.keys.is_empty() && p.start.abs() < EPS {
            return None;
        }
        // The keys without a spread (it is applied as a rate below).
        let mut keys = Keys::new(
            &Property {
                rand: [0.0],
                ..scalar(p, 0.001)
            },
            max_age,
            EPS,
            1,
            rng,
        );
        if keys.times.len() == 1 && p.keys.is_empty() {
            keys.deltas = vec![[0.0]];
        }
        let half: Vec<f32> = keys.deltas.iter().map(|d| 0.5 * d[0]).collect();
        let mut orientation = vec![0.0];
        for i in 1..keys.times.len() {
            let dt = (keys.times[i] - keys.times[i - 1]) as f32;
            orientation.push(orientation[i - 1] + dt * (keys.values[i - 1][0] + half[i - 1] * dt));
        }
        let mut spread = |zero: bool, scale: f32| {
            if zero {
                vec![0.0]
            } else {
                (0..entries).map(|_| rng.real(-1.0, 1.0) * scale).collect()
            }
        };
        let random = spread(rotation_zero, p.rand * 0.001);
        let initial = spread(orient_zero, def.orientation_random);
        Some(Rotation {
            keys,
            half,
            orientation,
            random,
            initial,
        })
    }
    /// The particle's uint8 orientation.
    fn at(&self, age: u32, slot: usize) -> u8 {
        let k = &self.keys;
        let i = k.times.iter().rposition(|t| *t <= age).unwrap_or(0);
        let dt = (age - k.times[i]) as f32;
        let turns = self.orientation[i]
            + (k.values[i][0] + self.half[i] * dt) * dt
            + self.random[slot & (self.random.len() - 1)] * age as f32
            + self.initial[slot & (self.initial.len() - 1)];
        ((turns * 256.0) as i32 & 0xff) as u8
    }
}

/// An emitter definition converted the way `ParticleEmitterClass`'s constructor
/// and `ParticleBufferClass`'s constructor convert it (rates per millisecond).
pub struct Prepared {
    emit_rate: u32,
    burst: u32,
    max_particles: i32,
    position: Option<Randomizer>,
    velocity_random: Option<Randomizer>,
    velocity: [f32; 3],
    outward: f32,
    inherit: f32,
    accel: [f32; 3],
    max_age: u32,
    max_num: usize,
    color: Keys<3>,
    alpha: Keys<1>,
    size: Keys<1>,
    frame: Keys<1>,
    rotation: Option<Rotation>,
    pub texture: String,
    pub shader: Shader,
    tris: bool,
    frame_log2: u32,
}
impl Prepared {
    pub fn new(def: &EmitterDef, rng: &mut Random) -> Self {
        let burst = def.burst_size.max(1);
        let lifetime = if def.lifetime > 0.0 {
            def.lifetime
        } else {
            1.0
        };
        let max_particles = def.max_emissions as i32;
        let mut max_num = (burst as f32 * def.emission_rate * (lifetime + 1.0)) as i32;
        if max_particles > 0 {
            max_num = max_num.min(max_particles);
        }
        let max_num = max_num.max(2) as usize;
        let max_age = (1000.0 * lifetime) as u32;
        let entries = max_num.next_power_of_two().min(MAX_RANDOM_ENTRIES);
        let s = def.shader;
        // ShaderClass blend functions: SRCBLEND_ONE 1, SRC_ALPHA 2; DSTBLEND_ONE 1,
        // SRC_COLOR 2, ONE_MINUS_SRC_ALPHA 5.
        let shader = match (s.src_blend, s.dest_blend) {
            (1, 1) => Shader::Additive,
            (0, 2) => Shader::Multiply,
            (1, 0) => Shader::AlphaTest,
            _ if s.alpha_test != 0 => Shader::AlphaTest,
            _ => Shader::Alpha,
        };
        Prepared {
            emit_rate: if def.emission_rate > 0.0 {
                (1000.0 / def.emission_rate) as u32
            } else {
                1000
            },
            burst,
            max_particles,
            position: def.creation_volume,
            velocity_random: def.velocity_random.map(|r| scale_randomizer(r, 0.001)),
            velocity: scale(def.velocity, 0.001),
            outward: def.outward_velocity * 0.001,
            inherit: def.velocity_inherit,
            accel: scale(def.acceleration, 1.0e-6),
            max_age,
            max_num,
            color: Keys::new(&def.color, max_age, 0.0038, entries, rng),
            alpha: Keys::new(&scalar(&def.opacity, 1.0), max_age, 0.0038, entries, rng),
            size: Keys::new(&scalar(&def.size, 1.0), max_age, 1.0e-12, entries, rng),
            frame: Keys::new(&scalar(&def.frame, 1.0), max_age, 0.1, entries, rng),
            rotation: Rotation::new(def, max_age, entries, rng),
            texture: def.texture.to_ascii_lowercase(),
            shader,
            tris: def.render_mode == emitter::RENDER_TRIS,
            frame_log2: def.frame_mode,
        }
    }
}
fn scale_randomizer(r: Randomizer, s: f32) -> Randomizer {
    match r {
        Randomizer::SolidBox(e) => Randomizer::SolidBox(scale(e, s)),
        Randomizer::SolidSphere(r) => Randomizer::SolidSphere(r * s),
        Randomizer::HollowSphere(r) => Randomizer::HollowSphere(r * s),
        Randomizer::SolidCylinder { extent, radius } => Randomizer::SolidCylinder {
            extent: extent * s,
            radius: radius * s,
        },
    }
}
/// `Vector3Randomizer::Get_Vector`.
fn sample(r: Option<Randomizer>, rng: &mut Random) -> [f32; 3] {
    let mut unit = || rng.real(-1.0, 1.0);
    match r {
        None => [0.0; 3],
        Some(Randomizer::SolidBox(e)) => [unit() * e[0], unit() * e[1], unit() * e[2]],
        Some(Randomizer::SolidSphere(r)) => loop {
            let v = [unit() * r, unit() * r, unit() * r];
            if dot(v, v) <= r * r {
                break v;
            }
        },
        Some(Randomizer::HollowSphere(r)) => loop {
            let v = [unit(), unit(), unit()];
            let l2 = dot(v, v);
            if l2 <= 1.0 && l2 > 0.0 {
                break scale(v, r / l2.sqrt());
            }
        },
        Some(Randomizer::SolidCylinder { extent, radius }) => {
            let x = unit() * extent;
            loop {
                let (y, z) = (unit() * radius, unit() * radius);
                if y * y + z * z <= radius * radius {
                    break [x, y, z];
                }
            }
        }
    }
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `Build_Quaternion` of a transform's rotation, as (x, y, z, w).
fn quaternion(m: &Matrix) -> [f32; 4] {
    let r = |i: usize, j: usize| m.0[i][j];
    let tr = r(0, 0) + r(1, 1) + r(2, 2);
    if tr > 0.0 {
        let s = (tr + 1.0).sqrt();
        let k = 0.5 / s;
        [
            (r(2, 1) - r(1, 2)) * k,
            (r(0, 2) - r(2, 0)) * k,
            (r(1, 0) - r(0, 1)) * k,
            s * 0.5,
        ]
    } else {
        let i = if r(1, 1) > r(0, 0) { 1 } else { 0 };
        let i = if r(2, 2) > r(i, i) { 2 } else { i };
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        let s = (r(i, i) - r(j, j) - r(k, k) + 1.0).sqrt();
        let h = 0.5 / s;
        let mut q = [0.0; 4];
        q[i] = s * 0.5;
        q[3] = (r(k, j) - r(j, k)) * h;
        q[j] = (r(j, i) + r(i, j)) * h;
        q[k] = (r(k, i) + r(i, k)) * h;
        q
    }
}
/// `Slerp` along the shorter arc.
fn slerp(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let mut cos = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    let mut b = b;
    if cos < 0.0 {
        cos = -cos;
        b = b.map(|v| -v);
    }
    let (sa, sb) = if 1.0 - cos > 1.0e-4 {
        let theta = cos.acos();
        let sin = theta.sin();
        (((1.0 - t) * theta).sin() / sin, (t * theta).sin() / sin)
    } else {
        (1.0 - t, t)
    };
    std::array::from_fn(|i| a[i] * sa + b[i] * sb)
}
/// `Quaternion::Rotate_Vector`.
fn rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let u = [q[0], q[1], q[2]];
    let t = scale(cross(u, v), 2.0);
    add(add(v, scale(t, q[3])), cross(u, t))
}
fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// A queued `NewParticleStruct`.
#[derive(Debug, Clone, Copy)]
struct New {
    stamp: u32,
    position: [f32; 3],
    velocity: [f32; 3],
}
/// A live particle of the circular buffer and the buffer slot it fills (the random
/// tables are indexed by slot).
#[derive(Debug, Clone, Copy)]
pub struct Live {
    stamp: u32,
    pub position: [f32; 3],
    velocity: [f32; 3],
    slot: usize,
}

/// One emitter render object with its particle buffer.
pub struct Instance {
    pub def: Arc<Prepared>,
    transform: Matrix,
    prev_q: [f32; 4],
    prev_orig: [f32; 3],
    emit_remain: u32,
    particles_left: i32,
    complete: bool,
    active: bool,
    first_time: bool,
    /// The buffer joined the scene (`Buffer->Add(Scene)`) and now emits each frame.
    buffer: bool,
    /// The emitter render object is gone (`Emitter_Is_Dead`).
    pub dead: bool,
    queue: VecDeque<New>,
    pub live: VecDeque<Live>,
    new_end: usize,
    last_update: u32,
    /// Its draw module was drawn this frame.
    seen: bool,
}
impl Instance {
    pub fn new(def: Arc<Prepared>, transform: Matrix, sync: u32) -> Self {
        let left = def.max_particles;
        Instance {
            def,
            transform,
            prev_q: [0.0, 0.0, 0.0, 1.0],
            prev_orig: [0.0; 3],
            emit_remain: 0,
            particles_left: left,
            complete: false,
            active: false,
            first_time: true,
            buffer: false,
            dead: false,
            queue: VecDeque::new(),
            live: VecDeque::new(),
            new_end: 0,
            last_update: sync,
            seen: false,
        }
    }
    /// `Start`, from `Update_On_Visibilty` once the scene's visibility check finds
    /// the render object visible.
    fn start(&mut self) {
        self.active = true;
        self.prev_q = quaternion(&self.transform);
        self.prev_orig = self.transform.translation();
        if self.complete {
            self.particles_left = self.def.max_particles;
            self.complete = false;
        }
    }
    /// One drawn frame at `sync` milliseconds: the emitter's and the buffer's
    /// `On_Frame_Update` (emission), the buffer's render (`Update_Kinematic_Particle_State`)
    /// and the scene's visibility check that starts or stops emission.
    pub fn frame(&mut self, transform: Matrix, visible: bool, sync: u32, rng: &mut Random) {
        if !self.dead {
            self.transform = transform;
        }
        if self.buffer && !self.dead {
            self.emit(sync, rng);
        }
        if !self.dead && self.active && !self.complete && self.first_time {
            self.prev_q = quaternion(&self.transform);
            self.prev_orig = self.transform.translation();
            self.first_time = false;
            self.buffer = true;
        }
        self.kinematics(sync);
        if !self.dead {
            if visible && !self.active {
                self.start();
            } else if !visible && self.active {
                self.active = false;
            }
        }
    }
    /// The buffer is complete: its emitter is gone and no particle is left.
    pub fn finished(&self) -> bool {
        self.dead && self.live.is_empty() && self.queue.is_empty()
    }
    /// `ParticleEmitterClass::Emit` and `Create_New_Particles`.
    fn emit(&mut self, sync: u32, rng: &mut Random) {
        let q = quaternion(&self.transform);
        let orig = self.transform.translation();
        if !self.active || self.complete {
            self.prev_q = q;
            self.prev_orig = orig;
            return;
        }
        let d = self.def.clone();
        let rate = d.emit_rate.max(1);
        let mut frametime = FRAME_MS;
        if frametime > 100 * rate {
            let size = d.max_num as u32;
            let bursts = size / gcd(size, d.burst);
            let cycle = rate * bursts;
            frametime = if cycle > 1 { frametime % cycle } else { 1 };
        }
        self.emit_remain += frametime;
        let ft = frametime as f32;
        let mut alpha = 1.0 - self.emit_remain as f32 / ft;
        let d_alpha = rate as f32 / ft;
        let inherited = if d.inherit != 0.0 {
            scale(
                [
                    orig[0] - self.prev_orig[0],
                    orig[1] - self.prev_orig[1],
                    orig[2] - self.prev_orig[2],
                ],
                d.inherit / ft,
            )
        } else {
            [0.0; 3]
        };
        while self.emit_remain > rate {
            self.emit_remain -= rate;
            alpha += d_alpha;
            let quat = slerp(self.prev_q, q, alpha);
            let at = lerp(self.prev_orig, orig, alpha);
            let stamp = sync.wrapping_sub(self.emit_remain);
            let mut burst = d.burst;
            if self.particles_left > 0 {
                if burst as i32 > self.particles_left {
                    burst = self.particles_left as u32;
                    self.particles_left = 0;
                } else {
                    self.particles_left -= burst as i32;
                }
                if self.particles_left <= 0 {
                    self.complete = true;
                }
            }
            for _ in 0..burst {
                // Initialize_Particle.
                let rand_pos = sample(d.position, rng);
                let mut rand_vel = sample(d.velocity_random, rng);
                if d.outward != 0.0 {
                    let l2 = dot(rand_pos, rand_pos);
                    let out = if l2 != 0.0 {
                        scale(rand_pos, d.outward / l2.sqrt())
                    } else {
                        [d.outward, 0.0, 0.0]
                    };
                    rand_vel = add(rand_vel, out);
                }
                rand_vel = add(rand_vel, d.velocity);
                if self.queue.len() == d.max_num {
                    self.queue.pop_front();
                }
                self.queue.push_back(New {
                    stamp,
                    position: add(rotate(quat, rand_pos), at),
                    velocity: add(inherited, rotate(quat, rand_vel)),
                });
            }
            if self.complete {
                break;
            }
        }
        self.prev_q = q;
        self.prev_orig = orig;
    }
    /// `Update_Kinematic_Particle_State`: `Get_New_Particles`, `Kill_Old_Particles`,
    /// then `Update_Non_New_Particles` for the particles already in the buffer.
    fn kinematics(&mut self, sync: u32) {
        let elapsed = sync.wrapping_sub(self.last_update);
        if elapsed == 0 {
            return;
        }
        let d = self.def.clone();
        let mut fresh = vec![];
        while let Some(n) = self.queue.pop_front() {
            let age = sync.wrapping_sub(n.stamp);
            if age >= d.max_age {
                continue;
            }
            let t = age as f32;
            let (position, velocity) = (
                add(
                    n.position,
                    scale(add(n.velocity, scale(d.accel, 0.5 * t)), t),
                ),
                add(n.velocity, scale(d.accel, t)),
            );
            fresh.push(Live {
                stamp: n.stamp,
                position,
                velocity,
                slot: self.new_end,
            });
            self.new_end = (self.new_end + 1) % d.max_num;
        }
        while self
            .live
            .front()
            .is_some_and(|p| sync.wrapping_sub(p.stamp) >= d.max_age)
        {
            self.live.pop_front();
        }
        let t = elapsed as f32;
        let dv = scale(d.accel, t);
        let dp = scale(d.accel, 0.5 * t * t);
        for p in &mut self.live {
            p.position = add(add(p.position, scale(p.velocity, t)), dp);
            p.velocity = add(p.velocity, dv);
        }
        self.live.extend(fresh);
        while self.live.len() > d.max_num {
            self.live.pop_front();
        }
        self.last_update = sync;
    }
}
fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a.max(1) } else { gcd(b, a % b) }
}

/// An emitter draw this frame: (object, draw module), its definition, the
/// object's transform and whether the drawable is shown.
pub(super) type Wanted = ((u32, usize), Arc<EmitterDef>, Matrix, bool);
/// The emitter instances by (object, draw module), and the W3D sync clock.
#[derive(Default)]
pub struct Emitters {
    pub sync: u32,
    pub list: Vec<((u32, usize), Instance)>,
    /// This frame's emitter draws from `model_frame`: key, definition, transform
    /// and whether the drawable is shown.
    pub(super) wanted: Vec<Wanted>,
    prepared: HashMap<String, Arc<Prepared>>,
}
impl Particles {
    /// One frame of every W3D emitter: new draws create their render object, gone
    /// ones release it (its buffer keeps drawing until its particles die).
    pub(super) fn w3d_frame(&mut self, scene: &Scene) {
        let e = &mut self.w3d;
        e.sync += FRAME_MS;
        let wanted = std::mem::take(&mut e.wanted);
        for (key, def, transform, shown) in wanted {
            let visible = shown && seen_by_local(scene, key.0);
            let i = match e.list.iter().position(|(k, x)| *k == key && !x.dead) {
                Some(i) => i,
                None => {
                    let name = def.name.to_ascii_lowercase();
                    let rng = &mut self.rng;
                    let prepared = e
                        .prepared
                        .entry(name)
                        .or_insert_with(|| Arc::new(Prepared::new(&def, rng)))
                        .clone();
                    e.list
                        .push((key, Instance::new(prepared, transform, e.sync)));
                    e.list.len() - 1
                }
            };
            e.list[i].1.frame(transform, visible, e.sync, &mut self.rng);
            e.list[i].1.seen = true;
        }
        for (_, x) in &mut e.list {
            if !x.seen {
                x.dead = true;
                x.frame(IDENTITY, false, e.sync, &mut self.rng);
            }
            x.seen = false;
        }
        e.list.retain(|(_, x)| !x.finished());
    }
}

/// `presentation::visible` for a non-structure drawable: the local player's own,
/// else one not hidden by the fog (`W3DScene`'s visibility check hides it, which
/// stops the emitter). Camera culling is not modelled.
fn seen_by_local(scene: &Scene, id: u32) -> bool {
    let core = scene.core;
    let Some(local) = scene.local.filter(|_| !scene.reveal) else {
        return true;
    };
    core.shroud().is_none()
        || core.object(id).is_none_or(|o| o.actor.player == local)
        || crate::ghost::mobile_status(core, local, id) <= crate::ghost::Status::Partial
}

/// `PointGroupClass` triangles (tri_locs and tri_uvs) or quads per live particle,
/// camera-facing, with the buffer's color, opacity, size, orientation and frame.
pub(super) fn geometry(
    particles: &Particles,
    right: [f32; 3],
    up: [f32; 3],
    view: impl Fn([f32; 3]) -> [f32; 3],
    vertices: &mut Vec<Vertex>,
    batches: &mut Vec<Batch>,
) {
    let sync = particles.w3d.sync;
    for (_, x) in &particles.w3d.list {
        let d = &x.def;
        if x.live.is_empty() || d.texture.is_empty() {
            continue;
        }
        let start = vertices.len() as u32;
        let rows = 1u32 << d.frame_log2;
        let mask = rows * rows - 1;
        let cell = 1.0 / rows as f32;
        for p in &x.live {
            let age = sync.wrapping_sub(p.stamp);
            let rgb = d.color.at(age, p.slot).map(|c| c.clamp(0.0, 1.0));
            let a = d.alpha.at(age, p.slot)[0].clamp(0.0, 1.0);
            let size = d.size.at(age, p.slot)[0].max(0.0);
            let angle = d.rotation.as_ref().map_or(0, |r| r.at(age, p.slot));
            let frame = (d.frame.at(age, p.slot)[0] as i32 & 0xff) as u32 & mask;
            let corner_uv = [(frame % rows) as f32 * cell, (frame / rows) as f32 * cell];
            let q = f32::from(angle) * TAU / 256.0;
            let (sin, cos) = q.sin_cos();
            let c = view(p.position);
            let color = [rgb[0], rgb[1], rgb[2], a];
            let corner = |x: f32, y: f32, uv: [f32; 2]| {
                let (rx, ry) = (x * cos - y * sin, x * sin + y * cos);
                Vertex {
                    position: add(c, add(scale(right, rx * size), scale(up, ry * size))),
                    uv: [corner_uv[0] + uv[0] * cell, corner_uv[1] + uv[1] * cell],
                    color,
                }
            };
            if d.tris {
                vertices.extend([
                    corner(0.0, -2.0, [0.5, 0.0]),
                    corner(-1.732, 1.0, [0.0, 0.866]),
                    corner(1.732, 1.0, [1.0, 0.866]),
                ]);
            } else {
                let q0 = corner(-0.5, 0.5, [0.0, 0.0]);
                let q1 = corner(-0.5, -0.5, [0.0, 1.0]);
                let q2 = corner(0.5, -0.5, [1.0, 1.0]);
                let q3 = corner(0.5, 0.5, [1.0, 0.0]);
                vertices.extend([q0, q1, q2, q2, q3, q0]);
            }
        }
        batches.push(Batch {
            texture: d.texture.clone(),
            shader: d.shader,
            always: false,
            range: start..vertices.len() as u32,
            smudge: false,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spray() -> EmitterDef {
        EmitterDef {
            name: "Spray".into(),
            version: 0x20000,
            texture: "spray.tga".into(),
            lifetime: 1.5,
            emission_rate: 30.303_03,
            max_emissions: 0.0,
            velocity: [0.0, 0.0, 80.0],
            acceleration: [0.0, 0.0, -100.0],
            burst_size: 5,
            creation_volume: Some(Randomizer::SolidBox([0.1; 3])),
            velocity_random: None,
            outward_velocity: 0.0,
            velocity_inherit: 0.0,
            shader: Default::default(),
            render_mode: emitter::RENDER_QUADS,
            frame_mode: 0,
            color: Property {
                start: [0.5, 0.5, 1.0],
                rand: [0.0; 3],
                keys: vec![(1.5, [1.0, 1.0, 1.0])],
            },
            opacity: Property {
                start: 1.0,
                ..Default::default()
            },
            size: Property {
                start: 1.5,
                rand: 0.0,
                keys: vec![(1.5, 1.0)],
            },
            rotation: Default::default(),
            orientation_random: 0.0,
            frame: Default::default(),
            future_start: 0.0,
        }
    }

    /// Source-derived: EmitRate (1000 / rate) ms between bursts; the render object
    /// starts on its first visibility check and the buffer joins the scene the
    /// frame after; particles fly ballistically in milliseconds and die at their
    /// lifetime; the last color and size keys at the lifetime interpolate toward it.
    #[test]
    fn emitter_bursts_fly_and_expire() {
        let mut rng = Random(7);
        let def = Arc::new(Prepared::new(&spray(), &mut rng));
        assert_eq!((def.emit_rate, def.max_num, def.max_age), (33, 378, 1500));
        let mut x = Instance::new(def.clone(), IDENTITY, 0);
        let mut sync = 0;
        let mut counts = vec![];
        for _ in 0..60 {
            sync += FRAME_MS;
            x.frame(IDENTITY, true, sync, &mut rng);
            counts.push(x.live.len());
        }
        // Started on frame 1, buffer from frame 2, first burst on frame 4 (66 > 33).
        assert_eq!(&counts[..5], &[0, 0, 0, 5, 10]);
        // 1.5 s of bursts: 1500 / 33 frames' worth alive at once.
        assert_eq!(counts[59], 45 * 5);
        let top = x.live.iter().map(|p| p.position[2]).fold(0.0, f32::max);
        assert!((30.0..33.0).contains(&top), "{top}");
        let age = 750;
        let c = def.color.at(age, 0);
        assert!((c[0] - 0.75).abs() < 1e-3 && (def.size.at(age, 0)[0] - 1.25).abs() < 1e-3);
        // Released: no new bursts, the airborne particles finish their flight.
        x.dead = true;
        let mut frames = 0;
        while !x.finished() {
            sync += FRAME_MS;
            x.frame(IDENTITY, true, sync, &mut rng);
            frames += 1;
        }
        assert_eq!(frames, 45);
    }

    /// Source-derived: hidden (culled or fogged) render objects stop emitting until
    /// shown again; MaxEmissions completes the emitter.
    #[test]
    fn hidden_and_counted_emitters_stop() {
        let mut rng = Random(3);
        let mut def = spray();
        def.max_emissions = 12.0;
        let def = Arc::new(Prepared::new(&def, &mut rng));
        let mut x = Instance::new(def, IDENTITY, 0);
        let mut sync = 0;
        for _ in 0..20 {
            sync += FRAME_MS;
            x.frame(IDENTITY, true, sync, &mut rng);
        }
        assert!(x.complete);
        assert_eq!(x.live.len(), 12, "5, 5, then the last 2");
        let mut x = Instance::new(Arc::new(Prepared::new(&spray(), &mut rng)), IDENTITY, 0);
        for _ in 0..10 {
            sync += FRAME_MS;
            x.frame(IDENTITY, false, sync, &mut rng);
        }
        assert!(x.live.is_empty());
    }
}

#[cfg(test)]
mod stock {
    use super::*;
    use rgenerals_assets::data::Catalog;

    /// Local integration: a crushed fire hydrant's WaterSpray (W3DModelDraw Model
    /// EXHydrant, an emitter file) sprays EXHydrant.tga quads for its five-second
    /// lifetime; once it is gone the last drops finish their flight.
    #[test]
    fn stock_water_spray_emits_while_it_lives() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 300,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{
                "id": 1, "player": 1, "unit": "WaterSpray", "position": [500.0, 500.0, 0.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            }],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        }))
        .unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(Library::load(&catalog, &prepared.templates, vfs));
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        crate::particles::tests::bind_models(&mut player, vfs);
        let p = player.particles.as_ref().unwrap();
        assert_eq!(p.emitter_textures(), ["exhydrant.tga"]);
        let mut live = vec![];
        for _ in 0..240 {
            player.single_step();
            let p = player.particles.as_ref().unwrap();
            live.push((
                player.world.core().object(1).is_some(),
                p.w3d.list.iter().map(|(_, x)| x.live.len()).sum::<usize>(),
            ));
        }
        let peak = live.iter().map(|l| l.1).max().unwrap();
        assert_eq!(peak, 45 * 5, "a burst of five every 33 ms for 1.5 s");
        let gone = live
            .iter()
            .position(|l| !l.0)
            .expect("LifetimeUpdate ends it");
        assert!((148..=152).contains(&gone), "{gone}");
        assert!(live[gone + 20].1 > 0 && live[gone + 50].1 == 0, "{live:?}");
        let p = player.particles.as_ref().unwrap();
        assert!(p.w3d.list.is_empty());
    }
}
