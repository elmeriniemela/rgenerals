//! Map trees and bushes: `W3DTreeDraw` and `W3DTreeBuffer` (addTree, addTreeType,
//! doLighting, loadTreesInVertexAndIndexBuffers, updateSway, Trees.nvv's sway, and
//! unitMoved's push-aside and toppling).
use rgenerals_assets::data::{Catalog, Value};
use rgenerals_assets::map::objects::Light;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::Arc;

/// The draw module this file ports.
pub const DRAW: &str = "W3DTreeDraw";

/// `MAX_TREES`, `MAX_TREE_VERTEX` and `MAX_TREE_INDEX` (one buffer, `MAX_BUFFERS`).
const MAX_TREES: usize = 4000;
pub const MAX_VERTICES: usize = 30000;
pub const MAX_INDICES: usize = 60000;
/// `MAX_SWAY_TYPES` and `NUM_SWAY_ENTRIES`.
pub const SWAY_TYPES: usize = 10;
const SWAY_ENTRIES: usize = 100;
/// Sway constants for the shader: type 0 holds no sway (`c8`), then types 1..=10.
pub type SwayUniform = [[f32; 4]; SWAY_TYPES + 1];

/// `W3DTreeDrawModuleData` (its constructor's defaults).
#[derive(Debug, Clone, PartialEq)]
pub struct TreeDraw {
    pub model: String,
    pub texture: String,
    pub move_outward: u32,
    pub move_inward: u32,
    pub outward_distance: f32,
    pub darkening: f32,
    pub topple_fx: Option<String>,
    pub bounce_fx: Option<String>,
    pub kill_when_toppled: bool,
    pub topple: bool,
    pub initial_velocity: f32,
    pub initial_accel: f32,
    pub bounce_velocity: f32,
    pub minimum_speed: f32,
    pub sink_distance: f32,
    pub sink_frames: u32,
    pub shadow: bool,
}
impl TreeDraw {
    fn parse(fields: &[rgenerals_assets::data::Entry]) -> Self {
        let mut d = TreeDraw {
            model: String::new(),
            texture: String::new(),
            move_outward: 1,
            move_inward: 1,
            outward_distance: 1.0,
            darkening: 0.0,
            topple_fx: None,
            bounce_fx: None,
            kill_when_toppled: true,
            topple: false,
            initial_velocity: 0.2,
            initial_accel: 0.01,
            bounce_velocity: 0.3,
            minimum_speed: 0.5,
            sink_distance: 20.0,
            sink_frames: 10 * 30,
            shadow: false,
        };
        for e in fields {
            let text = || match &e.value {
                Value::Str(s) => s.clone(),
                v => crate::particles::tokens(v)
                    .first()
                    .cloned()
                    .unwrap_or_default(),
            };
            let real = || {
                crate::particles::reals(&e.value)
                    .first()
                    .copied()
                    .unwrap_or(0.0)
            };
            let flag = || match &e.value {
                Value::Bool(b) => *b,
                v => text().eq_ignore_ascii_case("yes") || matches!(v, Value::Int(1)),
            };
            let fx = || Some(text()).filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("None"));
            match e.token.as_str() {
                "ModelName" => d.model = text(),
                "TextureName" => d.texture = text(),
                "MoveOutwardTime" => d.move_outward = real() as u32,
                "MoveInwardTime" => d.move_inward = real() as u32,
                "MoveOutwardDistanceFactor" => d.outward_distance = real(),
                "DarkeningFactor" => d.darkening = real(),
                "ToppleFX" => d.topple_fx = fx(),
                "BounceFX" => d.bounce_fx = fx(),
                "KillWhenFinishedToppling" => d.kill_when_toppled = flag(),
                "DoTopple" => d.topple = flag(),
                "InitialVelocityPercent" => d.initial_velocity = real(),
                "InitialAccelPercent" => d.initial_accel = real(),
                "BounceVelocityPercent" => d.bounce_velocity = real(),
                "MinimumToppleSpeed" => d.minimum_speed = real(),
                "SinkDistance" => d.sink_distance = real(),
                "SinkTime" => d.sink_frames = real() as u32,
                "DoShadow" => d.shadow = flag(),
                _ => {}
            }
        }
        d
    }
    /// addTree's area-partition test: trees that can be pushed or toppled.
    fn reacts(&self) -> bool {
        self.move_outward > 2 || self.topple
    }
}

pub use rgenerals_sim::scripts::Breeze;

