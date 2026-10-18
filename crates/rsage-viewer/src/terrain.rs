//! Presentation-only mesh and camera; original samples/scales come from assets.
use crate::render::{Canvas, HEIGHT, WIDTH};
use rsage_assets::map::{HEIGHT_SCALE, HeightMap, LoadedMap, XY_SCALE};
use rsage_assets::w3d::LoadedModel;
use wgpu::util::DeviceExt;
use winit::keyboard::KeyCode;

/// Drawn height of a model's origin above its terrain point. The original draws the
/// origin on the ground (the dozer's tires sink into it), so only a z-fight guard.
pub const FOOT: f32 = 0.5;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    blend_uv: [f32; 2],
    blend_alpha: f32,
    classification: f32,
}
const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2,3=>Float32x2,4=>Float32,5=>Float32];
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn normalized(a: [f32; 3]) -> [f32; 3] {
    let len = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    [a[0] / len, a[1] / len, a[2] / len]
}
#[derive(Clone)]
pub struct Camera {
    target: [f32; 3],
    distance: f32,
    yaw: f32,
    elevation: f32,
    span: f32,
    keys: [bool; 6],
}
impl Camera {
    pub fn new(map: &HeightMap) -> Self {
        let span = map.width.max(map.height) as f32 * XY_SCALE;
        let min = *map.samples.iter().min().unwrap() as f32 * HEIGHT_SCALE;
        let max = *map.samples.iter().max().unwrap() as f32 * HEIGHT_SCALE;
        Self {
            target: [
                ((map.width - 1) as f32 / 2.0 - map.border as f32) * XY_SCALE,
                (min + max) / 2.0,
                ((map.height - 1) as f32 / 2.0 - map.border as f32) * XY_SCALE,
            ],
            distance: span * 1.25,
            yaw: 0.8,
            elevation: 0.85,
            span,
            keys: [false; 6],
        }
    }
    pub fn key(&mut self, code: KeyCode, down: bool) {
        let index = match code {
            KeyCode::KeyA => 0,
            KeyCode::KeyD => 1,
            KeyCode::KeyW => 2,
            KeyCode::KeyS => 3,
            KeyCode::KeyQ => 4,
            KeyCode::KeyE => 5,
            _ => return,
        };
        self.keys[index] = down;
    }
    pub fn clear_keys(&mut self) {
        self.keys = [false; 6];
    }
    pub fn advance(&mut self, seconds: f32) {
        let dt = seconds.min(0.1);
        let x = i32::from(self.keys[0]) - i32::from(self.keys[1]);
        let y = i32::from(self.keys[2]) - i32::from(self.keys[3]);
        self.pan(x as f32 * dt * 0.5, y as f32 * dt * 0.5);
        self.yaw += (i32::from(self.keys[5]) - i32::from(self.keys[4])) as f32 * dt;
    }
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * 0.006;
        self.elevation = (self.elevation + dy * 0.006).clamp(0.15, 1.5);
    }
    pub fn pan(&mut self, x: f32, y: f32) {
        let (sin, cos) = self.yaw.sin_cos();
        self.target[0] += (-sin * x - cos * y) * self.distance;
        self.target[2] += (cos * x - sin * y) * self.distance;
    }
    pub fn zoom(&mut self, delta: f32) {
        self.distance = (self.distance * (-delta * 0.12).exp()).clamp(0.5, self.span * 6.0);
    }
    /// terrain.wgsl's projection of a view-space point to logical canvas pixels.
    #[cfg(test)]
    pub fn project(&self, point: [f32; 3]) -> Option<[f32; 2]> {
        let [eye, right, up, forward, projection] = self.uniform();
        let delta = sub(point, [eye[0], eye[1], eye[2]]);
        let dot = |a: [f32; 4]| delta[0] * a[0] + delta[1] * a[1] + delta[2] * a[2];
        let z = dot(forward);
        if z <= projection[2] {
            return None;
        }
        let (x, y) = (dot(right) * projection[0] / z, dot(up) * projection[1] / z);
        Some([(x + 1.0) * 0.5 * WIDTH, (1.0 - y) * 0.5 * HEIGHT])
    }
    /// The view-space ray (eye, direction) through a logical canvas pixel.
    pub fn ray(&self, cursor: [f32; 2]) -> ([f32; 3], [f32; 3]) {
        let [eye, right, up, forward, projection] = self.uniform();
        let x = cursor[0] / WIDTH * 2.0 - 1.0;
        let y = 1.0 - cursor[1] / HEIGHT * 2.0;
        let direction = std::array::from_fn(|i| {
            forward[i] + right[i] * x / projection[0] + up[i] * y / projection[1]
        });
        ([eye[0], eye[1], eye[2]], direction)
    }
    pub fn uniform(&self) -> [[f32; 4]; 5] {
        let eye = [
            self.target[0] + self.distance * self.yaw.cos() * self.elevation.cos(),
            self.target[1] + self.distance * self.elevation.sin(),
            self.target[2] + self.distance * self.yaw.sin() * self.elevation.cos(),
        ];
        let forward = normalized(sub(self.target, eye));
        let right = normalized(cross(forward, [0.0, 1.0, 0.0]));
        let up = cross(right, forward);
        let v = |a: [f32; 3]| [a[0], a[1], a[2], 0.0];
        [
            v(eye),
            v(right),
            v(up),
            v(forward),
            [
                1.7320508 / (WIDTH / HEIGHT),
                1.7320508,
                (self.distance * 0.001).min(self.span * 0.001),
                self.span * 20.0,
            ],
        ]
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, serde::Serialize)]
pub struct Instance {
    pub position: [f32; 3],
    pub yaw: f32,
    color: [f32; 3],
    effect_visible: f32,
}
#[derive(serde::Serialize)]
pub struct Plan {
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub cell_uv_sha256: Option<String>,
    pub blend_uv_sha256: Option<String>,
    pub blend_alpha_sha256: Option<String>,
    pub flipped_cells: Option<usize>,
    pub custom_edge_cells: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pathfind_grid: Option<rsage_sim::pathfinding::Summary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub classification_sha256: Option<String>,
    pub coverage: &'static str,
    #[serde(skip)]
    vertices: Vec<Vertex>,
    #[serde(skip)]
    indices: Vec<u32>,
}
fn prepare(map: &LoadedMap) -> Plan {
    let heights = &map.terrain;
    let count = (heights.width as usize - 1) * (heights.height as usize - 1);
    let mut vertices = Vec::with_capacity(count * 4);
    let mut indices = Vec::with_capacity(count * 6);
    let sample = |x: u32, y: u32| {
        f32::from(heights.samples[(y * heights.width + x) as usize]) * HEIGHT_SCALE
    };
    for y in 0..heights.height - 1 {
        for x in 0..heights.width - 1 {
            let cell = (y * (heights.width - 1) + x) as usize;
            let texture = map.terrain_texture.as_ref();
            let uv = texture.map_or([[0.0; 2]; 4], |a| a.cell_uvs[cell]);
            let blend_uv = texture.map_or([[0.0; 2]; 4], |a| a.cell_blend_uvs[cell]);
            let blend_alpha = texture.map_or([0.0; 4], |a| a.cell_blend_alpha[cell]);
            let order =
                rsage_assets::map::tiles::upload_order(texture.is_some_and(|a| a.cell_flips[cell]));
            let base = vertices.len() as u32;
            let mut corners = Vec::with_capacity(4);
            for (i, (cx, cy)) in [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)]
                .into_iter()
                .enumerate()
            {
                let left = cx.saturating_sub(1);
                let right = (cx + 1).min(heights.width - 1);
                let bottom = cy.saturating_sub(1);
                let top = (cy + 1).min(heights.height - 1);
                let dx =
                    (sample(right, cy) - sample(left, cy)) / ((right - left) as f32 * XY_SCALE);
                let dy =
                    (sample(cx, top) - sample(cx, bottom)) / ((top - bottom) as f32 * XY_SCALE);
                corners.push(Vertex {
                    position: [
                        (cx as f32 - heights.border as f32) * XY_SCALE,
                        sample(cx, cy),
                        (cy as f32 - heights.border as f32) * XY_SCALE,
                    ],
                    normal: [-dx, 1.0, -dy],
                    uv: uv[i],
                    blend_uv: blend_uv[i],
                    blend_alpha: blend_alpha[i],
                    classification: -1.0,
                });
            }
            for corner in order {
                vertices.push(corners[corner]);
            }
            indices.extend([base, base + 3, base + 1, base + 1, base + 3, base + 2]);
        }
    }
    let texture = map.terrain_texture.as_ref();
    Plan {
        vertex_count: vertices.len(),
        triangle_count: indices.len() / 3,
        cell_uv_sha256: texture
            .map(|_| rsage_assets::map::tiles::uv_sha256(vertices.iter().map(|v| v.uv))),
        blend_uv_sha256: texture
            .map(|_| rsage_assets::map::tiles::uv_sha256(vertices.iter().map(|v| v.blend_uv))),
        blend_alpha_sha256: texture.map(|_| {
            rsage_assets::map::tiles::alpha_sha256(vertices.iter().map(|v| v.blend_alpha))
        }),
        pathfind_grid: None,
        classification_sha256: None,
        flipped_cells: texture.map(|a| a.flipped_cells),
        custom_edge_cells: texture.map(|a| a.custom_edge_cells),
        coverage: "primary blends; unflipped cells keep the current diagonal; diagnostic normals/lighting; custom edges, extra blends and cliff UV/stretch excluded",
        vertices,
        indices,
    }
}

