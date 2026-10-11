//! Presentation-only mesh and camera; original samples/scales come from assets.
use crate::render::{Canvas, HEIGHT, WIDTH};
use rsage_assets::map::{HEIGHT_SCALE, HeightMap, LoadedMap, XY_SCALE};
use rsage_assets::w3d::LoadedModel;
use wgpu::util::DeviceExt;
use winit::keyboard::KeyCode;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
}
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
        let x = i32::from(self.keys[1]) - i32::from(self.keys[0]);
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
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    position: [f32; 3],
    yaw: f32,
    color: [f32; 3],
    padding: f32,
}
pub struct View {
    pub map: LoadedMap,
    pub model: Option<LoadedModel>,
    pub camera: Camera,
    pub combat: bool,
}
impl View {
    pub fn new(map: LoadedMap, model: Option<LoadedModel>) -> Self {
        let camera = Camera::new(&map.terrain);
        let mut view = Self {
            map,
            camera,
            model,
            combat: false,
        };
        view.reset_camera();
        view
    }
    pub fn instances(&self, player: Option<&crate::playback::Playback>) -> Vec<Instance> {
        let Some(model) = &self.model else {
            return vec![];
        };
        let anchor = model_anchor(&self.map.terrain, model);
        if let Some(player) = player {
            crate::presentation::actors(player)
                .iter()
                .enumerate()
                .map(|(i, actor)| {
                    // Exact grid samples +/- three cells from map center. Display only.
                    let center = self.map.terrain.width / 2;
                    let x = if i == 0 {
                        center.saturating_sub(3)
                    } else {
                        (center + 3).min(self.map.terrain.width - 1)
                    };
                    let y = self.map.terrain.height / 2;
                    let display_position = [
                        (x as f32 - self.map.terrain.border as f32) * XY_SCALE,
                        f32::from(
                            self.map.terrain.samples[(y * self.map.terrain.width + x) as usize],
                        ) * HEIGHT_SCALE
                            - model.bounds_min[2]
                            + 0.5,
                        anchor[2],
                    ];
                    Instance {
                        position: actor
                            .position
                            .map(|p| [p[0], anchor[1] + p[2], p[1]])
                            .unwrap_or(display_position),
                        yaw: if i == 0 {
                            -std::f32::consts::FRAC_PI_2
                        } else {
                            std::f32::consts::FRAC_PI_2
                        },
                        color: crate::presentation::color(actor, i),
                        padding: 0.0,
                    }
                })
                .collect()
        } else {
            vec![Instance {
                position: anchor,
                yaw: 0.0,
                color: [0.5, 0.66, 0.85],
                padding: 0.0,
            }]
        }
    }
    pub fn reset_camera(&mut self) {
        self.camera = Camera::new(&self.map.terrain);
        if let Some(model) = &self.model {
            let anchor = model_anchor(&self.map.terrain, model);
            let mid = |i: usize| (model.bounds_min[i] + model.bounds_max[i]) * 0.5;
            self.camera.target = [anchor[0] + mid(0), anchor[1] + mid(2), anchor[2] + mid(1)];
            let size = (0..3)
                .map(|i| model.bounds_max[i] - model.bounds_min[i])
                .fold(1.0, f32::max);
            self.camera.distance = size * 1.8;
            self.camera.yaw = 0.8;
            self.camera.elevation = 0.30;
            if self.combat {
                self.camera.distance = 150.0;
                self.camera.elevation = 0.65;
                self.camera.yaw = 1.45;
            }
        }
    }
    pub fn focus_positions(&mut self, positions: Option<&[[f32; 3]]>) {
        self.reset_camera();
        if let (Some(p), Some(model)) = (positions, &self.model) {
            let anchor = model_anchor(&self.map.terrain, model);
            self.camera.target = [
                (p[0][0] + p[1][0]) * 0.5,
                anchor[1] + (p[0][2] + p[1][2]) * 0.5 + 7.0,
                (p[0][1] + p[1][1]) * 0.5,
            ];
            let dx = p[1][0] - p[0][0];
            let dy = p[1][1] - p[0][1];
            self.camera.distance = ((dx * dx + dy * dy).sqrt() + 50.0).max(100.0) * 1.4;
        }
    }
    pub fn canvas(&self) -> Canvas {
        let mut c = Canvas::default();
        c.rect(0.0, 0.0, WIDTH, 92.0, [0.018, 0.025, 0.038]);
        c.text(
            24.0,
            18.0,
            3.0,
            if self.model.is_some() {
                "RSAGE / STOCK MODEL BASE POSE"
            } else {
                "RSAGE / STOCK TERRAIN PREVIEW"
            },
            [0.80, 0.87, 0.92],
        );
        c.text(24.0, 53.0, 1.5, &self.map.path, [0.45, 0.65, 0.75]);
        c.text(
            24.0,
            74.0,
            1.5,
            &format!(
                "{} X {} / BORDER {} / ORIGINAL HEIGHT SAMPLES / UNTEXTURED",
                self.map.summary.width, self.map.summary.height, self.map.summary.border
            ),
            [0.95, 0.65, 0.18],
        );
        c.rect(0.0, HEIGHT - 76.0, WIDTH, 76.0, [0.018, 0.025, 0.038]);
        c.text(
            24.0,
            HEIGHT - 62.0,
            1.5,
            "WASD PAN / Q E OR LEFT DRAG ORBIT / RIGHT DRAG PAN / WHEEL ZOOM / R RESET / ESC EXIT",
            [0.80, 0.87, 0.92],
        );
        c.text(
            24.0,
            HEIGHT - 38.0,
            1.5,
            if self.model.is_some() {"STATIC BASE POSE / DISPLAY PLACEMENT ONLY / NO TEXTURES ANIMATION OR GAMEPLAY POSITIONS"} else {"TERRAIN INSPECTION / NO WATER TEXTURES PROPS UNITS OR GAMEPLAY TERRAIN QUERIES"},
            [0.45, 0.65, 0.75],
        );
        c.text(
            24.0,
            HEIGHT - 17.0,
            1.2,
            &if let Some(m) = &self.model {
                format!("MODEL {} / POSE SHA256 {}", m.name, m.posed_geometry_sha256)
            } else {
                format!("HEIGHT DATA SHA256 {}", self.map.summary.heights_sha256)
            },
            [0.45, 0.65, 0.75],
        );
        c
    }
}