/// `updateSway`'s table and per-type step and factor.
#[derive(Debug, Clone, PartialEq)]
pub struct Sway {
    offsets: Vec<[f32; 3]>,
    step: [f32; SWAY_TYPES],
    factor: [f32; SWAY_TYPES],
}
impl Sway {
    fn new(info: &Breeze, rng: &mut crate::particles::Random) -> Self {
        let (dx, dy) = (info.direction.sin(), info.direction.cos());
        let offsets = (0..SWAY_ENTRIES)
            .map(|i| {
                let f = (i as f32 * 2.0 * PI / (SWAY_ENTRIES as f32 + 1.0)).cos();
                let angle = info.lean + info.intensity * f;
                [dx * angle.sin(), dy * angle.sin(), angle.cos() - 1.0]
            })
            .collect();
        let delta = info.randomness * 0.5;
        let mut step = [0.0; SWAY_TYPES];
        let mut factor = [0.0; SWAY_TYPES];
        for i in 0..SWAY_TYPES {
            step[i] = (SWAY_ENTRIES as f32 / info.period as f32
                * rng.real(1.0 - delta, 1.0 + delta))
            .max(0.0);
            factor[i] = rng.real(1.0 - delta, 1.0 + delta);
        }
        Sway {
            offsets,
            step,
            factor,
        }
    }
    /// drawTrees after `frames` unpaused frames: each type's offset advances by its
    /// step and wraps by NUM_SWAY_ENTRIES - 1, then lerps the table.
    pub fn uniform(&self, frames: u32) -> SwayUniform {
        let mut out = [[0.0; 4]; SWAY_TYPES + 1];
        let span = (SWAY_ENTRIES - 1) as f32;
        for i in 0..SWAY_TYPES {
            let offset = (f64::from(frames) * f64::from(self.step[i]) % f64::from(span)) as f32;
            let lo = offset.floor() as usize;
            if lo + 1 < SWAY_ENTRIES {
                let f2 = offset - lo as f32;
                let (a, b) = (self.offsets[lo], self.offsets[lo + 1]);
                let s = [0, 1, 2].map(|k| ((1.0 - f2) * a[k] + f2 * b[k]) * self.factor[i]);
                out[i + 1] = [s[0], s[1], s[2], 0.0];
            }
        }
        out
    }
}

/// One tree vertex: viewer-space position (game x, z, y), lit color, UV, then the
/// sway type, the darkening scale and the tree base height (Trees.nvv's v1).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub uv: [f32; 2],
    pub sway: [f32; 3],
}
pub const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3];

/// A tree type's mesh (`addTreeType`: the HLOD's first sub-object in its own space,
/// with its bone's translation as `offset` and its vertex material's emissive).
#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[u8; 4]>,
    pub triangles: Vec<[u32; 3]>,
    pub emissive: [f32; 3],
    /// m_offset: the sub-object's bone translation (its rotation is dropped).
    pub offset: [f32; 3],
    /// addTreeType's m_shadowSize: the model box's X plus Y extents.
    pub shadow_size: f32,
}

/// `W3DTreeBuffer::doLighting`: the first light's ambient plus emissive, each light's
/// clamped N.L diffuse, clamped, then times the vertex color.
pub fn light(
    normal: [f32; 3],
    lights: &[Light; 3],
    emissive: [f32; 3],
    color: [u8; 4],
) -> [f32; 3] {
    let mut s = [0, 1, 2].map(|k| lights[0].ambient[k] + emissive[k]);
    for l in lights {
        let p = l.light_pos;
        let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        let shade = if len > 0.0 {
            (-(p[0] * normal[0] + p[1] * normal[1] + p[2] * normal[2]) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        for (c, d) in s.iter_mut().zip(l.diffuse) {
            *c += shade * d;
        }
    }
    let c = [color[0], color[1], color[2]];
    [0, 1, 2].map(|k| s[k].clamp(0.0, 1.0) * f32::from(c[k]) / 255.0)
}

/// A loaded tree type: its mesh and TextureName image.
pub type TypeData = (Mesh, Option<rgenerals_assets::texture::Image>);

/// `W3DToppleState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Topple {
    Upright,
    Falling,
    Fogged,
    Down,
}

/// `TREE_RADIUS_APPROX` and the bounce limit (a little under 90 degrees).
const TREE_RADIUS: f32 = 7.0;
const ANGULAR_LIMIT: f32 = PI / 2.0 - PI / 64.0;

/// One `TTree`, with its push-aside and topple state.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tree {
    pub kind: usize,
    pub location: [f32; 3],
    pub angle: f32,
    pub scale: f32,
    pub sway: u32,
    pub deleted: bool,
    pub push: f32,
    push_delta: f32,
    push_cos: f32,
    push_sin: f32,
    push_source: Option<u32>,
    last_frame: u32,
    pub state: Topple,
    direction: [f32; 2],
    accumulation: f32,
    velocity: f32,
    acceleration: f32,
    /// `m_mtx`'s rotation rows; its translation is the location.
    rotation: [[f32; 3]; 3],
    sink_left: u32,
}
impl Tree {
    fn new(kind: usize, location: [f32; 3], angle: f32, scale: f32) -> Self {
        Tree {
            kind,
            location,
            angle,
            scale,
            sway: 0,
            deleted: false,
            push: 0.0,
            push_delta: 0.0,
            push_cos: 1.0,
            push_sin: 1.0,
            push_source: None,
            last_frame: 0,
            state: Topple::Upright,
            direction: [0.0; 2],
            accumulation: 0.0,
            velocity: 0.0,
            acceleration: 0.0,
            rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            sink_left: 0,
        }
    }
    /// `In_Place_Pre_Rotate_X` then `In_Place_Pre_Rotate_Y` toward the topple direction.
    fn fall(&mut self, theta: f32) {
        let [r0, r1, r2] = self.rotation;
        let (s, c) = (-theta * self.direction[1]).sin_cos();
        let (r1, r2) = (
            [0, 1, 2].map(|j| c * r1[j] - s * r2[j]),
            [0, 1, 2].map(|j| s * r1[j] + c * r2[j]),
        );
        let (s, c) = (theta * self.direction[0]).sin_cos();
        let (r0, r2) = (
            [0, 1, 2].map(|j| c * r0[j] + s * r2[j]),
            [0, 1, 2].map(|j| -s * r0[j] + c * r2[j]),
        );
        self.rotation = [r0, r1, r2];
    }
    fn transform(&self, v: [f32; 3]) -> [f32; 3] {
        let r = &self.rotation;
        [0, 1, 2].map(|i| r[i][0] * v[0] + r[i][1] * v[1] + r[i][2] * v[2] + self.location[i])
    }
}