/// The static model an object draws as: its template, or `GenericDebris:MODEL` for
/// debris (one template, many models).
pub fn model_key(player: &crate::playback::Playback, o: &rsage_sim::objects::Object) -> String {
    let name = &player.templates[o.template].name;
    match o.debris_model() {
        Some(model) => format!("{name}:{model}"),
        None => name.clone(),
    }
}
pub struct StaticModel {
    pub unit: String,
    pub model: LoadedModel,
    pub plan: crate::model::Plan,
}
pub struct View {
    pub static_models: Vec<StaticModel>,
    pub(crate) primary_unit: Option<String>,
    terrain_identity: Option<u32>,
    construction_sites: usize,
    terrain_revision: u32,
    pub plan: Plan,
    pub map: LoadedMap,
    pub model: Option<LoadedModel>,
    pub model_plan: Option<crate::model::Plan>,
    pub camera: Camera,
    /// Draw the pathfinder classification (G toggles; computed once at load).
    pub show_grid: bool,
    pub animation: Option<rsage_assets::w3d::animation::LoadedClip>,
    pub rifle_clip: Option<rsage_assets::w3d::animation::LoadedClip>,
    /// ConditionState MOVING clip for object worlds.
    pub dying_clip: Option<rsage_assets::w3d::animation::LoadedClip>,
    pub run_clip: Option<rsage_assets::w3d::animation::LoadedClip>,
    pub actor_poses: Vec<crate::rifle::PoseReport>,
    pub actor_vertices: Vec<crate::model::Vertex>,
    pub inspect: bool,
    actor_samples: Vec<(
        rsage_assets::w3d::animation::Workspace,
        rsage_assets::w3d::animation::Pose,
    )>,
    actor_keys: Vec<(bool, bool, bool, u32)>,
}
impl View {
    pub fn new(map: LoadedMap, model: Option<LoadedModel>) -> Self {
        let camera = Camera::new(&map.terrain);
        let plan = prepare(&map);
        let mut view = Self {
            static_models: vec![],
            primary_unit: None,
            terrain_identity: None,
            construction_sites: 0,
            terrain_revision: 0,
            plan,
            model_plan: model.as_ref().map(crate::model::prepare),
            map,
            camera,
            model,
            show_grid: false,
            animation: None,
            rifle_clip: None,
            run_clip: None,
            dying_clip: None,
            actor_poses: vec![],
            actor_vertices: vec![],
            inspect: false,
            actor_samples: vec![],
            actor_keys: vec![],
        };
        view.reset_camera();
        view
    }
    /// Mean height of the uploaded terrain mesh vertices near a world point.
    #[cfg(test)]
    pub fn mesh_height(&self, x: f32, y: f32) -> Option<f32> {
        let near: Vec<f32> = self
            .plan
            .vertices
            .iter()
            .filter(|v| (v.position[0] - x).abs() <= 10.0 && (v.position[2] - y).abs() <= 10.0)
            .map(|v| v.position[1])
            .collect();
        (!near.is_empty()).then(|| near.iter().sum::<f32>() / near.len() as f32)
    }
    pub fn enable_pathfind_grid(&mut self) -> Result<(), rsage_assets::Error> {
        let grid = rsage_scenario::pathfinding::from_map(&self.map.terrain, 0)?;
        let map = &self.map.terrain;
        for y in 0..map.height - 1 {
            for x in 0..map.width - 1 {
                let code = grid
                    .cell(x as i32 - map.border as i32, y as i32 - map.border as i32)
                    .map_or(-1.0, f32::from);
                let first = ((y * (map.width - 1) + x) * 4) as usize;
                for vertex in &mut self.plan.vertices[first..first + 4] {
                    vertex.classification = code;
                }
            }
        }
        self.plan.classification_sha256 = Some(rsage_assets::map::tiles::alpha_sha256(
            self.plan.vertices.iter().map(|v| v.classification),
        ));
        self.plan.pathfind_grid = Some(grid.summary());
        Ok(())
    }

