//! WaterRenderObjClass::renderWater/drawTrapezoidWater/drawRiverWater and BaseHeightMap
//! shorelines.
use rgenerals_assets::{
    data::{Catalog, Value},
    map::{HEIGHT_SCALE, HeightMap},
    texture::Image,
    vfs::VirtualFileSystem,
};
use wgpu::util::DeviceExt;

#[derive(Default)]
pub struct Water {
    vertices: Vec<[f32; 3]>,
    indices: Vec<u32>,
    river_vertices: Vec<RiverVertex>,
    river_indices: Vec<u32>,
    river_color: [f32; 4],
    polygons: rgenerals_sim::pathfinding::Water,
    /// Each standing water polygon's trigger ID, vertex range and load-time height:
    /// a script's water height change moves its vertices (`setWaterHeight`).
    patches: Vec<(i32, std::ops::Range<usize>, i32)>,
    pub textures: Vec<(String, Option<Image>)>,
    color: [f32; 4],
    feather: u32,
    depth: f32,
    opacity: f32,
    soft: bool,
    additive: bool,
}
impl Water {
    /// `overrides` is the map's map.ini (GameLogic loads it with
    /// INI_LOAD_CREATE_OVERRIDES): its WaterTransparency fields win.
    pub fn load(
        catalog: &Catalog,
        overrides: &Catalog,
        vfs: &VirtualFileSystem,
        map: &HeightMap,
    ) -> Self {
        let field = |kind: &'static str, token: &str| {
            [overrides, catalog].into_iter().find_map(|c| {
                c.of_kind(kind)
                    .flat_map(|b| &b.fields)
                    .filter(|e| e.token == token)
                    .last()
                    .map(|e| &e.value)
            })
        };
        let number = |kind, token, default| {
            field(kind, token)
                .and_then(|v| crate::particles::reals(v).first().copied())
                .unwrap_or(default)
        };
        let boolean = |kind, token, default| match field(kind, token) {
            Some(Value::Bool(b)) => *b,
            _ => default,
        };
        let feather = number("GameData", "FeatherWater", 0.0).max(0.0) as u32;
        let depth = number("WaterTransparency", "TransparentWaterDepth", 3.0);
        let opacity = number("WaterTransparency", "TransparentWaterMinOpacity", 1.0);
        let mut out = Self {
            feather,
            depth,
            opacity,
            // GameLOD's level overrides GameData's ShowSoftWaterEdge (the frame's).
            soft: depth > 0.0 && opacity > 0.0,
            additive: boolean("WaterTransparency", "AdditiveBlending", false),
            ..Self::default()
        };
        let tod = map.world.lighting.as_ref().map_or(2, |l| l.time_of_day);
        let tod = ["MORNING", "AFTERNOON", "EVENING", "NIGHT"]
            .get(tod.wrapping_sub(1) as usize)
            .unwrap_or(&"AFTERNOON");
        let mut diffuse = [0.0; 4];
        for e in catalog
            .of_kind("WaterSet")
            .filter(|b| b.args.first().is_some_and(|a| a.eq_ignore_ascii_case(tod)))
            .flat_map(|b| &b.fields)
        {
            if e.token == "DiffuseColor" {
                let v = crate::particles::reals(&e.value);
                if v.len() == 4 {
                    diffuse.copy_from_slice(&v);
                }
            }
        }
        let mut color = [1.0; 3];
        if let Some(v) = field("WaterTransparency", "StandingWaterColor") {
            let v = crate::particles::reals(v);
            if v.len() == 3 {
                for i in 0..3 {
                    color[i] = v[i] / 255.0;
                }
            }
        }
        if color == [1.0; 3] {
            if let Some((lights, _)) = map.world.lighting.as_ref().and_then(|l| l.current()) {
                color = lights[0].ambient;
                for l in lights {
                    for (c, d) in color.iter_mut().zip(l.diffuse) {
                        *c += (-l.light_pos[2]).max(0.0) * d;
                    }
                }
            }
            // The original reads the packed water material's B, G, R bytes as R, G, B.
            for i in 0..3 {
                color[i] *= diffuse[2 - i] / 255.0;
            }
        } else if color == [0.0; 3] {
            color = [1.0; 3];
        }
        let alpha = if feather == 0 {
            diffuse[3]
        } else {
            match feather {
                1 => 255.0,
                2 => 200.0,
                3 => 140.0,
                4 => 110.0,
                5 => 80.0,
                _ => 0.0,
            }
        };
        out.color = [color[0], color[1], color[2], alpha / 255.0];
        // drawRiverWater keeps the lit color but always takes WaterSet's alpha.
        out.river_color = [color[0], color[1], color[2], diffuse[3] / 255.0];
        let name = field("WaterTransparency", "StandingWaterTexture")
            .and_then(|v| crate::particles::tokens(v).first().cloned())
            .unwrap_or("TWWater01.tga".into());
        out.textures = [
            name,
            "WaterSurfaceBubbles.tga".into(),
            "Noise0000.tga".into(),
            "TWAlphaEdge.tga".into(),
        ]
        .into_iter()
        .map(|name| {
            let image = rgenerals_assets::texture::load_mipmapped(vfs, &name)
                .ok()
                .map(|t| t.image);
            (name, image)
        })
        .collect();
        let mut polygons = vec![];
        for p in map
            .polygons
            .iter()
            .flat_map(|p| &p.triggers)
            .filter(|p| p.water && p.points.len() > 2)
        {
            // getWaterHeight (shorelines) includes rivers.
            polygons.push(rgenerals_sim::pathfinding::WaterPolygon {
                id: p.id,
                points: p.points.clone(),
                name: p.name.clone(),
            });
            if p.river {
                river(p, &mut out.river_vertices, &mut out.river_indices);
                continue;
            }
            let first = out.vertices.len();
            for k in (1..p.points.len() - 1).step_by(2) {
                let mut points = [
                    p.points[(k + 2).min(p.points.len() - 1)],
                    p.points[k + 1],
                    p.points[k],
                    p.points[0],
                ]
                .map(|p| p.map(|v| v as f32));
                for _ in 0..feather.max(1) {
                    trapezoid(points, &mut out.vertices, &mut out.indices);
                    // Original feathering raises only the first corner of each successive patch.
                    points[0][2] += 4.0 / feather.max(1) as f32;
                }
            }
            out.patches
                .push((p.id, first..out.vertices.len(), p.points[0][2]));
        }
        out.polygons =
            rgenerals_sim::pathfinding::Water::new(polygons).expect("decoded water polygons");
        out
    }
}
/// WaterRenderObjClass's `new_skybox`, created at SkyBoxScale and drawn around the
/// camera at SkyBoxPositionZ while GlobalData m_drawSkyBox is set.
pub struct SkyBox {
    pub kind: crate::prop::Kind,
    pub scale: f32,
    pub z: f32,
}
/// W3DTerrainVisual::replaceSkyboxTextures: map.ini SkyboxTexture N/E/S/W/T values
/// that differ from the retail WaterTransparency replace the model's textures.
pub fn sky_box(catalog: &Catalog, overrides: &Catalog, vfs: &VirtualFileSystem) -> Option<SkyBox> {
    let field = |c: &Catalog, kind: &'static str, token: &str| {
        c.of_kind(kind)
            .flat_map(|b| &b.fields)
            .filter(|e| e.token == token)
            .last()
            .map(|e| e.value.clone())
    };
    let number = |token, default| {
        field(catalog, "GameData", token)
            .and_then(|v| crate::particles::reals(&v).first().copied())
            .unwrap_or(default)
    };
    let mut model = rgenerals_assets::w3d::load(vfs, "art/w3d/new_skybox.w3d").ok()?;
    for (side, default) in ["N", "E", "S", "W", "T"].into_iter().zip([
        "TSMorningN.tga",
        "TSMorningE.tga",
        "TSMorningS.tga",
        "TSMorningW.tga",
        "TSMorningT.tga",
    ]) {
        let token = format!("SkyboxTexture{side}");
        let name = |c| {
            field(c, "WaterTransparency", &token)
                .and_then(|v| crate::particles::tokens(&v).first().cloned())
        };
        let old = name(catalog).unwrap_or(default.into());
        let Some(new) = name(overrides).filter(|n| *n != old) else {
            continue;
        };
        for t in model
            .textures
            .iter_mut()
            .filter(|t| t.requested_name.eq_ignore_ascii_case(&old))
        {
            if let Ok(texture) = rgenerals_assets::texture::load_mipmapped(vfs, &new) {
                *t = rgenerals_assets::texture::Texture {
                    requested_name: old.clone(),
                    ..texture
                };
            }
        }
    }
    let plan = crate::model::prepare(&model);
    Some(SkyBox {
        kind: crate::prop::Kind { model, plan },
        scale: number("SkyBoxScale", 4.5),
        z: number("SkyBoxPositionZ", 0.0),
    })
}
/// GameLogic::startNewGame's map.ini beside the map, loaded as INI overrides.
pub fn map_overrides(vfs: &VirtualFileSystem, map: &str) -> Catalog {
    let mut out = Catalog::empty();
    // A malformed override file leaves the retail values.
    if out.load_map_overrides(vfs, map).is_err() {
        out = Catalog::empty();
    }
    out
}
fn trapezoid(p: [[f32; 3]; 4], vertices: &mut Vec<[f32; 3]>, indices: &mut Vec<u32>) {
    let sub = |a: [f32; 3], b: [f32; 3]| std::array::from_fn::<_, 3, _>(|i| a[i] - b[i]);
    let len = |v: [f32; 3]| v.iter().map(|v| v * v).sum::<f32>().sqrt();
    let u = sub(p[1], p[0]);
    let v = sub(p[3], p[0]);
    let u2 = sub(p[2], p[3]);
    let v2 = sub(p[2], p[1]);
    let nu = (((len(u) + len(u2)) / 80.0) as u32).clamp(1, 50);
    let nv = (((len(v) + len(v2)) / 80.0) as u32).clamp(1, 50);
    let base = vertices.len() as u32;
    for y in 0..=nv {
        for x in 0..=nu {
            let du = x as f32 / nu as f32;
            let dv = y as f32 / nv as f32;
            vertices.push(std::array::from_fn(|i| {
                p[0][i] + u[i] * du + v[i] * dv + du * dv * (v2[i] - v[i])
            }));
        }
    }
    for y in 0..nv {
        for x in 0..nu {
            let a = base + y * (nu + 1) + x;
            let b = a + nu + 1;
            indices.extend([a, b + 1, b, a, a + 1, b + 1]);
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct RiverVertex {
    position: [f32; 3],
    /// Surface U (0.5 inner, 0 outer), alpha-edge U (1 inner, 0 outer) and the
    /// unwobbled `vScale * i` V that the shader animates with `m_riverVOrigin`.
    uv: [f32; 3],
}
/// drawRiverWater: walk both banks outward from the river start, two vertices per
/// pair, with V repeating once per start-edge length along the river.
fn river(
    p: &rgenerals_assets::map::polygons::Trigger,
    vertices: &mut Vec<RiverVertex>,
    indices: &mut Vec<u32>,
) {
    let n = p.points.len();
    let rectangles = n / 2 - 1;
    let start = p.river_start;
    if rectangles == 0 || start < 0 || start as usize >= n - 1 {
        return;
    }
    let length = |a: [i32; 3], b: [i32; 3]| {
        let (dx, dy) = ((a[0] - b[0]) as f32, (a[1] - b[1]) as f32);
        (dx * dx + dy * dy).sqrt()
    };
    let total: f32 = p.points.windows(2).map(|w| length(w[0], w[1])).sum();
    let end = length(p.points[start as usize], p.points[start as usize + 1]);
    let v_scale = ((total / 2.0 - end) / end) / rectangles as f32;
    let base = vertices.len() as u32;
    let (mut inner, mut outer) = (start as usize, start as usize + 1);
    for i in 0..n / 2 {
        let (a, b) = (p.points[outer], p.points[inner]);
        outer = (outer + 1) % n;
        inner = inner.checked_sub(1).unwrap_or(n - 1);
        let v = v_scale * i as f32;
        vertices.push(RiverVertex {
            position: a.map(|c| c as f32),
            uv: [0.5, 1.0, v],
        });
        vertices.push(RiverVertex {
            position: b.map(|c| c as f32),
            uv: [0.0, 0.0, v],
        });
    }
    for i in 0..rectangles as u32 {
        let k = base + i * 2;
        indices.extend([k, k + 1, k + 3, k, k + 3, k + 2]);
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Shore {
    position: [f32; 3],
    depth: f32,
}
fn shoreline(
    map: &HeightMap,
    flips: &[bool],
    water: &rgenerals_sim::pathfinding::Water,
    depth: f32,
) -> Vec<Shore> {
    let mut out = vec![];
    for y in 0..map.height - 1 {
        for x in 0..map.width - 1 {
            let corners = [[x, y], [x + 1, y], [x + 1, y + 1], [x, y + 1]].map(|[x, y]| {
                let wx = (x as f32 - map.border as f32) * 10.0;
                let wy = (y as f32 - map.border as f32) * 10.0;
                let h = map.samples[(y * map.width + x) as usize] as f32 * HEIGHT_SCALE;
                let w = water.height(wx, wy).unwrap_or(0.0);
                (
                    Shore {
                        position: [wx, h, wy],
                        depth: (w - h) / depth,
                    },
                    w,
                )
            });
            if corners.iter().any(|(_, w)| *w == 0.0)
                || corners.iter().all(|(c, _)| c.depth <= 0.0)
                || corners.iter().all(|(c, _)| c.depth >= 1.0)
            {
                continue;
            }
            let flipped = flips
                .get((y * (map.width - 1) + x) as usize)
                .copied()
                .unwrap_or(false);
            for i in if flipped {
                [1, 3, 0, 1, 2, 3]
            } else {
                [0, 2, 3, 0, 1, 2]
            } {
                out.push(corners[i].0);
            }
        }
    }
    out
}

pub struct Gpu {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    river_vertices: wgpu::Buffer,
    river_indices: wgpu::Buffer,
    river_count: u32,
    river: wgpu::RenderPipeline,
    river_color: [f32; 4],
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    /// The hard and soft edged surfaces.
    surface: [wgpu::RenderPipeline; 2],
    reset: wgpu::RenderPipeline,
    shore: wgpu::RenderPipeline,
    shore_vertices: wgpu::Buffer,
    shore_count: u32,
    heights: Vec<u8>,
    polygons: rgenerals_sim::pathfinding::Water,
    /// The load-time standing water vertices, their polygons and the heights drawn.
    base_vertices: Vec<[f32; 3]>,
    patches: Vec<(i32, std::ops::Range<usize>, i32)>,
    drawn: Vec<i32>,
    depth: f32,
    color: [f32; 4],
    feather: u32,
    opacity: f32,
    /// Whether the transparency allows a soft edge, and whether this frame draws it.
    soft_allowed: bool,
    soft: bool,
}
impl Gpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        layouts: (&wgpu::BindGroupLayout, &wgpu::BindGroupLayout),
        input: (&Water, &HeightMap, &[bool]),
    ) -> Self {
        let (water, map, flips) = input;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("standing water"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex_entry(1),
                tex_entry(2),
                tex_entry(3),
                tex_entry(5),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water phase/color"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let textures: Vec<_> = (0..4)
            .map(|i| {
                crate::terrain::noise_texture_upload(
                    device,
                    queue,
                    water.textures.get(i).and_then(|t| t.1.as_ref()),
                    "water texture",
                )
                .create_view(&Default::default())
            })
            .collect();
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water textures"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&textures[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&textures[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&textures[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&textures[3]),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water"),
            bind_group_layouts: &[Some(layouts.0), Some(&layout), Some(layouts.1)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("WaterRenderObjClass"),
            source: wgpu::ShaderSource::Wgsl(include_str!("water.wgsl").into()),
        });
        let alpha = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        // W3DWater's soft edge blends by the shoreline's destination alpha.
        let blend = |soft: bool| wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: if soft {
                    wgpu::BlendFactor::DstAlpha
                } else {
                    wgpu::BlendFactor::SrcAlpha
                },
                dst_factor: if water.additive {
                    wgpu::BlendFactor::One
                } else if soft {
                    wgpu::BlendFactor::OneMinusDstAlpha
                } else {
                    wgpu::BlendFactor::OneMinusSrcAlpha
                },
                operation: wgpu::BlendOperation::Add,
            },
            alpha,
        };
        let make = |vs, fs, stride, attributes: &[wgpu::VertexAttribute], blend, mask, depth| {
            let buffers = [wgpu::VertexBufferLayout {
                array_stride: stride,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes,
            }];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: if stride == 0 { &[] } else { &buffers },
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: mask,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: crate::terrain::DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(depth),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let surface = [false, true].map(|soft| {
            make(
                "vs_water",
                "fs_water",
                12,
                &wgpu::vertex_attr_array![0=>Float32x3],
                Some(blend(soft)),
                wgpu::ColorWrites::COLOR,
                wgpu::CompareFunction::LessEqual,
            )
        });
        // setupJbaWaterShader: _PresetAlphaShader, or the additive preset with SRCALPHA.
        let river = make(
            "vs_river",
            "fs_river",
            24,
            &wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3],
            Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: if water.additive {
                        wgpu::BlendFactor::One
                    } else {
                        wgpu::BlendFactor::OneMinusSrcAlpha
                    },
                    operation: wgpu::BlendOperation::Add,
                },
                alpha,
            }),
            wgpu::ColorWrites::COLOR,
            wgpu::CompareFunction::LessEqual,
        );
        let reset = make(
            "vs_reset",
            "fs_reset",
            0,
            &[],
            None,
            wgpu::ColorWrites::ALPHA,
            wgpu::CompareFunction::Always,
        );
        let shore = make(
            "vs_shore",
            "fs_shore",
            16,
            &wgpu::vertex_attr_array![0=>Float32x3,1=>Float32],
            None,
            wgpu::ColorWrites::ALPHA,
            wgpu::CompareFunction::LessEqual,
        );
        let buffer = |data: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("water mesh"),
                contents: if data.is_empty() { &[0; 4] } else { data },
                usage,
            })
        };
        let vertices = buffer(
            bytemuck::cast_slice(&water.vertices),
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        );
        let indices = buffer(
            bytemuck::cast_slice(&water.indices),
            wgpu::BufferUsages::INDEX,
        );
        let river_vertices = buffer(
            bytemuck::cast_slice(&water.river_vertices),
            wgpu::BufferUsages::VERTEX,
        );
        let river_indices = buffer(
            bytemuck::cast_slice(&water.river_indices),
            wgpu::BufferUsages::INDEX,
        );
        let shore_vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shorelines"),
            size: ((map.width - 1) as u64 * (map.height - 1) as u64 * 6 * 16).max(16),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut out = Self {
            vertices,
            indices,
            count: water.indices.len() as u32,
            river_vertices,
            river_indices,
            river_count: water.river_indices.len() as u32,
            river,
            river_color: water.river_color,
            uniform,
            bind,
            surface,
            reset,
            shore,
            shore_vertices,
            shore_count: 0,
            heights: vec![],
            polygons: water.polygons.clone(),
            base_vertices: water.vertices.clone(),
            drawn: water.patches.iter().map(|p| p.2).collect(),
            patches: water.patches.clone(),
            depth: water.depth * water.opacity,
            color: water.color,
            feather: water.feather,
            opacity: water.opacity,
            soft_allowed: water.soft,
            soft: water.soft,
        };
        out.update(queue, (0, true), map, flips, None);
        out
    }
    /// The frame and m_showSoftWaterEdge.
    /// WaterTracksRenderSystem::flush draws only with the soft water edge on and a
    /// nonzero TransparentWaterDepth.
    pub fn shows_waves(&self, soft: bool) -> bool {
        soft && self.depth != 0.0
    }
    pub fn update(
        &mut self,
        queue: &wgpu::Queue,
        (frame, soft): (u32, bool),
        map: &HeightMap,
        flips: &[bool],
        live: Option<&rgenerals_sim::pathfinding::Water>,
    ) {
        self.soft = self.soft_allowed && soft;
        if self.count == 0 && self.river_count == 0 {
            return;
        }
        // The logic's water polygons: a changed height moves that polygon's surface
        // and redraws the shorelines (river surfaces keep their load-time mesh).
        if let Some(live) = live {
            let height = |id| {
                live.polygons()
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| p.points[0][2])
            };
            let now: Vec<i32> = self
                .patches
                .iter()
                .map(|p| height(p.0).unwrap_or(p.2))
                .collect();
            if now != self.drawn {
                let mut vertices = self.base_vertices.clone();
                for (p, h) in self.patches.iter().zip(&now) {
                    for v in &mut vertices[p.1.clone()] {
                        v[2] += (h - p.2) as f32;
                    }
                }
                if !vertices.is_empty() {
                    queue.write_buffer(&self.vertices, 0, bytemuck::cast_slice(&vertices));
                }
                self.drawn = now;
                self.polygons = live.clone();
                self.heights.clear();
            }
        }
        let data = [
            self.color,
            [frame as f32 * 0.002, self.feather as f32, self.opacity, 0.0],
            self.river_color,
        ];
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&data));
        if self.soft && self.heights != map.samples {
            let vertices = shoreline(map, flips, &self.polygons, self.depth);
            self.shore_count = vertices.len() as u32;
            if !vertices.is_empty() {
                queue.write_buffer(&self.shore_vertices, 0, bytemuck::cast_slice(&vertices));
            }
            self.heights.clone_from(&map.samples);
        }
    }
    /// HeightMap::Render writes shoreline alpha before scene objects.
    pub fn draw_shores<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if (self.count != 0 || self.river_count != 0) && self.soft {
            pass.set_bind_group(1, &self.bind, &[]);
            pass.set_pipeline(&self.reset);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.shore);
            pass.set_vertex_buffer(0, self.shore_vertices.slice(..));
            pass.draw(0..self.shore_count, 0..1);
        }
    }
    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        pass.set_bind_group(1, &self.bind, &[]);
        if self.count != 0 {
            pass.set_pipeline(&self.surface[self.soft as usize]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.count, 0, 0..1);
        }
        if self.river_count != 0 {
            pass.set_pipeline(&self.river);
            pass.set_vertex_buffer(0, self.river_vertices.slice(..));
            pass.set_index_buffer(self.river_indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.river_count, 0, 0..1);
        }
    }
}
fn tex_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived: drawTrapezoidWater's subdivisions and bilinear corner,
    /// and BaseHeightMap's partial-depth shore cells on either diagonal.
    #[test]
    fn trapezoids_and_shorelines_keep_original_geometry() {
        let mut vertices = vec![];
        let mut indices = vec![];
        trapezoid(
            [
                [0., 0., 10.],
                [80., 0., 10.],
                [80., 80., 14.],
                [0., 80., 10.],
            ],
            &mut vertices,
            &mut indices,
        );
        assert_eq!(vertices.len(), 9);
        assert_eq!(indices.len(), 24);
        assert_eq!(vertices[4], [40., 40., 11.]);
        assert_eq!(&indices[..6], &[0, 4, 3, 0, 1, 4]);
        let mut map = HeightMap {
            width: 2,
            height: 2,
            border: 0,
            boundaries: vec![],
            samples: vec![12, 16, 16, 20],
            blend: None,
            polygons: None,
            world: Default::default(),
        };
        let water = rgenerals_sim::pathfinding::Water::new(vec![
            rgenerals_sim::pathfinding::WaterPolygon {
                id: 1,
                points: vec![[-10, -10, 10], [20, -10, 10], [20, 20, 10], [-10, 20, 10]],
                name: String::new(),
            },
        ])
        .unwrap();
        let normal = shoreline(&map, &[false], &water, 5.0);
        assert_eq!(normal.len(), 6);
        assert_eq!(
            normal.iter().map(|v| v.depth).collect::<Vec<_>>(),
            [0.5, -0.5, 0., 0.5, 0., -0.5]
        );
        let flipped = shoreline(&map, &[true], &water, 5.0);
        assert_eq!(
            flipped.iter().map(|v| v.depth).collect::<Vec<_>>(),
            [0., 0., 0.5, 0., -0.5, 0.]
        );
        map.samples.fill(0);
        assert!(shoreline(&map, &[], &water, 5.0).is_empty());
        map.samples.fill(32);
        assert!(shoreline(&map, &[], &water, 5.0).is_empty());
        let module = naga::front::wgsl::parse_str(include_str!("water.wgsl")).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        assert_eq!(module.entry_points.len(), 8);
    }

    /// Local integration: stock GameData shades shrouded cells black, fogged ones at
    /// FogAlpha 127 and clear ones at 255, and fogged objects at 127/255 of the light.
    #[test]
    fn stock_shroud_levels_come_from_game_data() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let levels = crate::terrain::Fog::levels(&catalog);
        assert_eq!(levels, [0, 127, 255]);
        let mut fog = crate::terrain::Fog::default();
        fog.levels = levels;
        assert!((fog.fogged_light() - 127.0 / 255.0).abs() < 1e-6);
    }

    /// Local integration: the stock sky box at GameData's scale and height; chi01's
    /// map.ini replaces all five TSMorning faces, the retail data keeps them.
    #[test]
    fn sky_box_takes_map_ini_textures() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let names = |s: &SkyBox| {
            s.kind
                .model
                .textures
                .iter()
                .map(|t| t.path.clone())
                .collect::<Vec<_>>()
        };
        let retail = sky_box(&catalog, &Catalog::empty(), vfs).unwrap();
        assert_eq!((retail.scale, retail.z), (8.4, -100.0));
        assert_eq!(names(&retail)[0], "art/textures/tsmorningn.dds");
        let overrides = map_overrides(vfs, "maps/chi01/chi01.map");
        let chi01 = sky_box(&catalog, &overrides, vfs).unwrap();
        let replaced = names(&chi01);
        assert_eq!(replaced.len(), 5);
        assert!(
            replaced.iter().all(|p| p.contains("tsmrncldy_")),
            "{replaced:?}"
        );
    }

    /// Source-derived: drawRiverWater pairs the banks outward from the river start
    /// and repeats V once per start-edge length along half the open perimeter.
    #[test]
    fn rivers_pair_banks_from_the_river_start() {
        let mut trigger = rgenerals_assets::map::polygons::Trigger {
            name: "River".into(),
            layer: String::new(),
            id: 1,
            water: true,
            river: true,
            river_start: 0,
            points: vec![
                [0, 0, 5],
                [0, 100, 5],
                [100, 100, 5],
                [200, 100, 6],
                [200, 0, 6],
                [100, 0, 5],
            ],
        };
        let (mut vertices, mut indices) = (vec![], vec![]);
        river(&trigger, &mut vertices, &mut indices);
        let at = |i: usize| (vertices[i].position, vertices[i].uv);
        assert_eq!(at(0), ([0., 100., 5.], [0.5, 1., 0.]));
        assert_eq!(at(1), ([0., 0., 5.], [0., 0., 0.]));
        assert_eq!(at(2), ([100., 100., 5.], [0.5, 1., 0.75]));
        assert_eq!(at(3), ([100., 0., 5.], [0., 0., 0.75]));
        assert_eq!(at(5), ([200., 0., 6.], [0., 0., 1.5]));
        assert_eq!(indices, [0, 1, 3, 0, 3, 2, 2, 3, 5, 2, 5, 4]);
        // A start on the last point is rejected, as the original returns.
        trigger.river_start = 5;
        let (mut vertices, mut indices) = (vec![], vec![]);
        river(&trigger, &mut vertices, &mut indices);
        assert!(vertices.is_empty() && indices.is_empty());
    }

    /// Local integration: both Tournament Desert water areas use installed INI
    /// settings and all three original surface/bubble/noise textures.
    #[test]
    fn tournament_desert_water_loads_settings_textures_and_shores() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let overrides = map_overrides(vfs, &map.path);
        let water = Water::load(&catalog, &overrides, vfs, &map.terrain);
        assert_eq!(water.polygons.polygons().len(), 2);
        // Tournament Desert's map.ini overrides both WaterTransparency depths.
        assert_eq!((water.depth, water.opacity), (8.0, 0.6));
        assert!(!water.vertices.is_empty() && !water.indices.is_empty());
        assert!(
            water
                .indices
                .iter()
                .all(|&i| (i as usize) < water.vertices.len())
        );
        for (name, image) in &water.textures {
            assert!(image.is_some(), "{name}");
        }
        assert!(water.soft && !water.additive);
        let shore = shoreline(
            &map.terrain,
            &map.terrain_texture.as_ref().unwrap().cell_flips,
            &water.polygons,
            water.depth * water.opacity,
        );
        assert!(!shore.is_empty());
        println!(
            "water: color {:?}, feather {}, depth {}, opacity {}, vertices {}, shore {}",
            water.color,
            water.feather,
            water.depth,
            water.opacity,
            water.vertices.len(),
            shore.len()
        );
    }
}