/// Every type's draw data and texture, the placed trees and their state, and the sway.
#[derive(Debug, Clone, Default)]
pub struct Forest {
    /// Per type: its draw data, mesh and texture.
    pub types: Arc<Vec<(TreeDraw, Mesh, Option<rgenerals_assets::texture::Image>)>>,
    pub trees: Vec<Tree>,
    pub sway: Option<Sway>,
    /// The logic frame the sway table last restarted from zero.
    pub sway_start: u32,
    /// The breeze version the sway table follows.
    sway_version: u32,
    /// GameClientRandomValue's state for updateSway.
    rng: u64,
    /// The map's object lights for doLighting.
    pub lights: [Light; 3],
    /// Changes whenever the tree geometry must reload.
    pub revision: u32,
    initial: Arc<Vec<Tree>>,
    /// Object::m_iPos of each infantry and vehicle seen.
    positions: HashMap<u32, [i32; 2]>,
}
impl Forest {
    /// `GameLogic::startNewGame`'s map objects with a W3DTreeDraw, in map order:
    /// OPTIMIZED_TREE ones only get a client drawable, others an object, and either
    /// reaches `W3DTreeDraw::reactToTransformChange` at the map location raised to the
    /// ground with its normalized angle (the origin is skipped). Then `addTree` (the
    /// template's asset Scale; instance fuzziness is not applied at load), `addTreeType`
    /// per new model and texture pair, and `updateSway` with the default breeze (a later
    /// SET_TREE_SWAY reruns it from `step`). Road
    /// and bridge pieces are not objects.
    pub fn load(
        catalog: &Catalog,
        (objects, props): (
            &[rgenerals_assets::map::objects::MapObject],
            rgenerals_scenario::map_objects::MapProps,
        ),
        ground: &dyn Fn(f32, f32) -> f32,
        lights: [Light; 3],
        mesh: &mut dyn FnMut(&TreeDraw) -> Option<TypeData>,
    ) -> Self {
        let mut forest = Forest {
            lights,
            ..Default::default()
        };
        let mut types = vec![];
        let Ok(things) = rgenerals_assets::data::Things::build(catalog) else {
            return forest;
        };
        let mut rng = crate::particles::Random(0x7EE5_5EED_D06B_00D5);
        let mut kinds: HashMap<(String, String), usize> = HashMap::new();
        for o in objects
            .iter()
            .filter(|o| o.flags & (0x2 | 0x4 | 0x10 | 0x20) == 0)
        {
            let Some(thing) = things.get(&o.name) else {
                continue;
            };
            if props.skips(thing.is_kind_of("SHRUBBERY")) {
                continue;
            }
            let Some(module) = thing.draws.iter().find(|d| d.module.name == DRAW) else {
                continue;
            };
            let draw = TreeDraw::parse(&module.module.fields);
            let at = [
                o.position[0],
                o.position[1],
                o.position[2] + ground(o.position[0], o.position[1]),
            ];
            if (at[0] == 0.0 && at[1] == 0.0) || forest.trees.len() >= MAX_TREES {
                continue;
            }
            let key = (
                draw.model.to_ascii_lowercase(),
                draw.texture.to_ascii_lowercase(),
            );
            let kind = match kinds.get(&key) {
                Some(&k) => k,
                None => {
                    let Some((m, texture)) = mesh(&draw) else {
                        continue;
                    };
                    types.push((draw, m, texture));
                    kinds.insert(key, types.len() - 1);
                    types.len() - 1
                }
            };
            let scale = thing
                .fields
                .iter()
                .find(|(k, _)| k == "Scale")
                .and_then(|(_, v)| crate::particles::reals(v).first().copied())
                .unwrap_or(1.0);
            forest.trees.push(Tree::new(kind, at, o.angle, scale));
        }
        // updateSway: every tree gets 1 + GameClientRandomValue(0, MAX_SWAY_TYPES - 1).
        for t in &mut forest.trees {
            t.sway = 1 + rng.int(0, SWAY_TYPES as i32 - 1) as u32;
        }
        forest.sway = Some(Sway::new(&Breeze::default(), &mut rng));
        forest.rng = rng.0;
        forest.types = Arc::new(types);
        forest.initial = Arc::new(forest.trees.clone());
        forest
    }
    /// `W3DTreeBuffer::xfer` on load: the saved trees with their topple and sink state
    /// (`addTree` starts each one's push-aside afresh).
    pub fn load_trees(&mut self, trees: Vec<Tree>) {
        self.trees = trees
            .into_iter()
            .filter(|t| t.kind < self.types.len())
            .map(|t| {
                let fresh = Tree::new(t.kind, t.location, t.angle, t.scale);
                Tree {
                    push: fresh.push,
                    push_delta: fresh.push_delta,
                    push_cos: fresh.push_cos,
                    push_sin: fresh.push_sin,
                    push_source: None,
                    ..t
                }
            })
            .collect();
        self.revision = self.revision.wrapping_add(1);
    }
    /// A restarted game's untouched trees.
    pub fn reset(&mut self) {
        self.trees = (*self.initial).clone();
        self.positions.clear();
        self.revision = self.revision.wrapping_add(1);
    }
    /// removeTreesForConstruction's cylinder includes trees that cannot topple.
    pub fn clear(&mut self, notice: &rgenerals_sim::objects::Notice) {
        let mut changed = false;
        for t in &mut self.trees {
            if !t.deleted && crate::prop::clears(notice, t.location, 7.0) {
                t.deleted = true;
                changed = true;
            }
        }
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
    }
    /// One logic frame: `notifyTerrainObjectMoved` for each infantry or vehicle whose
    /// integer position changed (`setTriggerAreaFlagsForChangeInPosition`), then
    /// drawTrees' topple, sink and push-aside updates (logic frames stand in for render
    /// frames). Returns the FX lists to play (doFXPos).
    pub fn step(
        &mut self,
        core: &rgenerals_sim::objects::World,
        local: Option<u32>,
    ) -> Vec<(String, [f32; 3])> {
        let mut fx = vec![];
        let frame = core.tick();
        // drawTrees: a new SET_TREE_SWAY breeze reruns updateSway, which rolls every
        // tree's sway type again and restarts each type's table offset at zero.
        let breeze = core.breeze();
        if breeze.version != self.sway_version && self.sway.is_some() {
            let mut rng = crate::particles::Random(self.rng);
            for t in &mut self.trees {
                t.sway = 1 + rng.int(0, SWAY_TYPES as i32 - 1) as u32;
            }
            self.sway = Some(Sway::new(&breeze, &mut rng));
            self.rng = rng.0;
            self.sway_version = breeze.version;
            self.sway_start = frame;
            self.revision = self.revision.wrapping_add(1);
        }
        let before = self.trees.clone();
        let mut moved = vec![];
        for o in core.objects() {
            let t = &core.templates()[o.template];
            if ["PROJECTILE", "INERT", "IMMOBILE"]
                .iter()
                .any(|k| t.is_kind_of(k))
                || !(t.is_kind_of("INFANTRY") || t.is_kind_of("VEHICLE"))
            {
                continue;
            }
            let at = [o.position[0] as i32, o.position[1] as i32];
            if self
                .positions
                .insert(o.actor.id, at)
                .is_some_and(|p| p != at)
            {
                moved.push(o.actor.id);
            }
        }
        for id in moved {
            self.unit_moved(core, id, frame, &mut fx);
        }
        let fogged = |at: [f32; 2]| {
            local.is_some_and(|p| {
                core.shroud_status(p, at) == Some(rgenerals_sim::shroud::Status::Fogged)
            })
        };
        for i in 0..self.trees.len() {
            self.update(i, &fogged, &mut fx);
        }
        if self.trees != before {
            self.revision = self.revision.wrapping_add(1);
        }
        fx
    }
    /// `W3DTreeBuffer::unitMoved`: trees within the unit's radius plus TREE_RADIUS_APPROX
    /// (in 3D) topple away from a crusher (CrusherLevel > 1) when DoTopple, else get
    /// pushed aside.
    fn unit_moved(
        &mut self,
        core: &rgenerals_sim::objects::World,
        id: u32,
        frame: u32,
        fx: &mut Vec<(String, [f32; 3])>,
    ) {
        let (Some(o), Some(e)) = (core.object(id), core.partition().and_then(|p| p.entry(id)))
        else {
            return;
        };
        let g = e.geometry;
        let mut radius = g.major;
        if g.shape == rgenerals_sim::partition::Shape::Box && radius > g.minor {
            radius = g.minor;
        }
        radius += TREE_RADIUS;
        let pos = o.position;
        let crusher = core.templates()[o.template].crusher_level > 1;
        let (sin, cos) = e.angle.sin_cos();
        let types = self.types.clone();
        for i in 0..self.trees.len() {
            let t = &self.trees[i];
            let draw = &types[t.kind].0;
            if t.deleted || !draw.reacts() {
                continue;
            }
            let d = [0, 1, 2].map(|k| t.location[k] - pos[k]);
            if radius * radius <= d[0] * d[0] + d[1] * d[1] + d[2] * d[2] {
                continue;
            }
            if crusher && draw.topple {
                self.topple(i, [d[0], d[1]], 0.0, fx);
            } else if draw.move_outward > 1 {
                self.push_aside(i, pos, [cos, sin], id, frame);
            }
        }
    }
    /// `pushAsideTree`.
    fn push_aside(
        &mut self,
        i: usize,
        pusher: [f32; 3],
        direction: [f32; 2],
        source: u32,
        frame: u32,
    ) {
        let frames = self.types[self.trees[i].kind].0.move_outward;
        let t = &mut self.trees[i];
        let last = t.last_frame;
        t.last_frame = frame;
        if t.push_source == Some(source) && t.last_frame.wrapping_sub(last) < 3 {
            return;
        }
        if t.push != 0.0 {
            return;
        }
        t.push_source = Some(source);
        let d = [t.location[0] - pusher[0], t.location[1] - pusher[1]];
        if direction[0] * d[1] - direction[1] * d[0] > 0.0 {
            t.push_cos = -direction[1];
            t.push_sin = direction[0];
        } else {
            t.push_cos = direction[1];
            t.push_sin = -direction[0];
        }
        t.push_delta = 1.0 / frames as f32;
    }
    /// `applyTopplingForce`.
    fn topple(
        &mut self,
        i: usize,
        direction: [f32; 2],
        speed: f32,
        fx: &mut Vec<(String, [f32; 3])>,
    ) {
        let draw = &self.types[self.trees[i].kind].0;
        let t = &mut self.trees[i];
        if t.state != Topple::Upright {
            return;
        }
        let speed = speed.max(draw.minimum_speed);
        let len = direction[0].hypot(direction[1]);
        t.direction = if len > 0.0 {
            [direction[0] / len, direction[1] / len]
        } else {
            direction
        };
        t.accumulation = 0.0;
        t.velocity = speed * draw.initial_velocity;
        t.acceleration = speed * draw.initial_accel;
        t.state = Topple::Falling;
        t.rotation = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        if let Some(name) = &draw.topple_fx {
            fx.push((name.clone(), t.location));
        }
    }
    /// drawTrees' per-frame step for one tree.
    fn update(
        &mut self,
        i: usize,
        fogged: &dyn Fn([f32; 2]) -> bool,
        fx: &mut Vec<(String, [f32; 3])>,
    ) {
        let draw = self.types[self.trees[i].kind].0.clone();
        let t = &mut self.trees[i];
        if t.deleted {
            return;
        }
        match t.state {
            Topple::Falling | Topple::Fogged => {
                // updateTopplingTree: fogged trees wait, then land in one step.
                if fogged([t.location[0], t.location[1]]) {
                    t.state = Topple::Fogged;
                    return;
                }
                if t.state == Topple::Fogged {
                    t.velocity = 0.0;
                    t.state = Topple::Down;
                    t.fall(ANGULAR_LIMIT);
                    if draw.kill_when_toppled {
                        t.sink_left = 0;
                    }
                    return;
                }
                let step = t.velocity.min(ANGULAR_LIMIT - t.accumulation);
                t.fall(step);
                t.accumulation += step;
                if t.accumulation >= ANGULAR_LIMIT && t.velocity > 0.0 {
                    t.velocity *= -draw.bounce_velocity;
                    if t.velocity.abs() < 0.01 {
                        t.velocity = 0.0;
                        t.state = Topple::Down;
                        if draw.kill_when_toppled {
                            t.sink_left = draw.sink_frames;
                        }
                    } else if t.velocity.abs() >= 0.03
                        && let Some(name) = &draw.bounce_fx
                    {
                        fx.push((name.clone(), t.transform([0.0, 0.0, 3.0 * TREE_RADIUS])));
                    }
                } else {
                    t.velocity += t.acceleration;
                }
            }
            Topple::Down => {
                if draw.kill_when_toppled {
                    if t.sink_left == 0 {
                        t.deleted = true;
                    }
                    t.sink_left = t.sink_left.wrapping_sub(1);
                    t.location[2] -= draw.sink_distance / draw.sink_frames as f32;
                }
            }
            Topple::Upright => {
                if t.push_delta != 0.0 {
                    t.push += t.push_delta;
                    if t.push >= 1.0 {
                        t.push_delta = -1.0 / draw.move_inward as f32;
                    } else if t.push <= 0.0 {
                        t.push_delta = 0.0;
                        t.push = 0.0;
                    }
                }
            }
        }
    }
    /// `loadTreesInVertexAndIndexBuffers`: per type, its trees' rotated, scaled and
    /// offset vertices with clamped UVs and doLighting colors, stopping at the
    /// original buffer limits. Each type's index range draws with its own texture.
    pub fn mesh(&self) -> (Vec<Vertex>, Vec<u32>, Vec<std::ops::Range<u32>>) {
        let lights = &self.lights;
        let (mut vertices, mut indices, mut ranges) = (vec![], vec![], vec![]);
        for (kind, (draw, mesh, _)) in self.types.iter().enumerate() {
            let start = indices.len() as u32;
            for t in self.trees.iter().filter(|t| t.kind == kind && !t.deleted) {
                let n = mesh.positions.len();
                if vertices.len() + n + 2 >= MAX_VERTICES
                    || indices.len() + 3 * mesh.triangles.len() + 6 >= MAX_INDICES
                {
                    break;
                }
                let base = vertices.len() as u32;
                let (sin, cos) = t.angle.sin_cos();
                for i in 0..n {
                    let p = mesh.positions[i];
                    // The offset's X and Y scale with the tree; its Z does not.
                    let o = mesh.offset;
                    let (x, y) = ((p[0] + o[0]) * t.scale, (p[1] + o[1]) * t.scale);
                    let local = [x * cos - y * sin, y * cos + x * sin, p[2] * t.scale + o[2]];
                    let world = if t.state != Topple::Upright {
                        t.transform(local)
                    } else {
                        let push = p[2] * t.push * draw.outward_distance;
                        let (px, py) = if t.push > 0.0 {
                            (push * t.push_cos, push * t.push_sin)
                        } else {
                            (0.0, 0.0)
                        };
                        [
                            local[0] + px + t.location[0],
                            local[1] + py + t.location[1],
                            local[2] + t.location[2],
                        ]
                    };
                    let normal = mesh.normals.get(i).map_or([0.0, 0.0, 1.0], |n| {
                        [n[0] * cos - n[1] * sin, n[1] * cos + n[0] * sin, n[2]]
                    });
                    let color = mesh.colors.get(i).copied().unwrap_or([255; 4]);
                    let uv = mesh.uvs.get(i).copied().unwrap_or([0.0; 2]);
                    vertices.push(Vertex {
                        position: [world[0], world[2], world[1]],
                        color: light(normal, lights, mesh.emissive, color),
                        uv: uv.map(|c| c.clamp(0.0, 1.0)),
                        sway: [t.sway as f32, 1.0 - draw.darkening * t.push, t.location[2]],
                    });
                }
                for tri in &mesh.triangles {
                    indices.extend(tri.map(|v| base + v));
                }
            }
            ranges.push(start..indices.len() as u32);
        }
        (vertices, indices, ranges)
    }
}