    /// Paint the world pathfinder's footprint cells (classification at load).
    pub fn show_obstacles(&mut self, cells: &[([i32; 2], u32, u8)]) {
        let map = &self.map.terrain;
        for &([x, y], _, state) in cells {
            let (vx, vy) = (x + map.border as i32, y + map.border as i32);
            if vx < 0 || vy < 0 || vx >= map.width as i32 - 1 || vy >= map.height as i32 - 1 {
                continue;
            }
            let first = ((vy as u32 * (map.width - 1) + vx as u32) * 4) as usize;
            for vertex in &mut self.plan.vertices[first..first + 4] {
                vertex.classification = f32::from(state);
            }
        }
        self.plan.classification_sha256 = Some(rsage_assets::map::tiles::alpha_sha256(
            self.plan.vertices.iter().map(|v| v.classification),
        ));
    }
    pub fn draw_pathfind_legend(&self, canvas: &mut Canvas) {
        if self.show_grid {
            let top = 572.0;
            canvas.rect(0.0, top, WIDTH, 28.0, [0.018, 0.025, 0.038]);
            canvas.text(24.0, top + 9.0, 1.3,
                "GROUND GREEN / CLIFF RED / WATER BLUE / PINCHED AMBER / STRUCTURE MAGENTA / POLYGON WATER ONLY / NO ROUTES",
                [0.8, 0.87, 0.92]);
        }
    }