fn model_anchor(map: &HeightMap, model: &LoadedModel) -> [f32; 3] {
    // Presentation-only placement at an exact grid sample; no gameplay height query.
    let x = map.width / 2;
    let y = map.height / 2;
    [
        (x as f32 - map.border as f32) * XY_SCALE,
        f32::from(map.samples[(y * map.width + x) as usize]) * HEIGHT_SCALE - model.bounds_min[2]
            + 0.5,
        (y as f32 - map.border as f32) * XY_SCALE,
    ]
}
struct ModelGpu {
    pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    instances: wgpu::Buffer,
}
pub struct Gpu {
    model: Option<ModelGpu>,
    pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    count: u32,
    depth: wgpu::TextureView,
}
impl Gpu {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        map: &HeightMap,
        model: Option<&LoadedModel>,
    ) -> Self {
        let mut vertices = Vec::with_capacity(map.samples.len());
        let mut indices =
            Vec::<u32>::with_capacity((map.width as usize - 1) * (map.height as usize - 1) * 6);
        let sample =
            |x: u32, y: u32| f32::from(map.samples[(y * map.width + x) as usize]) * HEIGHT_SCALE;
        for y in 0..map.height {
            for x in 0..map.width {
                let left = x.saturating_sub(1);
                let right = (x + 1).min(map.width - 1);
                let bottom = y.saturating_sub(1);
                let top = (y + 1).min(map.height - 1);
                let dx = (sample(right, y) - sample(left, y)) / ((right - left) as f32 * XY_SCALE);
                let dy = (sample(x, top) - sample(x, bottom)) / ((top - bottom) as f32 * XY_SCALE);
                vertices.push(Vertex {
                    position: [
                        (x as f32 - map.border as f32) * XY_SCALE,
                        sample(x, y),
                        (y as f32 - map.border as f32) * XY_SCALE,
                    ],
                    normal: [-dx, 1.0, -dy],
                });
                if x + 1 < map.width && y + 1 < map.height {
                    let a = y * map.width + x;
                    let b = a + 1;
                    let c = a + map.width;
                    let d = c + 1;
                    indices.extend([a, c, b, b, c, d]);
                }
            }
        }
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("stock height vertices"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("terrain preview triangles"),
            contents: bytemuck::cast_slice(&indices),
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
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("terrain pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("heightmap preview"),
            source: wgpu::ShaderSource::Wgsl(include_str!("terrain.wgsl").into()),
        });
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: 24,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3],
        };
        let instance_layout = wgpu::VertexBufferLayout {
            array_stride: 32,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![2=>Float32x3,3=>Float32,4=>Float32x3,5=>Float32],
        };
        let make_pipeline = |entry, instanced| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("terrain depth shaded"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(if instanced { "vs_model" } else { "vs_main" }),
                    compilation_options: Default::default(),
                    buffers: &if instanced {
                        vec![vertex_layout.clone(), instance_layout.clone()]
                    } else {
                        vec![vertex_layout.clone()]
                    },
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
        let pipeline = make_pipeline("fs_main", false);
        let model = model.map(|m| {
            let mut vertices = vec![];
            let mut indices = vec![];
            for mesh in &m.meshes {
                let base = vertices.len() as u32;
                for (p, n) in mesh.positions.iter().zip(&mesh.normals) {
                    vertices.push(Vertex {
                        position: [p[0], p[2], p[1]],
                        normal: [n[0], n[2], n[1]],
                    });
                }
                for tri in &mesh.triangles {
                    indices.extend(tri.map(|i| base + i));
                }
            }
            ModelGpu {
                pipeline: make_pipeline("fs_model", true),
                vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("stock base pose"),
                    contents: bytemuck::cast_slice(&vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("stock model triangles"),
                    contents: bytemuck::cast_slice(&indices),
                    usage: wgpu::BufferUsages::INDEX,
                }),
                count: indices.len() as u32,
                instances: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("display-only Ranger instances"),
                    size: 64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
            }
        });
        Self {
            model,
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
        &self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        camera: &Camera,
        viewport: (f32, f32, f32),
        instances: &[Instance],
    ) {
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&camera.uniform()));
        if let Some(model) = &self.model {
            assert!(
                instances.len() <= 2,
                "combat probes support two display actors"
            );
            queue.write_buffer(&model.instances, 0, bytemuck::cast_slice(instances));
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
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.count, 0, 0..1);
        if let Some(m) = &self.model {
            pass.set_pipeline(&m.pipeline);
            pass.set_vertex_buffer(0, m.vertices.slice(..));
            pass.set_vertex_buffer(1, m.instances.slice(..));
            pass.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..m.count, 0, 0..instances.len() as u32);
        }
    }
}