/// `addTreeType` for one ModelName/TextureName pair: the model's first mesh with its
/// bone's translation (the HLOD's first sub-object's `Get_Bone_Transform(0)`) and
/// `updateTexture`'s image.
pub fn load_type(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    draw: &TreeDraw,
) -> Option<TypeData> {
    let model = rgenerals_assets::w3d::load(
        vfs,
        &format!("art/w3d/{}.w3d", draw.model.to_ascii_lowercase()),
    )
    .ok()?;
    let posed = model.meshes.first()?;
    let rest = *model.mesh_rest.first()?;
    let offset = [rest[0][3], rest[1][3], rest[2][3]];
    // The pose back out: the transpose of the bone's rotation.
    let local = |v: [f32; 3]| std::array::from_fn(|c| (0..3).map(|r| rest[r][c] * v[r]).sum());
    let material = posed.material.as_ref();
    let mesh = Mesh {
        positions: (posed.positions.iter())
            .map(|p| local(std::array::from_fn(|k| p[k] - offset[k])))
            .collect(),
        normals: posed.normals.iter().map(|&n| local(n)).collect(),
        offset,
        uvs: material.map(|m| m.uvs.clone()).unwrap_or_default(),
        colors: material.map(|m| m.colors.clone()).unwrap_or_default(),
        triangles: posed.triangles.clone(),
        emissive: material.map_or([0.0; 3], |m| m.emissive.map(|c| f32::from(c) / 255.0)),
        shadow_size: (model.bounds_max[0] - model.bounds_min[0] + model.bounds_max[1]
            - model.bounds_min[1])
            / 2.0,
    };
    let texture = rgenerals_assets::texture::load_mipmapped(vfs, &draw.texture)
        .ok()
        .map(|t| t.image);
    Some((mesh, texture))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sun() -> [Light; 3] {
        let mut l = [Light::default(); 3];
        l[0] = Light {
            ambient: [0.2, 0.2, 0.2],
            diffuse: [0.5, 0.6, 0.7],
            light_pos: [0.0, 0.0, -2.0],
        };
        l
    }

    /// Source-derived doLighting: ambient plus emissive plus clamped N.L diffuse
    /// against the normalized light direction, clamped, then times the vertex color.
    #[test]
    fn tree_lighting_adds_emissive_clamps_then_applies_vertex_color() {
        let up = light([0.0, 0.0, 1.0], &sun(), [0.1, 0.0, 0.0], [255; 4]);
        assert!((up[0] - 0.8).abs() < 1e-6 && (up[2] - 0.9).abs() < 1e-6);
        let side = light([1.0, 0.0, 0.0], &sun(), [0.0; 3], [255, 128, 0, 255]);
        assert!((side[0] - 0.2).abs() < 1e-6);
        assert!((side[1] - 0.2 * 128.0 / 255.0).abs() < 1e-6);
        assert_eq!(side[2], 0.0);
        let bright = light([0.0, 0.0, 1.0], &sun(), [1.0; 3], [255; 4]);
        assert_eq!(bright, [1.0; 3]);
    }

    /// Source-derived updateSway/drawTrees: type 0 never sways; a type starts on the
    /// table's first entry (lean plus intensity along the breeze direction) times its
    /// factor, and the offset wraps by NUM_SWAY_ENTRIES - 1.
    #[test]
    fn tree_sway_follows_the_breeze_table_and_wraps() {
        let mut rng = crate::particles::Random(1);
        let sway = Sway::new(&Breeze::default(), &mut rng);
        let u = sway.uniform(0);
        assert_eq!(u[0], [0.0; 4]);
        let b = Breeze::default();
        let angle = b.lean + b.intensity;
        let f = sway.factor[0];
        assert!((u[1][0] - b.direction.sin() * angle.sin() * f).abs() < 1e-6);
        assert!((u[1][1] - b.direction.cos() * angle.sin() * f).abs() < 1e-6);
        assert!((u[1][2] - (angle.cos() - 1.0) * f).abs() < 1e-6);
        // Steps are 100 / 150 frames, +-10%.
        assert!(sway.step.iter().all(|s| (0.6..=0.74).contains(s)));
        let period = (99.0 / sway.step[0]).round() as u32;
        let back = sway.uniform(period);
        assert!((back[1][0] - u[1][0]).abs() < 2e-3);
        // Midway through the cycle the lean reverses towards lean - intensity.
        let half = sway.uniform(period / 2);
        assert!(half[1][0].abs() < u[1][0].abs());
    }

    /// Local integration: Tournament Desert's W3DTreeDraw objects load as tree
    /// types with their meshes, TextureName images and the original buffer limits.
    #[test]
    fn stock_tournament_desert_trees_and_bushes_load_with_textures() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 10,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [], "messages": [], "map_objects": true,
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        });
        let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let core = prepared.initial.core();
        let map = rgenerals_assets::map::load(vfs, prepared.map.as_ref().unwrap()).unwrap();
        let ground = |x: f32, y: f32| {
            core.terrain()
                .and_then(|t| t.sample(x, y).ok())
                .map_or(0.0, |s| s.height)
        };
        let lights = *map
            .terrain
            .world
            .lighting
            .as_ref()
            .unwrap()
            .current()
            .unwrap()
            .1;
        let forest = Forest::load(
            &catalog,
            (&map.terrain.world.objects, Default::default()),
            &ground,
            lights,
            &mut |d| load_type(vfs, d),
        );
        // TreeDogwood3/8/1/4, TreeMaple06, palms, bushes and the arbor vitae.
        assert!(forest.trees.len() > 300, "{}", forest.trees.len());
        let names: Vec<&str> = forest.types.iter().map(|t| t.0.model.as_str()).collect();
        assert!(names.contains(&"PTDogwod03"), "{names:?}");
        assert!(names.contains(&"PTBush11"), "{names:?}");
        for (draw, mesh, image) in forest.types.iter() {
            assert!(image.is_some(), "{} texture", draw.texture);
            assert!(!mesh.triangles.is_empty() && mesh.uvs.len() == mesh.positions.len());
        }
        assert!(forest.trees.iter().all(|t| (1..=10).contains(&t.sway)));
        let (v, i, ranges) = forest.mesh();
        assert!(v.len() < MAX_VERTICES && i.len() < MAX_INDICES);
        assert_eq!(ranges.len(), forest.types.len());
        assert_eq!(ranges.last().unwrap().end as usize, i.len());
        assert!(i.iter().all(|&k| (k as usize) < v.len()));
        // Trees stand on the ground: their lowest vertices sit near the base height.
        let t = &forest.trees[0];
        let near: Vec<&Vertex> = v
            .iter()
            .filter(|p| (p.position[0] - t.location[0]).hypot(p.position[2] - t.location[1]) < 30.0)
            .collect();
        assert!(
            near.iter()
                .any(|p| (p.position[1] - t.location[2]).abs() < 3.0)
        );
        assert!(
            v.iter()
                .all(|p| p.color.iter().all(|c| (0.0..=1.0).contains(c)))
        );
    }

    fn forest(draw: TreeDraw) -> Forest {
        let mesh = Mesh {
            positions: vec![[0.0, 0.0, 0.0], [0.0, 0.0, 20.0], [1.0, 0.0, 0.0]],
            normals: vec![],
            uvs: vec![[0.0; 2]; 3],
            colors: vec![],
            triangles: vec![[0, 1, 2]],
            emissive: [0.0; 3],
            offset: [0.0; 3],
            shadow_size: 0.0,
        };
        Forest {
            types: Arc::new(vec![(draw, mesh, None)]),
            trees: vec![Tree::new(0, [100.0, 100.0, 5.0], 0.0, 1.0)],
            lights: sun(),
            ..Default::default()
        }
    }
    fn draw() -> TreeDraw {
        TreeDraw::parse(&[])
    }

    /// Source-derived loadTreesInVertexAndIndexBuffers: the bone offset's X and Y
    /// scale with the tree and its Z is added after scaling.
    #[test]
    fn a_scaled_tree_scales_its_bone_offset_across_but_not_up() {
        let mut f = forest(draw());
        Arc::get_mut(&mut f.types).unwrap()[0].1.offset = [1.0, 0.0, 10.0];
        f.trees[0] = Tree::new(0, [100.0, 100.0, 5.0], 0.0, 2.0);
        let (v, _, _) = f.mesh();
        let p = v.iter().map(|v| v.position).collect::<Vec<_>>();
        assert_eq!(p[0], [102.0, 15.0, 100.0]);
        assert_eq!(p[1], [102.0, 55.0, 100.0]);
        assert_eq!(p[2], [104.0, 15.0, 100.0]);
    }

    /// Source-derived applyTopplingForce/updateTopplingTree: MinimumToppleSpeed 0.5 at
    /// 20% start velocity and 1% acceleration falls away from the crusher until just
    /// under 90 degrees, bounces back by 30% (BounceFX past 0.03), settles, then sinks
    /// SinkDistance over SinkTime and is removed; a save keeps the fallen tree.
    #[test]
    fn toppled_tree_falls_away_bounces_settles_sinks_and_goes() {
        let mut d = draw();
        d.topple = true;
        d.topple_fx = Some("Topple".into());
        d.bounce_fx = Some("Bounce".into());
        d.sink_frames = 10;
        let mut f = forest(d);
        let mut fx = vec![];
        f.topple(0, [10.0, 0.0], 0.0, &mut fx);
        assert_eq!(fx, [("Topple".to_owned(), [100.0, 100.0, 5.0])]);
        assert!((f.trees[0].velocity - 0.1).abs() < 1e-6);
        let clear = |_: [f32; 2]| false;
        let mut frames = 0;
        while f.trees[0].state == Topple::Falling && frames < 1000 {
            f.update(0, &clear, &mut fx);
            frames += 1;
        }
        assert_eq!(f.trees[0].state, Topple::Down, "{frames}");
        assert!(fx.iter().any(|(n, _)| n == "Bounce"));
        // W3DTreeBuffer::xfer: a loaded save keeps the fallen tree down.
        let saved = serde_json::to_value(&f.trees).unwrap();
        let mut loaded = forest(f.types[0].0.clone());
        loaded.load_trees(serde_json::from_value(saved).unwrap());
        assert_eq!(loaded.trees, f.trees);
        // Fallen along +x: the top of the trunk lies on the ground to the east.
        let top = f.trees[0].transform([0.0, 0.0, 20.0]);
        assert!(top[0] > 119.0 && (top[2] - 5.0).abs() < 2.0, "{top:?}");
        for _ in 0..10 {
            f.update(0, &clear, &mut fx);
        }
        assert!(!f.trees[0].deleted);
        assert!((f.trees[0].location[2] - (5.0 - 20.0)).abs() < 1e-4);
        f.update(0, &clear, &mut fx);
        assert!(f.trees[0].deleted);
        assert!(f.mesh().1.is_empty());
        // A tree falling in the fog lands at once when seen again.
        let mut d = draw();
        d.topple = true;
        let mut g = forest(d);
        g.topple(0, [0.0, 1.0], 0.0, &mut fx);
        g.update(0, &|_| true, &mut fx);
        assert_eq!(g.trees[0].state, Topple::Fogged);
        g.update(0, &clear, &mut fx);
        assert_eq!(g.trees[0].state, Topple::Down);
        assert_eq!(g.trees[0].sink_left, 0);
    }

    /// Source-derived pushAsideTree: a bush leans away from the pusher's side of its
    /// path over MoveOutwardTime, darkened by DarkeningFactor, then returns over
    /// MoveInwardTime; the same pusher does not restart it within 3 frames.
    #[test]
    fn pushed_bush_leans_aside_darkens_and_returns() {
        let mut d = draw();
        d.move_outward = 4;
        d.move_inward = 2;
        d.darkening = 0.5;
        d.outward_distance = 0.5;
        let mut f = forest(d);
        // Driving +x, passing south of the bush: it leans north.
        f.push_aside(0, [100.0, 95.0, 5.0], [1.0, 0.0], 9, 1);
        assert_eq!((f.trees[0].push_cos, f.trees[0].push_sin), (-0.0, 1.0));
        let mut fx = vec![];
        let clear = |_: [f32; 2]| false;
        let mut pushes = vec![];
        for _ in 0..7 {
            f.update(0, &clear, &mut fx);
            pushes.push(f.trees[0].push);
        }
        assert_eq!(pushes, [0.25, 0.5, 0.75, 1.0, 0.5, 0.0, 0.0]);
        f.trees[0].push = 0.5;
        let (v, _, _) = f.mesh();
        // The top vertex (model z 20) moves 20 * 0.5 * 0.5 north; color darkens by half.
        assert!((v[1].position[2] - (100.0 + 5.0)).abs() < 1e-4);
        assert!((v[1].sway[1] - 0.75).abs() < 1e-6);
        f.trees[0].push = 0.0;
        f.push_aside(0, [100.0, 95.0, 5.0], [1.0, 0.0], 9, 2);
        assert_eq!(f.trees[0].push_delta, 0.0, "same pusher within 3 frames");
    }

    /// Local integration on Tournament Desert: a Crusader (CrusherLevel 2) driven
    /// through a dogwood (DoTopple) topples it with ToppleFX, and the tree later sinks
    /// and goes.
    #[test]
    fn stock_crusader_topples_a_tournament_desert_dogwood() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let lights = *map
            .terrain
            .world
            .lighting
            .as_ref()
            .unwrap()
            .current()
            .unwrap()
            .1;
        let probe = Forest::load(
            &catalog,
            (&map.terrain.world.objects, Default::default()),
            &|_, _| 0.0,
            lights,
            &mut |d| load_type(vfs, d),
        );
        let target = probe
            .trees
            .iter()
            .find(|t| probe.types[t.kind].0.model == "PTDogwod03")
            .unwrap()
            .location;
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 900,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "AmericaTankCrusader",
                "position": [target[0] - 60.0, target[1], 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group",
                    "new_group": true, "objects": [1]}},
                {"tick": 1, "player": 1, "message": {"type": "do_move_to",
                    "position": [target[0] + 60.0, target[1], 0.0]}}],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true},
        });
        let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let core = player.world.core();
        let ground = |x: f32, y: f32| {
            core.terrain()
                .and_then(|t| t.sample(x, y).ok())
                .map_or(0.0, |s| s.height)
        };
        player.forest = Forest::load(
            &catalog,
            (&map.terrain.world.objects, Default::default()),
            &ground,
            lights,
            &mut |d| load_type(vfs, d),
        );
        let i = player
            .forest
            .trees
            .iter()
            .position(|t| (t.location[0], t.location[1]) == (target[0], target[1]))
            .unwrap();
        let mut fell = None;
        for _ in 0..900 {
            player.single_step();
            let t = &player.forest.trees[i];
            if fell.is_none() && t.state != Topple::Upright {
                fell = Some(player.world.tick());
            }
            if t.deleted {
                break;
            }
        }
        assert!(fell.is_some(), "the Crusader crushes through the dogwood");
        assert!(
            player.forest.trees[i].deleted,
            "KillWhenFinishedToppling: it sinks and goes"
        );
    }
}