    pub fn update_actor_poses(
        &mut self,
        player: &crate::playback::Playback,
    ) -> rsage_assets::Result<()> {
        if let Some(core) = player.world.core()
            && core.construction_report().is_some()
        {
            let terrain = core.terrain().unwrap();
            let sites = core.construction_report().unwrap().sites.len();
            if self.terrain_identity != Some(terrain.identity()) || self.construction_sites != sites
            {
                for v in &mut self.plan.vertices {
                    let sample = terrain
                        .sample(v.position[0], v.position[2])
                        .map_err(rsage_assets::Error)?;
                    v.position[1] = sample.height;
                    v.normal = [sample.normal[0], sample.normal[2], sample.normal[1]];
                }
                self.enable_pathfind_grid()?;
                if let Some(f) = core.pathfinder() {
                    self.show_obstacles(&f.obstacles());
                }
                self.terrain_identity = Some(terrain.identity());
                self.construction_sites = sites;
                self.terrain_revision = self.terrain_revision.wrapping_add(1);
            }
        }
        let Some(binding) = &player.rifle else {
            return Ok(());
        };
        let model = self.model.as_ref().unwrap();
        let plan = self.model_plan.as_mut().unwrap();
        let count = binding.tracks.len();
        let vertices = plan.vertices.len();
        if self.actor_vertices.len() != count * vertices {
            self.actor_vertices = (0..count)
                .flat_map(|_| plan.vertices.iter().copied())
                .collect();
            self.actor_samples.resize_with(count, Default::default);
            self.actor_keys = vec![(false, false, false, u32::MAX); count];
            self.actor_poses
                .resize_with(count, || crate::rifle::PoseReport {
                    id: 0,
                    clip: String::new(),
                    firing: false,
                    requested_frame: 0.0,
                    sampled_frame: 0,
                    geometry_sha256: String::new(),
                    vertex_offset: 0,
                });
        }
        for (index, track) in binding.tracks.iter().enumerate() {
            let key = (
                track.dying,
                track.firing,
                track.moving,
                track.frame.to_bits(),
            );
            if self.actor_keys[index] == key {
                continue;
            }
            let clip = if track.dying {
                self.dying_clip.as_ref().unwrap()
            } else if track.firing {
                self.rifle_clip.as_ref().unwrap()
            } else if track.moving {
                self.run_clip.as_ref().unwrap()
            } else {
                self.animation.as_ref().unwrap()
            };
            let (workspace, pose) = &mut self.actor_samples[index];
            rsage_assets::w3d::animation::sample_into(
                model,
                &clip.clip,
                track.frame,
                workspace,
                pose,
            )?;
            if self.inspect {
                rsage_assets::w3d::animation::hash_pose(model, workspace, pose);
            }
            crate::model::write_pose(
                &mut self.actor_vertices[index * vertices..(index + 1) * vertices],
                pose,
            );
            let report = &mut self.actor_poses[index];
            report.id = track.id;
            if report.clip != clip.path {
                report.clip.clone_from(&clip.path);
            }
            report.firing = track.firing;
            report.requested_frame = track.frame;
            report.sampled_frame = pose.sampled_frame;
            report.geometry_sha256.clone_from(&pose.geometry_sha256);
            report.vertex_offset = (index * vertices) as u32;
            self.actor_keys[index] = key;
        }
        Ok(())
    }
    pub fn reset_camera(&mut self) {
        self.camera = Camera::new(&self.map.terrain);
        self.camera.distance = 150.0;
        self.camera.elevation = 0.65;
        self.camera.yaw = 1.45;
    }
    /// Frame the first and last presented units (scripted input replays depend on it).
    pub fn focus_positions(&mut self, positions: &[[f32; 3]]) {
        self.reset_camera();
        if let (true, Some(first), Some(last)) =
            (self.model.is_some(), positions.first(), positions.last())
        {
            self.camera.target = [
                (first[0] + last[0]) * 0.5,
                FOOT + (first[2] + last[2]) * 0.5 + 7.0,
                (first[1] + last[1]) * 0.5,
            ];
            let spread = (last[0] - first[0]).hypot(last[1] - first[1]);
            self.camera.distance = (spread + 50.0).max(100.0) * 1.4;
        }
    }
    pub fn set_primary_unit(&mut self, unit: String) {
        self.primary_unit = Some(unit);
    }
    pub fn static_instances(&self, player: &crate::playback::Playback) -> Vec<Vec<Instance>> {
        self.static_models
            .iter()
            .map(|m| self.instances_for(player, Some(&m.unit)))
            .collect()
    }
    pub fn frame<'a>(
        &'a self,
        instances: &'a [Instance],
        extra: &'a [Vec<Instance>],
    ) -> ModelFrame<'a> {
        ModelFrame {
            instances,
            vertices: self.animated_vertices(),
            extra,
            terrain: self.terrain_identity.map(|_| {
                (
                    self.terrain_revision,
                    self.plan.vertices.as_slice(),
                    self.show_grid,
                )
            }),
        }
    }
    pub fn animated_vertices(&self) -> Option<&[crate::model::Vertex]> {
        (!self.actor_vertices.is_empty()).then_some(self.actor_vertices.as_slice())
    }
    pub fn instances(&self, player: &crate::playback::Playback) -> Vec<Instance> {
        if self.model.is_none() {
            return vec![];
        }
        self.instances_for(player, self.primary_unit.as_deref())
    }
    fn instances_for(
        &self,
        player: &crate::playback::Playback,
        unit: Option<&str>,
    ) -> Vec<Instance> {
        // Authoritative XY/Z; only the model-foot offset is presentation.
        let foot = FOOT;
        crate::presentation::actors(player)
            .iter()
            .enumerate()
            .filter_map(|(i, actor)| {
                if let Some(core) = player.world.core() {
                    let o = core.object(actor.id)?;
                    if unit.is_some_and(|unit| model_key(player, o) != unit) {
                        return None;
                    }
                    if core
                        .construction_report()
                        .and_then(|r| r.sites.get(&actor.id))
                        .is_some_and(|s| s.under_construction)
                    {
                        return None;
                    }
                    // MissileAIUpdate::detonate hides the drawable until kill-self.
                    if core.missile(actor.id).is_some_and(|m| m.hidden) {
                        return None;
                    }
                    // addOrRemoveObjFromWorld hides an enclosed rider's drawable.
                    if core.contained_by(actor.id).is_some() {
                        return None;
                    }
                }
                let p = actor.position?;
                Some(Instance {
                    position: [p[0], foot + p[2], p[1]],
                    // Swap game XY/Z into view XZ/Y: positive game Z rotation
                    // becomes negative view Y rotation.
                    yaw: player
                        .world
                        .core()
                        .and_then(|c| c.partition())
                        .and_then(|p| p.entry(actor.id))
                        .map_or(0.0, |e| -e.angle),
                    color: if actor.health == 0.0 || actor.hit_flash {
                        crate::presentation::color(actor, i)
                    } else {
                        crate::presentation::tint(player, actor)
                    },
                    effect_visible: if actor.shot_flash
                        || unit.is_some_and(|u| self.static_models.iter().any(|m| m.unit == u))
                    {
                        1.0
                    } else {
                        0.0
                    },
                })
            })
            .collect()
    }
}

pub struct ModelFrame<'a> {
    pub extra: &'a [Vec<Instance>],
    terrain: Option<(u32, &'a [Vertex], bool)>,
    pub instances: &'a [Instance],
    pub vertices: Option<&'a [crate::model::Vertex]>,
}
pub struct Gpu {
    static_models: Vec<crate::model::Gpu>,
    terrain_identity: Option<(u32, bool)>,
    model: Option<crate::model::Gpu>,
    pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    count: u32,
    depth: wgpu::TextureView,
    texture_bind: wgpu::BindGroup,
    empty_bind: wgpu::BindGroup,
}
impl Gpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        view: &View,
    ) -> Self {
        // The classification overlay is baked into vertices; G re-creates the GPU view.
        let hidden: Vec<Vertex>;
        let vertices = if view.show_grid {
            &view.plan.vertices
        } else {
            hidden = view
                .plan
                .vertices
                .iter()
                .map(|v| Vertex {
                    classification: -1.0,
                    ..*v
                })
                .collect();
            &hidden
        };
        let indices = &view.plan.indices;
        let model = view.model.as_ref().zip(view.model_plan.as_ref());
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("stock height vertices"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("terrain preview triangles"),
            contents: bytemuck::cast_slice(indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("presentation camera"),
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain camera layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain camera"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain atlas layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let (tw, th, rgba) = view
            .map
            .terrain_texture
            .as_ref()
            .map_or((1, 1, &[255u8; 4][..]), |a| {
                (a.width as u32, a.height as u32, a.rgba.as_slice())
            });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("stock terrain base atlas"),
            size: wgpu::Extent3d {
                width: tw,
                height: th,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            texture.as_image_copy(),
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(tw * 4),
                rows_per_image: Some(th),
            },
            texture.size(),
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("terrain atlas linear top mip"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let texture_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain atlas"),
            layout: &texture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let empty_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("unused model material slot"),
            entries: &[],
        });
        let empty_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain unused material slot"),
            layout: &empty_layout,
            entries: &[],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("terrain pipeline layout"),
            bind_group_layouts: &[Some(&layout), Some(&empty_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("heightmap preview"),
            source: wgpu::ShaderSource::Wgsl(include_str!("terrain.wgsl").into()),
        });
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX_ATTRIBUTES,
        };
        let make_pipeline = |entry| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("terrain depth shaded"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: std::slice::from_ref(&vertex_layout),
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipeline = make_pipeline(if view.map.terrain_texture.is_some() {
            "fs_terrain"
        } else {
            "fs_main"
        });
        let model = model.map(|(m, plan)| {
            crate::model::Gpu::new(device, queue, format, &layout, &shader, m, plan)
        });
        Self {
            static_models: view
                .static_models
                .iter()
                .map(|m| {
                    crate::model::Gpu::new(
                        device, queue, format, &layout, &shader, &m.model, &m.plan,
                    )
                })
                .collect(),
            terrain_identity: None,
            model,
            texture_bind,
            empty_bind,
            pipeline,
            vertices: vertex_buffer,
            indices: index_buffer,
            uniform,
            bind_group,
            count: indices.len() as u32,
            depth: Self::depth(device, width, height),
        }
    }
    fn depth(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("terrain depth"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
    }
    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        self.depth = Self::depth(device, width, height);
    }
    pub fn draw(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        context: (&wgpu::Device, &wgpu::Queue),
        view: &wgpu::TextureView,
        camera: &Camera,
        viewport: (f32, f32, f32),
        model_frame: ModelFrame<'_>,
    ) {
        let (device, queue) = context;
        let ModelFrame {
            instances,
            extra,
            terrain,
            vertices: animation_vertices,
        } = model_frame;
        if let Some((id, vertices, grid)) = terrain
            && self.terrain_identity != Some((id, grid))
        {
            let vertices: Vec<_> = vertices
                .iter()
                .map(|v| Vertex {
                    classification: if grid { v.classification } else { -1.0 },
                    ..*v
                })
                .collect();
            queue.write_buffer(&self.vertices, 0, bytemuck::cast_slice(&vertices));
            self.terrain_identity = Some((id, grid));
        }
        for (m, instances) in self.static_models.iter().zip(extra) {
            assert!(instances.len() <= 4096, "scenario instance limit");
            queue.write_buffer(&m.instances, 0, bytemuck::cast_slice(instances));
        }
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&camera.uniform()));
        if let Some(model) = &mut self.model {
            assert!(instances.len() <= 4096, "scenario instance limit");
            queue.write_buffer(&model.instances, 0, bytemuck::cast_slice(instances));
            if let Some(vertices) = animation_vertices {
                model.update_pose(device, queue, vertices);
            }
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("stock height terrain"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        let (scale, x, y) = viewport;
        pass.set_viewport(x, y, WIDTH * scale, HEIGHT * scale, 0.0, 1.0);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.empty_bind, &[]);
        pass.set_bind_group(2, &self.texture_bind, &[]);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.count, 0, 0..1);
        for (m, instances) in self.static_models.iter().zip(extra) {
            m.draw(&mut pass, instances.len() as u32, false);
        }
        if let Some(m) = &self.model {
            m.draw(
                &mut pass,
                instances.len() as u32,
                animation_vertices
                    .is_some_and(|v| v.len() > self.model.as_ref().unwrap().vertex_count()),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn camera_a_d_pan_left_right_at_any_yaw() {
        for yaw in [0.0, 0.8, 1.45, 3.0, -1.5] {
            for (key, expected_sign) in [(KeyCode::KeyA, 1.0), (KeyCode::KeyD, -1.0)] {
                let mut camera = Camera {
                    target: [0.0; 3],
                    distance: 150.0,
                    yaw,
                    elevation: 0.65,
                    span: 1000.0,
                    keys: [false; 6],
                };
                let point = camera.target;
                let before = camera.project(point).unwrap();
                camera.key(key, true);
                camera.advance(0.1);
                let after = camera.project(point).unwrap();
                // Panning left moves a stationary world point right on screen.
                assert!((after[0] - before[0]) * expected_sign > 0.0);
                assert!((after[1] - before[1]).abs() < 0.001);
                camera.key(key, false);
                let stopped = camera.target;
                camera.advance(0.1);
                assert_eq!(camera.target, stopped);
            }
        }
    }
    #[test]
    fn terrain_shader_vertex_and_atlas_bindings_validate_headlessly() {
        let module = naga::front::wgsl::parse_str(include_str!("terrain.wgsl")).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        let vertex = module
            .entry_points
            .iter()
            .find(|e| e.name == "vs_main")
            .unwrap();
        assert_eq!(vertex.function.arguments.len(), 6);
        for (arg, attribute) in vertex.function.arguments.iter().zip(VERTEX_ATTRIBUTES) {
            assert!(
                matches!(arg.binding,Some(naga::Binding::Location{location,..}) if location==attribute.shader_location)
            );
            let scalar = match module.types[arg.ty].inner {
                naga::TypeInner::Vector { size, scalar } => {
                    assert_eq!(
                        size,
                        if matches!(attribute.shader_location, 2 | 3) {
                            naga::VectorSize::Bi
                        } else {
                            naga::VectorSize::Tri
                        }
                    );
                    scalar
                }
                naga::TypeInner::Scalar(scalar) => {
                    assert!(matches!(attribute.shader_location, 4 | 5));
                    scalar
                }
                _ => panic!("terrain vertex input"),
            };
            assert_eq!(scalar.width, 4);
            assert_eq!(scalar.kind, naga::ScalarKind::Float);
        }
        assert_eq!(size_of::<Vertex>(), 48);
        assert_eq!(
            VERTEX_ATTRIBUTES.map(|v| v.offset),
            [
                std::mem::offset_of!(Vertex, position) as u64,
                std::mem::offset_of!(Vertex, normal) as u64,
                std::mem::offset_of!(Vertex, uv) as u64,
                std::mem::offset_of!(Vertex, blend_uv) as u64,
                std::mem::offset_of!(Vertex, blend_alpha) as u64,
                std::mem::offset_of!(Vertex, classification) as u64
            ]
        );
        let bindings = module
            .global_variables
            .iter()
            .filter_map(|(_, v)| v.binding.as_ref())
            .filter(|b| b.group == 2)
            .map(|b| b.binding)
            .collect::<Vec<_>>();
        assert_eq!(bindings, [0, 1]);
    }
}
