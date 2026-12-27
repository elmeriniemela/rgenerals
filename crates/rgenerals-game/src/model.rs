//! Immutable presentation preparation shared by headless checks and GPU upload.
use rgenerals_assets::w3d::LoadedModel;
use wgpu::util::DeviceExt;
pub const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,6=>Float32x2,10=>Uint32,12=>Float32x4,13=>Float32x2];
pub const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![2=>Float32x3,3=>Float32x3,8=>Float32x3,9=>Float32x3,4=>Float32x3,5=>Float32,7=>Float32x3,11=>Uint32];
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    /// The vertex's mesh (sub-object) index, for the instance's hidden mask.
    mesh: u32,
    color: [f32; 4],
    detail_uv: [f32; 2],
    source: u32,
}
/// Typed mesh positions for headless checks, including copies for material passes.
#[cfg(test)]
pub fn mesh_positions(vertices: &[Vertex], mesh: usize) -> impl Iterator<Item = [f32; 3]> + '_ {
    vertices
        .iter()
        .filter(move |v| v.mesh as usize == mesh)
        .map(|v| v.position)
}
const BUFFER_LAYOUTS: [wgpu::VertexBufferLayout<'static>; 2] = [
    wgpu::VertexBufferLayout {
        array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &VERTEX_ATTRIBUTES,
    },
    wgpu::VertexBufferLayout {
        array_stride: size_of::<crate::terrain::Instance>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &INSTANCE_ATTRIBUTES,
    },
];
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Batch {
    pub indices: std::ops::Range<u32>,
    pub texture: Option<usize>,
    pub detail_texture: Option<usize>,
    pub diffuse: [f32; 4],
    pub emissive: [f32; 4],
    pub ambient: [f32; 4],
    pub specular: [f32; 4],
    pub mapper: rgenerals_assets::w3d::TextureMapper,
    pub texture_attributes: u16,
    pub detail_mapper: rgenerals_assets::w3d::TextureMapper,
    pub detail_texture_attributes: u16,
    pub detail_color: u8,
    pub detail_alpha: u8,
    pub unlit: bool,
    /// PriGradient GRADIENT_ADD on a textured stage: D3DTOP_ADD of the texture and
    /// the lit color (alpha still modulated).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gradient_add: bool,
    pub vertex_colors: bool,
    pub specular_enabled: bool,
    pub additive: bool,
    pub muzzle: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub alpha_blended: bool,
    pub depth_write: bool,
    pub depth_compare: u8,
    pub source_blend: u8,
    pub destination_blend: u8,
    pub two_sided: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub alpha_test: bool,
    /// A `HOUSECOLOR` mesh, whose material takes the owner's color.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub house: bool,
}
#[derive(Clone, serde::Serialize)]
pub struct Plan {
    pub center: [f32; 3],
    pub radius: f32,
    #[serde(skip)]
    pub vertices: Vec<Vertex>,
    #[serde(skip)]
    pub indices: Vec<u32>,
    pub batches: Vec<Batch>,
}
pub fn write_pose(vertices: &mut [Vertex], pose: &rgenerals_assets::w3d::animation::Pose) {
    for vertex in vertices {
        let mesh = &pose.meshes[vertex.mesh as usize];
        let p = mesh.positions[vertex.source as usize];
        let n = mesh.normals[vertex.source as usize];
        vertex.position = if mesh.visible {
            [p[0], p[2], p[1]]
        } else {
            [0.0; 3]
        };
        vertex.normal = [n[0], n[2], n[1]];
    }
}

/// Typed mesh UVs for headless checks.
#[cfg(test)]
pub fn mesh_uvs(vertices: &[Vertex], mesh: usize) -> impl Iterator<Item = [f32; 2]> + '_ {
    vertices
        .iter()
        .filter(move |v| v.mesh as usize == mesh)
        .map(|v| v.uv)
}
/// A sentinel position no sampled pose writes.
#[cfg(test)]
pub fn unpose(vertices: &mut [Vertex]) {
    for vertex in vertices {
        vertex.position = [f32::MAX; 3];
    }
}
/// Degenerate the hidden mesh's triangles within this actor's vertex region. Unlike
/// the static instance mask this has no mesh-count limit; write_pose restores them.
pub fn apply_visibility(vertices: &mut [Vertex], hidden: &[bool]) {
    for vertex in vertices {
        if hidden.get(vertex.mesh as usize).copied().unwrap_or(false) {
            vertex.position = [0.0; 3];
        }
    }
}
/// The material override's `customUVOffset` of one mesh within an actor's region:
/// its UVs are the plan's, shifted by `delta` texture widths.
pub fn offset_uvs(vertices: &mut [Vertex], base: &[Vertex], mesh: u32, delta: [f32; 2]) {
    for (vertex, base) in vertices.iter_mut().zip(base) {
        if vertex.mesh == mesh {
            vertex.uv = [base.uv[0] + delta[0], base.uv[1] + delta[1]];
        }
    }
}
/// `LinearOffsetTextureMapperClass::Set_UV_Offset_Delta(0, 0)` on a mesh's shared
/// materials: its batches no longer scroll with time.
pub fn stop_scrolling(plan: &mut Plan, mesh: u32) {
    for batch in &mut plan.batches {
        let first = plan.indices.get(batch.indices.start as usize);
        if first.is_some_and(|&i| plan.vertices[i as usize].mesh == mesh) {
            batch.mapper.rate = [0.0; 2];
        }
    }
}
pub fn prepare(model: &LoadedModel) -> Plan {
    let mut out = Plan {
        center: [0.0; 3],
        radius: 0.0,
        vertices: vec![],
        indices: vec![],
        batches: vec![],
    };
    for (mesh_index, mesh) in model.meshes.iter().enumerate() {
        // Each pass can have different UV/color arrays. Source indices let every
        // copy follow the same animated mesh without changing pass data.
        let passes: Vec<_> = mesh.material.as_ref().map_or_else(
            || vec![None],
            |m| std::iter::once(m).chain(&m.passes).map(Some).collect(),
        );
        let short = mesh.name.split_once('.').map_or(&*mesh.name, |(_, m)| m);
        let house = short
            .get(..10)
            .is_some_and(|p| p.eq_ignore_ascii_case("HOUSECOLOR"));
        for material in passes {
            let base = out.vertices.len() as u32;
            for (i, (p, n)) in mesh.positions.iter().zip(&mesh.normals).enumerate() {
                out.vertices.push(Vertex {
                    position: [p[0], p[2], p[1]],
                    normal: [n[0], n[2], n[1]],
                    uv: material.map_or([0.0; 2], |m| m.uvs[i]),
                    detail_uv: material.map_or([0.0; 2], |m| m.detail_uvs[i]),
                    mesh: mesh_index as u32,
                    source: i as u32,
                    color: material
                        .and_then(|m| m.colors.get(i))
                        .map_or([1.0; 4], |c| c.map(|v| f32::from(v) / 255.0)),
                });
            }
            let mut first = 0;
            while first < mesh.triangles.len() {
                let texture = |i, detail| {
                    material.and_then(|m| {
                        let ids = if detail {
                            &m.detail_triangle_texture_ids
                        } else {
                            &m.triangle_texture_ids
                        };
                        ids.get(i)
                            .and_then(|&id| mesh.texture_indices.get(id))
                            .copied()
                    })
                };
                let key = |i| {
                    material.as_ref().map(|m| {
                        (
                            m.triangle_material_ids.get(i).copied().unwrap_or(0),
                            m.triangle_shader_ids.get(i).copied().unwrap_or(0),
                        )
                    })
                };
                let tex = texture(first, false);
                let detail_tex = texture(first, true);
                let run_key = key(first);
                let mut end = first + 1;
                while end < mesh.triangles.len()
                    && texture(end, false) == tex
                    && texture(end, true) == detail_tex
                    && key(end) == run_key
                {
                    end += 1;
                }
                let start = out.indices.len() as u32;
                for tri in &mesh.triangles[first..end] {
                    out.indices.extend(tri.map(|i| base + i));
                }
                let mut diffuse = [1.0; 4];
                let mut emissive = [0.0; 4];
                let mut ambient = [1.0; 4];
                let mut specular = [0.0; 4];
                let mut mapper = Default::default();
                let mut detail_mapper = Default::default();
                let mut shader = None;
                if let Some(m) = material {
                    let (mi, si) = run_key.unwrap();
                    shader = Some(m.shaders.get(si).unwrap_or(&m.shader));
                    let style = m.styles.get(mi);
                    mapper = style.map_or(m.mapper, |s| s.mapper);
                    detail_mapper = style.map_or(m.detail_mapper, |s| s.detail_mapper);
                    specular[3] = style.map_or(m.shininess, |s| s.shininess);
                    for i in 0..3 {
                        ambient[i] =
                            f32::from(style.map_or(m.ambient[i], |s| s.ambient[i])) / 255.0;
                        specular[i] =
                            f32::from(style.map_or(m.specular[i], |s| s.specular[i])) / 255.0;
                        diffuse[i] =
                            f32::from(style.map_or(m.diffuse[i], |s| s.diffuse[i])) / 255.0;
                        emissive[i] =
                            f32::from(style.map_or(m.emissive[i], |s| s.emissive[i])) / 255.0;
                    }
                    diffuse[3] = style.map_or(m.opacity, |s| s.opacity);
                }
                let tex = tex.filter(|_| shader.is_none_or(|s| s[8] != 0));
                let attrs = |detail| {
                    material
                        .and_then(|m| {
                            let ids = if detail {
                                &m.detail_triangle_texture_ids
                            } else {
                                &m.triangle_texture_ids
                            };
                            ids.get(first)
                                .and_then(|i| m.texture_attributes.get(*i))
                                .copied()
                        })
                        .unwrap_or(0)
                };
                out.batches.push(Batch {
                    indices: start..out.indices.len() as u32,
                    texture: tex,
                    detail_texture: detail_tex.filter(|_| tex.is_some()),
                    detail_mapper,
                    detail_texture_attributes: attrs(true),
                    detail_color: shader.map_or(0, |s| s[9]),
                    detail_alpha: shader.map_or(0, |s| s[10]),
                    unlit: tex.is_some() && shader.is_some_and(|s| s[5] == 0),
                    gradient_add: tex.is_some() && shader.is_some_and(|s| s[5] == 2),
                    diffuse,
                    emissive,
                    ambient,
                    specular,
                    mapper,
                    texture_attributes: attrs(false),
                    vertex_colors: material.is_some_and(|m| !m.colors.is_empty()),
                    specular_enabled: shader.is_some_and(|s| s[6] != 0),
                    muzzle: mesh.name.to_ascii_uppercase().contains("MUZZLEFX"),
                    additive: shader.is_some_and(|s| s[7] == 1 && s[3] == 1),
                    alpha_blended: shader.is_some_and(|s| s[7] == 2 && s[3] == 5),
                    depth_write: shader.is_none_or(|s| s[1] != 0),
                    depth_compare: shader.map_or(3, |s| s[0]),
                    source_blend: shader.map_or(1, |s| s[7]),
                    destination_blend: shader.map_or(0, |s| s[3]),
                    two_sided: mesh.attributes & 0x2000 != 0,
                    alpha_test: shader.is_some_and(|s| s[12] != 0),
                    house,
                });
                first = end;
            }
        }
    }
    let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for v in &out.vertices {
        for i in 0..3 {
            min[i] = min[i].min(v.position[i]);
            max[i] = max[i].max(v.position[i]);
        }
    }
    if !out.vertices.is_empty() {
        out.center = std::array::from_fn(|i| (min[i] + max[i]) * 0.5);
    }
    out.radius = out
        .vertices
        .iter()
        .map(|v| {
            (0..3)
                .map(|i| (v.position[i] - out.center[i]).powi(2))
                .sum::<f32>()
                .sqrt()
        })
        .fold(0.0, f32::max);
    // Opaque geometry precedes blended geometry; preserve original order within each class.
    // Preserve face order within each original contiguous texture run.
    out.batches.sort_by_key(|b| {
        (
            b.source_blend != 1 || b.destination_blend != 0,
            b.alpha_blended,
        )
    });
    out
}
/// Shared indices/materials with either one shared or one vertex region per actor;
/// per-actor regions skip parked (off-screen placeholder) instances.
/// Each independently posed instance draws its own region; `sees` culls those the
/// camera cannot see (W3D's view-frustum culling of render objects).
pub fn pose_draws(
    vertices: u32,
    instances: &[crate::terrain::Instance],
    independent: bool,
    sees: impl Fn(&crate::terrain::Instance) -> bool,
) -> Vec<(i32, std::ops::Range<u32>)> {
    if independent {
        (0..instances.len() as u32)
            .filter(|&i| instances[i as usize].position[1] != crate::terrain::PARKED)
            .filter(|&i| sees(&instances[i as usize]))
            .map(|i| ((i * vertices) as i32, i..i + 1))
            .collect()
    } else if instances.is_empty() {
        vec![]
    } else {
        vec![(0, 0..instances.len() as u32)]
    }
}
/// The uploaded instances: each object as given (skipped while a translucent or
/// heat-only copy stands in), then its translucent copy (W3DScene's
/// ERF_IS_TRANSLUCENT for an effective opacity below 1) and its heat vision copy
/// (a nonzero second material pass opacity).
pub fn stealth_copies(
    instances: &[crate::terrain::Instance],
) -> (Vec<crate::terrain::Instance>, Vec<(usize, u32, u32)>) {
    let mut all = instances.to_vec();
    let mut copies = vec![];
    for (i, instance) in instances.iter().enumerate() {
        let [clear, heat, only, _] = instance.look;
        if clear <= 0.0 && heat <= 0.0 {
            continue;
        }
        if clear > 0.0 || only > 0.5 {
            all[i].look[3] = 1.0;
        }
        if clear > 0.0 && clear < 1.0 && only < 0.5 {
            copies.push((0, i as u32, all.len() as u32));
            let mut copy = *instance;
            copy.look = [clear, 0.0, 0.0, 2.0];
            all.push(copy);
        }
        if heat > 0.0 {
            copies.push((1, i as u32, all.len() as u32));
            let mut copy = *instance;
            copy.look = [0.0, heat, 0.0, 3.0];
            all.push(copy);
        }
    }
    (all, copies)
}
/// The renderer and headless material checks share the exact upload contract.
fn material_uniform(batch: &Batch, recolorable: impl Fn(usize) -> bool) -> [[f32; 4]; 13] {
    let grid = |m: rgenerals_assets::w3d::TextureMapper| {
        [
            m.grid.width as f32,
            m.grid.last_frame as f32,
            m.grid.first_frame as f32,
            m.grid.period_ms as f32,
        ]
    };
    [
        batch.diffuse,
        batch.emissive,
        [
            if batch.muzzle { 1.0 } else { 0.0 },
            if batch.alpha_test { 96.0 / 255.0 } else { 0.0 },
            if batch.house { 1.0 } else { 0.0 },
            if batch.texture.is_some_and(&recolorable) {
                1.0
            } else {
                0.0
            },
        ],
        batch.ambient,
        batch.specular,
        [
            batch.mapper.scale[0],
            batch.mapper.scale[1],
            batch.mapper.offset[0],
            batch.mapper.offset[1],
        ],
        [
            batch.mapper.rate[0],
            batch.mapper.rate[1],
            batch.mapper.kind as f32,
            if batch.mapper.clamp { 1.0 } else { 0.0 },
        ],
        [
            if batch.vertex_colors { 1.0 } else { 0.0 },
            if batch.specular_enabled { 1.0 } else { 0.0 },
            if batch.additive { 1.0 } else { 0.0 },
            // PriGradient: 0 MODULATE, 1 DISABLE (unlit), 2 ADD.
            if batch.unlit {
                1.0
            } else if batch.gradient_add {
                2.0
            } else {
                0.0
            },
        ],
        [
            batch.detail_mapper.scale[0],
            batch.detail_mapper.scale[1],
            batch.detail_mapper.offset[0],
            batch.detail_mapper.offset[1],
        ],
        [
            batch.detail_mapper.rate[0],
            batch.detail_mapper.rate[1],
            batch.detail_mapper.kind as f32,
            if batch.detail_mapper.clamp { 1.0 } else { 0.0 },
        ],
        [
            f32::from(batch.detail_color),
            f32::from(batch.detail_alpha),
            if batch.detail_texture.is_some() {
                1.0
            } else {
                0.0
            },
            if batch.detail_texture.is_some_and(&recolorable) {
                1.0
            } else {
                0.0
            },
        ],
        grid(batch.mapper),
        grid(batch.detail_mapper),
    ]
}

// @generated from WW3D2/shader.h SrcBlendFuncType, DstBlendFuncType and DepthCompareType.
const SOURCE_BLEND: [wgpu::BlendFactor; 4] = [
    wgpu::BlendFactor::Zero,
    wgpu::BlendFactor::One,
    wgpu::BlendFactor::SrcAlpha,
    wgpu::BlendFactor::OneMinusSrcAlpha,
];
const DESTINATION_BLEND: [wgpu::BlendFactor; 6] = [
    wgpu::BlendFactor::Zero,
    wgpu::BlendFactor::One,
    wgpu::BlendFactor::Src,
    wgpu::BlendFactor::OneMinusSrc,
    wgpu::BlendFactor::SrcAlpha,
    wgpu::BlendFactor::OneMinusSrcAlpha,
];
const DEPTH_COMPARE: [wgpu::CompareFunction; 8] = [
    wgpu::CompareFunction::Never,
    wgpu::CompareFunction::Less,
    wgpu::CompareFunction::Equal,
    wgpu::CompareFunction::LessEqual,
    wgpu::CompareFunction::Greater,
    wgpu::CompareFunction::NotEqual,
    wgpu::CompareFunction::GreaterEqual,
    wgpu::CompareFunction::Always,
];

/// Only states used by this model (and its stealth copies) need GPU pipelines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct PipelineKey {
    source: u8,
    destination: u8,
    depth: u8,
    depth_write: bool,
    two_sided: bool,
}
impl PipelineKey {
    fn new(batch: &Batch) -> Self {
        Self {
            source: batch.source_blend,
            destination: batch.destination_blend,
            depth: batch.depth_compare,
            depth_write: batch.depth_write,
            two_sided: batch.two_sided,
        }
    }
    fn copies(self, additive: bool) -> [Self; 2] {
        [
            if additive {
                self
            } else {
                Self {
                    source: 2,
                    destination: 5,
                    depth: 3,
                    ..self
                }
            },
            Self {
                source: 1,
                destination: 1,
                depth: 3,
                depth_write: false,
                ..self
            },
        ]
    }
    fn blend(self) -> Option<wgpu::BlendState> {
        if self.source == 1 && self.destination == 0 {
            return None;
        }
        let destination = DESTINATION_BLEND[self.destination as usize];
        Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: SOURCE_BLEND[self.source as usize],
                dst_factor: destination,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: SOURCE_BLEND[self.source as usize],
                dst_factor: match destination {
                    wgpu::BlendFactor::Src => wgpu::BlendFactor::SrcAlpha,
                    wgpu::BlendFactor::OneMinusSrc => wgpu::BlendFactor::OneMinusSrcAlpha,
                    other => other,
                },
                operation: wgpu::BlendOperation::Add,
            },
        })
    }
}
struct Draw {
    pipeline: usize,
    /// The translucent and heat vision copies' pipelines.
    copies: [usize; 2],
    bind: wgpu::BindGroup,
    indices: std::ops::Range<u32>,
}
pub struct Gpu {
    pipelines: Vec<wgpu::RenderPipeline>,
    /// An occludee model's pipelines by the same index for a translucent occludee's
    /// stencil-only pass (empty for other models).
    stencil_only: Vec<wgpu::RenderPipeline>,
    /// The behind-building role its pipelines write to the stencil.
    pub occlusion: u32,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    pub instances: wgpu::Buffer,
    draws: Vec<Draw>,
    vertex_count: u32,
    /// The bind pose's bounding sphere (model space).
    bounds: ([f32; 3], f32),
    vertex_capacity: usize,
    uploads: Uploads,
    /// Each translucent (0) and heat vision (1) copy: its object's instance, the copy's.
    copies: Vec<(usize, u32, u32)>,
}
/// A frame's buffer writes, sub-allocated from one reused staging belt and copied by
/// the frame's encoder (a `Queue::write_buffer` creates a staging buffer per call).
pub struct Writer<'a> {
    pub belt: &'a mut wgpu::util::StagingBelt,
    pub encoder: &'a mut wgpu::CommandEncoder,
}
impl Writer<'_> {
    pub fn write(&mut self, target: &wgpu::Buffer, offset: wgpu::BufferAddress, data: &[u8]) {
        let Some(size) = wgpu::BufferSize::new(data.len() as u64) else {
            return;
        };
        self.belt
            .write_buffer(self.encoder, target, offset, size)
            .copy_from_slice(data);
    }
}
/// What one model's vertex and instance buffers hold: decides the writes a frame
/// needs without a GPU (the renderer and headless frame budgets share it).
#[derive(Default)]
pub struct Uploads {
    /// The vertices last written, so unchanged pose regions are not written again.
    vertices: Vec<Vertex>,
    /// The pose revision last written; an unchanged one skips even the comparison.
    revision: Option<u64>,
    /// The instances last written.
    instances: Vec<crate::terrain::Instance>,
}
/// Pose upload granularity in vertices: finer blocks write fewer bytes in more writes.
const POSE_BLOCK: usize = 128;
impl Uploads {
    pub fn new(vertices: &[Vertex]) -> Self {
        Self {
            vertices: vertices.to_vec(),
            ..Default::default()
        }
    }
    /// The vertex ranges of this pose to write: the `POSE_BLOCK`-vertex blocks that
    /// differ from the last write (an idling building moves only a few parts), none
    /// when `revision` equals the last written one. `regions` gives each
    /// `region`-vertex region's revision: only those newer than the last written
    /// revision are compared (none given: all are).
    pub fn pose(
        &mut self,
        vertices: &[Vertex],
        revision: Option<u64>,
        (regions, region): (&[u64], usize),
    ) -> Vec<std::ops::Range<usize>> {
        if revision.is_some() && revision == self.revision {
            return vec![];
        }
        let since = self.revision;
        self.revision = revision;
        self.vertices.truncate(vertices.len());
        let kept = self.vertices.len();
        let ranges = match since {
            Some(since) if region > 0 && regions.len() * region >= vertices.len() => {
                let mut ranges: Vec<std::ops::Range<usize>> = vec![];
                for (i, _) in regions.iter().enumerate().filter(|(_, r)| **r > since) {
                    let within = i * region..((i + 1) * region).min(vertices.len());
                    for r in changed_regions_within(&self.vertices, vertices, POSE_BLOCK, within) {
                        // A block straddling two regions comes from both.
                        match ranges.last_mut() {
                            Some(last) if last.end >= r.start => last.end = last.end.max(r.end),
                            _ => ranges.push(r),
                        }
                    }
                }
                ranges
            }
            _ => changed_regions(&self.vertices, vertices, POSE_BLOCK),
        };
        for range in &ranges {
            let end = range.end.min(kept);
            if range.start < end {
                self.vertices[range.start..end].copy_from_slice(&vertices[range.start..end]);
            }
        }
        self.vertices.extend_from_slice(&vertices[kept..]);
        ranges
    }
    /// The vertices last written.
    #[cfg(test)]
    pub fn written(&self) -> &[Vertex] {
        &self.vertices
    }
    /// Whether `instances` differ from the last written ones (then recorded).
    pub fn instances(&mut self, instances: &[crate::terrain::Instance]) -> bool {
        let changed = bytemuck::cast_slice::<_, u8>(instances)
            != bytemuck::cast_slice::<_, u8>(&self.instances);
        if changed {
            self.instances.clear();
            self.instances.extend_from_slice(instances);
        }
        changed
    }
}
/// What one map's models share on the GPU: the material layouts, each pipeline
/// state and each texture with its house color layers, built once instead of per
/// model (a map's thousands of models would otherwise take seconds to upload).
#[derive(Default)]
pub struct Shared {
    layouts: Option<(wgpu::BindGroupLayout, wgpu::PipelineLayout)>,
    pipelines: std::collections::HashMap<(PipelineKey, u32), wgpu::RenderPipeline>,
    textures: std::collections::HashMap<TextureKey, wgpu::TextureView>,
}
/// A texture's file, its name's recoloring and its house color layer count.
type TextureKey = (String, String, Option<String>, [u32; 2], usize, usize);
impl Gpu {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        layouts: (&wgpu::BindGroupLayout, &wgpu::BindGroupLayout),
        shader: &wgpu::ShaderModule,
        shared: &mut Shared,
        model_plan: (&LoadedModel, &Plan),
        // The player colors and the template's behind-building role.
        house_occlusion: (&[[f32; 3]], u32),
    ) -> Self {
        let (model, plan) = model_plan;
        let (house_colors, occlusion) = house_occlusion;
        // flushOccludedObjectsIntoStencil: occludees replace the stencil with their
        // player color index where they pass the depth test, then potential occluders
        // set the MSB where they do.
        let write = match occlusion {
            crate::terrain::OCCLUDER => 0x80,
            crate::terrain::OCCLUDEE => 0xff,
            _ => 0,
        };
        let replace = wgpu::StencilFaceState {
            compare: wgpu::CompareFunction::Always,
            fail_op: wgpu::StencilOperation::Keep,
            depth_fail_op: wgpu::StencilOperation::Keep,
            pass_op: wgpu::StencilOperation::Replace,
        };
        let stencil = wgpu::StencilState {
            front: replace,
            back: replace,
            read_mask: 0xff,
            write_mask: write,
        };
        // A translucent occludee: STENCILFUNC NEVER with STENCILFAIL REPLACE writes its
        // color index wherever it covers, whatever the depth, and no color or depth.
        let never = wgpu::StencilFaceState {
            compare: wgpu::CompareFunction::Never,
            fail_op: wgpu::StencilOperation::Replace,
            depth_fail_op: wgpu::StencilOperation::Keep,
            pass_op: wgpu::StencilOperation::Keep,
        };
        let stencil_only = wgpu::StencilState {
            front: never,
            back: never,
            read_mask: 0xff,
            write_mask: 0xff,
        };
        let (texture_layout, layout) = shared.layouts.get_or_insert_with(|| {
            let texture_layout =
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("stock model material layout"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2Array,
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
                        wgpu::BindGroupLayoutEntry {
                            binding: 2,
                            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: wgpu::BufferSize::new(208),
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::VERTEX,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Storage { read_only: true },
                                has_dynamic_offset: false,
                                min_binding_size: wgpu::BufferSize::new(336),
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 4,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2Array,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 5,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                    ],
                });
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("stock material pipeline layout"),
                bind_group_layouts: &[Some(layouts.0), Some(&texture_layout), Some(layouts.1)],
                immediate_size: 0,
            });
            (texture_layout, layout)
        });
        let (texture_layout, layout) = (texture_layout.clone(), layout.clone());
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("model instances and object light environments"),
            size: (4096 * size_of::<crate::terrain::Instance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX
                | wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let keys: std::collections::BTreeSet<_> = plan
            .batches
            .iter()
            .flat_map(|batch| {
                let key = PipelineKey::new(batch);
                let copies = key.copies(batch.additive);
                [key, copies[0], copies[1]]
            })
            .collect();
        let pipeline_indices: std::collections::BTreeMap<_, _> = keys
            .iter()
            .copied()
            .enumerate()
            .map(|(index, key)| (key, index))
            .collect();
        let made = |key: PipelineKey, stencil: &wgpu::StencilState, colors: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("stock model material pass"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vs_model"),
                    compilation_options: Default::default(),
                    buffers: &BUFFER_LAYOUTS,
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: if key.two_sided {
                        None
                    } else {
                        Some(wgpu::Face::Back)
                    },
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: crate::terrain::DEPTH_FORMAT,
                    depth_write_enabled: Some(key.depth_write && colors),
                    depth_compare: Some(DEPTH_COMPARE[key.depth as usize]),
                    stencil: stencil.clone(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some("fs_model"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: key.blend(),
                        write_mask: if colors {
                            wgpu::ColorWrites::COLOR
                        } else {
                            wgpu::ColorWrites::empty()
                        },
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipelines = keys
            .iter()
            .map(|&key| {
                (shared.pipelines.entry((key, write)))
                    .or_insert_with(|| made(key, &stencil, true))
                    .clone()
            })
            .collect();
        // Cached apart from the 8-bit stencil write masks.
        const STENCIL_ONLY: u32 = 0x100;
        let stencil_only = if occlusion == crate::terrain::OCCLUDEE {
            keys.iter()
                .map(|&key| {
                    (shared.pipelines.entry((key, STENCIL_ONLY)))
                        .or_insert_with(|| made(key, &stencil_only, false))
                        .clone()
                })
                .collect()
        } else {
            vec![]
        };
        let upload = |layers: &[rgenerals_assets::texture::Image]| {
            let image = &layers[0];
            let bytes: Vec<u8> = layers
                .iter()
                .flat_map(|image| {
                    std::iter::once(&image.rgba)
                        .chain(&image.lower_mips)
                        .flatten()
                        .copied()
                })
                .collect();
            device
                .create_texture_with_data(
                    queue,
                    &wgpu::TextureDescriptor {
                        label: Some("model mip chain and house color layers"),
                        size: wgpu::Extent3d {
                            width: image.width,
                            height: image.height,
                            depth_or_array_layers: layers.len() as u32,
                        },
                        mip_level_count: 1 + image.lower_mips.len() as u32,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    },
                    wgpu::util::TextureDataOrder::LayerMajor,
                    &bytes,
                )
                .create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    ..Default::default()
                })
        };
        let recolorable = |name: &str| {
            name.get(..4)
                .is_some_and(|p| p.eq_ignore_ascii_case("ZHCA") || p.eq_ignore_ascii_case("ZHCD"))
        };
        let textures: Vec<_> = model
            .textures
            .iter()
            .map(|t| {
                let key = (
                    t.path.clone(),
                    t.requested_name.to_ascii_lowercase(),
                    t.sha256.clone(),
                    [t.image.width, t.image.height],
                    t.image.lower_mips.len(),
                    house_colors.len(),
                );
                if let Some(view) = shared.textures.get(&key) {
                    return view.clone();
                }
                let mut layers = vec![t.image.clone()];
                if recolorable(&t.requested_name) {
                    // All layers share the full mip chain, regenerated after recoloring.
                    layers[0].generate_mips();
                    layers.extend(
                        house_colors
                            .iter()
                            .map(|c| t.image.recolored(&t.requested_name, *c)),
                    );
                }
                let view = upload(&layers);
                shared.textures.insert(key, view.clone());
                view
            })
            .collect();
        let white = upload(&[rgenerals_assets::texture::Image {
            width: 1,
            height: 1,
            rgba: vec![255; 4],
            lower_mips: vec![],
            format: "RGBA",
            stored_mip_count: 1,
            decoded_mip_count: 1,
        }]);
        let draws = plan
            .batches
            .iter()
            .map(|batch| {
                // A diagnostic effect gate is separate from opacity: ONE+ONE still
                // contributes RGB when material opacity is zero.
                let data =
                    material_uniform(batch, |i| recolorable(&model.textures[i].requested_name));
                let sampler = |attrs: u16| {
                    device.create_sampler(&wgpu::SamplerDescriptor {
                        label: Some("W3D model texture filtering"),
                        address_mode_u: if attrs & 8 != 0 {
                            wgpu::AddressMode::ClampToEdge
                        } else {
                            wgpu::AddressMode::Repeat
                        },
                        address_mode_v: if attrs & 16 != 0 {
                            wgpu::AddressMode::ClampToEdge
                        } else {
                            wgpu::AddressMode::Repeat
                        },
                        mag_filter: wgpu::FilterMode::Linear,
                        min_filter: wgpu::FilterMode::Linear,
                        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
                        lod_max_clamp: if attrs & 4 != 0 {
                            0.0
                        } else {
                            match attrs & 0xc0 {
                                0x40 => 1.0,
                                0x80 => 2.0,
                                0xc0 => 3.0,
                                _ => 32.0,
                            }
                        },
                        ..Default::default()
                    })
                };
                let diffuse_sampler = sampler(batch.texture_attributes);
                let detail_sampler = sampler(batch.detail_texture_attributes);
                let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("stock diffuse/emissive/opacity"),
                    contents: bytemuck::cast_slice(&data),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
                let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("stock texture binding"),
                    layout: &texture_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(
                                batch.texture.map_or(&white, |i| &textures[i]),
                            ),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&diffuse_sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: uniform.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: instances.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::TextureView(
                                batch.detail_texture.map_or(&white, |i| &textures[i]),
                            ),
                        },
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: wgpu::BindingResource::Sampler(&detail_sampler),
                        },
                    ],
                });
                let key = PipelineKey::new(batch);
                Draw {
                    pipeline: pipeline_indices[&key],
                    // W3DScene's alpha override and untextured heat-only pass.
                    copies: key.copies(batch.additive).map(|key| pipeline_indices[&key]),
                    bind,
                    indices: batch.indices.clone(),
                }
            })
            .collect();
        Self {
            pipelines,
            stencil_only,
            occlusion,
            draws,
            vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("stock posed vertices with original UV"),
                contents: bytemuck::cast_slice(&plan.vertices),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            }),
            vertex_count: plan.vertices.len() as u32,
            bounds: (plan.center, plan.radius),
            vertex_capacity: plan.vertices.len(),
            uploads: Uploads::new(&plan.vertices),
            indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("stock material triangles"),
                contents: bytemuck::cast_slice(&plan.indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            instances,
            copies: vec![],
        }
    }
    pub fn vertex_count(&self) -> usize {
        self.vertex_count as usize
    }
    /// Writes the instances unless they equal the last written ones.
    pub fn update_instances(
        &mut self,
        writer: &mut Writer<'_>,
        instances: &[crate::terrain::Instance],
    ) {
        let (all, copies) = stealth_copies(instances);
        self.copies = copies;
        assert!(all.len() <= 4096, "scenario instance limit");
        if self.uploads.instances(&all) {
            writer.write(&self.instances, 0, bytemuck::cast_slice(&all));
        }
    }
    /// Writes the pose regions (one model's vertices each) that differ from the last
    /// upload; an unchanged pose costs a comparison, not a GPU transfer. A `revision`
    /// equal to the last uploaded one means the vertices did not change.
    pub fn update_pose(
        &mut self,
        device: &wgpu::Device,
        writer: &mut Writer<'_>,
        vertices: &[Vertex],
        revision: Option<u64>,
        regions: (&[u64], usize),
    ) {
        let ranges = self.uploads.pose(vertices, revision, regions);
        if vertices.len() > self.vertex_capacity {
            self.vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("independent actor pose regions"),
                contents: bytemuck::cast_slice(vertices),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            });
            self.vertex_capacity = vertices.len();
            return;
        }
        for range in ranges {
            let offset = (range.start * size_of::<Vertex>()) as wgpu::BufferAddress;
            let new = &vertices[range];
            writer.write(&self.vertices, offset, bytemuck::cast_slice(new));
        }
    }
    /// Animation can reach past the bind pose's sphere; cull with twice its radius.
    pub fn sees(&self, i: &crate::terrain::Instance, camera: &crate::terrain::Camera) -> bool {
        let (center, radius) = self.bounds;
        let at = std::array::from_fn(|k| {
            i.position[k] + (0..3).map(|j| i.rotation[j][k] * center[j]).sum::<f32>()
        });
        let scale = (i.rotation.iter())
            .map(|c| (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt())
            .fold(0.0, f32::max);
        camera.sees(at, 2.0 * radius * scale)
    }
    /// `flushTranslucentObjects` after the opaque scene: the translucent copies with
    /// their alpha override, then the heat vision passes.
    pub fn draw_copies(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        instances: &[crate::terrain::Instance],
        independent: bool,
        camera: &crate::terrain::Camera,
    ) {
        let copies: Vec<_> = self
            .copies
            .iter()
            .filter(|(_, source, _)| {
                instances.get(*source as usize).is_some_and(|i| {
                    i.position[1] != crate::terrain::PARKED && self.sees(i, camera)
                })
            })
            .collect();
        if copies.is_empty() {
            return;
        }
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for kind in 0..2 {
            for draw in &self.draws {
                pass.set_pipeline(&self.pipelines[draw.copies[kind]]);
                pass.set_bind_group(1, &draw.bind, &[]);
                for &&(k, source, copy) in &copies {
                    if k == kind {
                        let base = if independent {
                            (source * self.vertex_count) as i32
                        } else {
                            0
                        };
                        pass.draw_indexed(draw.indices.clone(), base, copy..copy + 1);
                    }
                }
            }
        }
    }
    /// flushOccludedObjectsIntoStencil's translucent occludees: the translucent copies
    /// of the instances `keep` accepts, into the stencil only.
    pub fn draw_translucent_stencil(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        instances: &[crate::terrain::Instance],
        independent: bool,
        camera: &crate::terrain::Camera,
        keep: impl Fn(&crate::terrain::Instance) -> bool,
    ) {
        if self.stencil_only.is_empty() {
            return;
        }
        let copies: Vec<_> = (self.copies.iter())
            .filter(|(kind, source, _)| {
                *kind == 0
                    && instances.get(*source as usize).is_some_and(|i| {
                        i.position[1] != crate::terrain::PARKED && keep(i) && self.sees(i, camera)
                    })
            })
            .collect();
        if copies.is_empty() {
            return;
        }
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for draw in &self.draws {
            pass.set_pipeline(&self.stencil_only[draw.copies[0]]);
            pass.set_bind_group(1, &draw.bind, &[]);
            for &&(_, source, copy) in &copies {
                let base = if independent {
                    (source * self.vertex_count) as i32
                } else {
                    0
                };
                pass.draw_indexed(draw.indices.clone(), base, copy..copy + 1);
            }
        }
    }
    /// Draws `instances` (a prefix of the uploaded ones); records nothing without any.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        instances: &[crate::terrain::Instance],
        independent: bool,
        camera: &crate::terrain::Camera,
    ) {
        self.draw_where(pass, instances, independent, camera, |_| true);
    }
    /// `draw` of only the instances `keep` accepts (W3DScene's occlusion lists).
    pub fn draw_where(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        instances: &[crate::terrain::Instance],
        independent: bool,
        camera: &crate::terrain::Camera,
        keep: impl Fn(&crate::terrain::Instance) -> bool,
    ) {
        let mut draws = vec![];
        for (base, range) in pose_draws(self.vertex_count, instances, independent, |i| {
            self.sees(i, camera)
        }) {
            let mut start = None;
            for i in range.clone() {
                match (keep(&instances[i as usize]), start) {
                    (true, None) => start = Some(i),
                    (false, Some(s)) => {
                        draws.push((base, s..i));
                        start = None;
                    }
                    _ => {}
                }
            }
            if let Some(s) = start {
                draws.push((base, s..range.end));
            }
        }
        if draws.is_empty() {
            return;
        }
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for draw in &self.draws {
            pass.set_pipeline(&self.pipelines[draw.pipeline]);
            pass.set_bind_group(1, &draw.bind, &[]);
            for (base, instances) in &draws {
                pass.draw_indexed(draw.indices.clone(), *base, instances.clone());
            }
        }
    }
}

/// Vertex ranges of `region`-sized blocks where `new` differs from `old` (or extends
/// past it), adjacent blocks merged.
fn changed_regions(old: &[Vertex], new: &[Vertex], region: usize) -> Vec<std::ops::Range<usize>> {
    changed_regions_within(old, new, region, 0..new.len())
}
/// `changed_regions` of the blocks overlapping `within` (blocks stay aligned to
/// `region`, so the writes match comparing everything).
fn changed_regions_within(
    old: &[Vertex],
    new: &[Vertex],
    region: usize,
    within: std::ops::Range<usize>,
) -> Vec<std::ops::Range<usize>> {
    let region = region.max(1);
    let mut ranges: Vec<std::ops::Range<usize>> = vec![];
    let first = within.start - within.start % region;
    for start in (first..within.end).step_by(region) {
        let end = (start + region).min(new.len());
        let same = old.get(start..end).is_some_and(|o| {
            bytemuck::cast_slice::<_, u8>(o) == bytemuck::cast_slice::<_, u8>(&new[start..end])
        });
        if same {
            continue;
        }
        match ranges.last_mut() {
            Some(last) if last.end == start => last.end = end,
            _ => ranges.push(start..end),
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Synthetic: only regions whose bytes changed (or are new) are uploaded.
    #[test]
    fn pose_uploads_skip_unchanged_regions() {
        let v = |x: f32| Vertex {
            position: [x, 0.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0; 2],
            mesh: 0,
            ..Default::default()
        };
        let old: Vec<_> = (0..6).map(|i| v(i as f32)).collect();
        assert!(changed_regions(&old, &old, 2).is_empty());
        let mut new = old.clone();
        new[3] = v(9.0);
        new.extend([v(6.0), v(7.0)]);
        assert_eq!(changed_regions(&old, &new, 2), [2..4, 6..8]);
        new[0] = v(5.0);
        new[5] = v(8.0);
        assert_eq!(
            changed_regions(&old, &new, 2),
            vec![std::ops::Range { start: 0, end: 8 }]
        );
    }
    /// Synthetic upload evidence: visibility is per actor and works beyond 32 meshes.
    #[test]
    fn posed_visibility_culls_meshes_above_the_static_mask_limit() {
        let mut first = vec![
            Vertex {
                position: [1.0, 2.0, 3.0],
                normal: [0.0, 1.0, 0.0],
                uv: [0.0; 2],
                mesh: 40,
                ..Default::default()
            };
            3
        ];
        first.push(Vertex {
            mesh: 0,
            ..first[0]
        });
        let second = first.clone();
        let mut hidden = vec![false; 41];
        hidden[40] = true;
        apply_visibility(&mut first, &hidden);
        assert!(first[..3].iter().all(|v| v.position == [0.0; 3]));
        assert_eq!(first[3].position, [1.0, 2.0, 3.0]);
        assert!(second.iter().all(|v| v.position == [1.0, 2.0, 3.0]));
    }
    /// Local integration with the ShockWave mod: the Demolition General's Bomb Truck
    /// draws textures with PriGradient ADD (ShaderClass's D3DTOP_ADD of texture and
    /// lit color), and the Tech Airport's second stage uses EdgeMapperClass; both
    /// load and draw instead of leaving the object invisible.
    #[test]
    fn shockwave_additive_gradient_and_edge_mapped_models_load() {
        let shockwave =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/Mods/ShockWave");
        let Some(install) = rgenerals_assets::install::local().filter(|_| shockwave.is_dir())
        else {
            return;
        };
        let install = install.with_mod(&shockwave).unwrap();
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let truck = rgenerals_assets::w3d::load(vfs, "art/w3d/uvbmbtrcknl.w3d").unwrap();
        let plan = super::prepare(&truck);
        assert!(plan.batches.iter().any(|b| b.gradient_add && !b.unlit));
        let airport = rgenerals_assets::w3d::load(vfs, "art/w3d/zbairport.w3d").unwrap();
        let plan = super::prepare(&airport);
        assert!(
            plan.batches
                .iter()
                .any(|b| b.detail_mapper.kind == 17 && b.detail_texture.is_some())
        );
    }
    #[test]
    fn unlit_control_rod_glow_draws_full_bright() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/abpwrplant_a1.w3d").unwrap();
        let plan = super::prepare(&model);
        // POWER GLOW01's opaque ATPwrGlow faces use PriGradient DISABLE.
        assert!(plan.batches.iter().any(|b| !b.additive && b.unlit));
    }

    /// Local integration: every additional pass has a matching animated vertex
    /// copy, and stock power-plant glow is continuously visible, independent of fire.
    #[test]
    fn stock_material_passes_keep_uvs_colors_and_animation_sources() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/abpwrplant_a1.w3d").unwrap();
        let mut plan = prepare(&model);
        let expected: usize = model
            .meshes
            .iter()
            .map(|m| m.positions.len() * m.material.as_ref().map_or(1, |mat| 1 + mat.passes.len()))
            .sum();
        assert_eq!(plan.vertices.len(), expected);
        assert!(
            plan.vertices.len()
                > model
                    .meshes
                    .iter()
                    .map(|m| m.positions.len())
                    .sum::<usize>()
        );
        assert!(plan.batches.iter().any(|b| b.additive && !b.muzzle));
        let before = plan.vertices.clone();
        let pose = rgenerals_assets::w3d::animation::Pose {
            meshes: model
                .meshes
                .iter()
                .map(|m| rgenerals_assets::w3d::animation::PoseMesh {
                    name: m.name.clone(),
                    visible: true,
                    positions: m
                        .positions
                        .iter()
                        .map(|p| [p[0] + 1.0, p[1] + 2.0, p[2] + 3.0])
                        .collect(),
                    normals: m.normals.clone(),
                })
                .collect(),
            ..Default::default()
        };
        write_pose(&mut plan.vertices, &pose);
        for (v, old) in plan.vertices.iter().zip(&before) {
            assert_eq!(v.uv, old.uv);
            assert_eq!(v.detail_uv, old.detail_uv);
            assert_eq!(v.color, old.color);
            assert_eq!(
                v.position,
                [
                    old.position[0] + 1.0,
                    old.position[1] + 3.0,
                    old.position[2] + 2.0
                ]
            );
        }
        assert!(model.textures.iter().all(|t| t.image.decoded_mip_count > 1));
        let reflective = rgenerals_assets::w3d::load(vfs, "art/w3d/abpwrplant_a4.w3d").unwrap();
        assert!(
            prepare(&reflective)
                .batches
                .iter()
                .any(|b| b.mapper.kind == 1)
        );
    }

    /// Local integration: stock command centers, the Sentry Drone, an airport and
    /// fountain exercise alpha-only, multiply/add and independent scrolling stages.
    #[test]
    fn stock_detail_materials_keep_stage_bindings_mappers_and_pose_uvs() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        for (name, color, alpha) in [
            ("abbtcmdhqa", 0, 1),
            ("avsolodrn", 2, 0),
            ("cbairport2", 4, 0),
            ("pmfountain3", 4, 0),
        ] {
            let model = rgenerals_assets::w3d::load(vfs, &format!("art/w3d/{name}.w3d")).unwrap();
            let mut plan = prepare(&model);
            let batch = plan
                .batches
                .iter()
                .find(|b| {
                    b.detail_texture.is_some() && b.detail_color == color && b.detail_alpha == alpha
                })
                .unwrap_or_else(|| panic!("{name} detail operation"));
            let uniform = material_uniform(batch, |_| true);
            assert_eq!(uniform[10], [f32::from(color), f32::from(alpha), 1.0, 1.0]);
            if name == "avsolodrn" {
                assert_eq!(batch.detail_mapper.kind, 4);
            }
            if name == "pmfountain3" {
                assert_eq!((batch.mapper.kind, batch.detail_mapper.kind), (4, 4));
            }
            let mut offset = 0;
            for mesh in &model.meshes {
                let m = mesh.material.as_ref().unwrap();
                for pass in std::iter::once(m).chain(&m.passes) {
                    let vertices = &plan.vertices[offset..offset + mesh.positions.len()];
                    assert_eq!(
                        vertices.iter().map(|v| v.detail_uv).collect::<Vec<_>>(),
                        pass.detail_uvs
                    );
                    offset += mesh.positions.len();
                }
            }
            let before = plan.vertices.clone();
            let pose = rgenerals_assets::w3d::animation::Pose {
                meshes: model
                    .meshes
                    .iter()
                    .map(|m| rgenerals_assets::w3d::animation::PoseMesh {
                        name: m.name.clone(),
                        visible: true,
                        positions: m
                            .positions
                            .iter()
                            .map(|p| [p[0] + 1.0, p[1] + 2.0, p[2] + 3.0])
                            .collect(),
                        normals: m.normals.clone(),
                    })
                    .collect(),
                ..Default::default()
            };
            write_pose(&mut plan.vertices, &pose);
            for (v, old) in plan.vertices.iter().zip(&before) {
                assert_eq!(
                    (v.uv, v.detail_uv, v.color),
                    (old.uv, old.detail_uv, old.color)
                );
                assert_ne!(v.position, old.position);
            }
        }
        // Controlled local-integration case: only the detail binding changes.
        // It must split runs without sorting away the original polygon order.
        let mut model = rgenerals_assets::w3d::load(vfs, "art/w3d/avsolodrn.w3d").unwrap();
        let index = model
            .meshes
            .iter()
            .position(|m| {
                m.texture_indices.len() >= 2 && !m.triangles.is_empty() && m.material.is_some()
            })
            .unwrap();
        let mut mesh = model.meshes.remove(index);
        mesh.triangles = vec![mesh.triangles[0]; 3];
        let mat = mesh.material.as_mut().unwrap();
        mat.passes.clear();
        mat.shaders.clear();
        mat.triangle_material_ids.clear();
        mat.triangle_shader_ids.clear();
        mat.shader = [3, 1, 0, 0, 2, 1, 0, 1, 1, 2, 0, 2, 0, 0, 0, 2];
        mat.triangle_texture_ids = vec![0; 3];
        mat.detail_triangle_texture_ids = vec![0, 1, 0];
        model.meshes = vec![mesh];
        let plan = prepare(&model);
        assert_eq!(plan.batches.len(), 3);
        assert_eq!(
            plan.batches
                .iter()
                .map(|b| b.indices.clone())
                .collect::<Vec<_>>(),
            [0..3, 3..6, 6..9]
        );
        assert_eq!(plan.batches[0].texture, plan.batches[1].texture);
        assert_ne!(
            plan.batches[0].detail_texture,
            plan.batches[1].detail_texture
        );
        assert_eq!(
            plan.batches[0].detail_texture,
            plan.batches[2].detail_texture
        );
        let mut plan = plan;
        let detail_rate = plan.batches[0].detail_mapper.rate;
        stop_scrolling(&mut plan, 0);
        offset_uvs(
            &mut plan.vertices,
            &prepare(&model).vertices,
            0,
            [0.25, 0.5],
        );
        assert_eq!(plan.batches[0].mapper.rate, [0.0; 2]);
        assert_eq!(plan.batches[0].detail_mapper.rate, detail_rate);
        assert_eq!(
            plan.vertices[0].detail_uv,
            model.meshes[0].material.as_ref().unwrap().detail_uvs[0]
        );
        // An absent base texture or disabled texturing stops the texture cascade.
        for untextured in [false, true] {
            let mat = model.meshes[0].material.as_mut().unwrap();
            if untextured {
                mat.shader[8] = 0;
                mat.triangle_texture_ids.fill(0);
            } else {
                mat.triangle_texture_ids.fill(usize::MAX);
            }
            for batch in &prepare(&model).batches {
                assert!(batch.texture.is_none() && batch.detail_texture.is_none());
                assert_eq!(material_uniform(batch, |_| true)[10][2], 0.0);
                assert!(!batch.unlit);
            }
        }
    }

    /// Local integration/source-derived: stock scenery screen/multiply blends,
    /// ALWAYS locaters and the EMP sphere keep their actual pipeline/uniform state.
    #[test]
    fn stock_blend_depth_and_grid_states_reach_pipeline_uploads() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        for (name, source, destination, depth) in [
            ("cmsmpyra", 0, 2, 3),
            ("cbcthdrl_dsng", 1, 3, 3),
            ("ubsnatk_n", 1, 3, 3),
            ("locater01", 2, 5, 7),
        ] {
            let model = rgenerals_assets::w3d::load(vfs, &format!("art/w3d/{name}.w3d")).unwrap();
            let plan = prepare(&model);
            let batch = plan
                .batches
                .iter()
                .find(|b| {
                    (b.source_blend, b.destination_blend, b.depth_compare)
                        == (source, destination, depth)
                })
                .unwrap();
            let key = PipelineKey::new(batch);
            let blend = key.blend().unwrap();
            assert_eq!(
                blend.color.src_factor,
                if source == 0 {
                    wgpu::BlendFactor::Zero
                } else if source == 1 {
                    wgpu::BlendFactor::One
                } else {
                    wgpu::BlendFactor::SrcAlpha
                }
            );
            let (rgb, alpha) = match destination {
                2 => (wgpu::BlendFactor::Src, wgpu::BlendFactor::SrcAlpha),
                3 => (
                    wgpu::BlendFactor::OneMinusSrc,
                    wgpu::BlendFactor::OneMinusSrcAlpha,
                ),
                _ => (
                    wgpu::BlendFactor::OneMinusSrcAlpha,
                    wgpu::BlendFactor::OneMinusSrcAlpha,
                ),
            };
            assert_eq!(blend.color.dst_factor, rgb);
            assert_eq!(blend.alpha.dst_factor, alpha);
            assert_eq!(
                DEPTH_COMPARE[key.depth as usize],
                if depth == 7 {
                    wgpu::CompareFunction::Always
                } else {
                    wgpu::CompareFunction::LessEqual
                }
            );
            let copies = key.copies(batch.additive);
            assert_eq!(
                (
                    copies[0].source,
                    copies[0].destination,
                    copies[0].depth_write
                ),
                (2, 5, key.depth_write)
            );
            assert_eq!(
                (
                    copies[1].source,
                    copies[1].destination,
                    copies[1].depth,
                    copies[1].depth_write
                ),
                (1, 1, 3, false)
            );
        }
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/exempsphere.w3d").unwrap();
        let plan = prepare(&model);
        let batch = plan.batches.iter().find(|b| b.mapper.kind == 7).unwrap();
        let grid = batch.mapper.grid;
        assert!(grid.width > 1 && grid.period_ms != 0);
        assert_eq!(
            material_uniform(batch, |_| false)[11],
            [
                grid.width as f32,
                grid.last_frame as f32,
                grid.first_frame as f32,
                grid.period_ms as f32
            ]
        );
    }

    #[test]
    fn pipeline_buffer_layouts_fit_uploaded_vertices_and_instances() {
        for layout in &BUFFER_LAYOUTS {
            for attribute in layout.attributes {
                let end = attribute.offset + attribute.format.size();
                assert!(
                    end <= layout.array_stride,
                    "location {} ends at {end}, beyond {:?} stride {}",
                    attribute.shader_location,
                    layout.step_mode,
                    layout.array_stride,
                );
            }
        }
        assert_eq!(BUFFER_LAYOUTS[0].array_stride, size_of::<Vertex>() as u64);
        assert_eq!(BUFFER_LAYOUTS[0].step_mode, wgpu::VertexStepMode::Vertex);
        assert_eq!(
            BUFFER_LAYOUTS[1].array_stride,
            size_of::<crate::terrain::Instance>() as u64
        );
        assert_eq!(BUFFER_LAYOUTS[1].step_mode, wgpu::VertexStepMode::Instance);
    }
    /// Source-derived animation-hidden and explicit-hidden flags are independent.
    #[test]
    fn animation_hidden_meshes_stay_hidden_when_explicitly_shown() {
        let mut pose = rgenerals_assets::w3d::animation::Pose {
            meshes: vec![rgenerals_assets::w3d::animation::PoseMesh {
                name: "synthetic".into(),
                visible: false,
                positions: vec![[1.0, 2.0, 3.0]; 3],
                normals: vec![[0.0, 0.0, 1.0]; 3],
            }],
            ..Default::default()
        };
        let mut vertices = vec![
            Vertex {
                position: [9.0; 3],
                normal: [0.0; 3],
                uv: [0.25, 0.75],
                mesh: 0,
                ..Default::default()
            };
            3
        ];
        write_pose(&mut vertices, &pose);
        apply_visibility(&mut vertices, &[false]);
        assert!(vertices.iter().all(|v| v.position == [0.0; 3]));
        pose.meshes[0].visible = true;
        write_pose(&mut vertices, &pose);
        assert!(
            vertices
                .iter()
                .all(|v| v.position == [1.0, 3.0, 2.0] && v.uv == [0.25, 0.75])
        );
    }
    #[test]
    fn posed_vertex_bits_reach_the_upload_layout_with_uvs_retained() {
        let values = [1.5f32, -2.25, 3.0, 0.0, 0.6, -0.8];
        let bits: Vec<u32> = values.iter().map(|v| v.to_bits()).collect();
        let pose = rgenerals_assets::w3d::animation::Pose {
            requested_frame: 0.0,
            sampled_frame: 0,
            bounds_min: [0.0; 3],
            bounds_max: [0.0; 3],
            meshes: vec![rgenerals_assets::w3d::animation::PoseMesh {
                name: "synthetic".into(),
                visible: true,
                positions: vec![values[..3].try_into().unwrap()],
                normals: vec![values[3..].try_into().unwrap()],
            }],
        };
        let mut plan = Plan {
            center: [0.0; 3],
            radius: 0.0,
            vertices: vec![Vertex {
                position: [0.0; 3],
                normal: [0.0; 3],
                uv: [0.25, 0.75],
                mesh: 0,
                ..Default::default()
            }],
            indices: vec![0, 0, 0],
            batches: vec![],
        };
        write_pose(&mut plan.vertices, &pose);
        let uploaded: &[u32] = bytemuck::cast_slice(&plan.vertices);
        assert_eq!(
            uploaded,
            &[
                bits[0],
                bits[2],
                bits[1],
                bits[3],
                bits[5],
                bits[4],
                0.25f32.to_bits(),
                0.75f32.to_bits(),
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0
            ]
        );
        assert_eq!(plan.indices, [0, 0, 0]);
        assert!(plan.batches.is_empty());
    }
    #[test]
    fn shader_and_host_material_layouts_agree_without_a_device() {
        let module = naga::front::wgsl::parse_str(include_str!("terrain.wgsl")).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        let storage = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("ModelInstance"))
            .unwrap()
            .1;
        let naga::TypeInner::Struct { ref members, span } = storage.inner else {
            panic!("instance struct")
        };
        assert_eq!(span, size_of::<crate::terrain::Instance>() as u32);
        assert_eq!(
            members.iter().map(|m| m.offset).collect::<Vec<_>>(),
            [0, 80, 96, 112, 176, 240, 304, 320]
        );
        let vertex = module
            .entry_points
            .iter()
            .find(|e| e.name == "vs_model")
            .unwrap();
        let mut inputs = vec![];
        for arg in &vertex.function.arguments {
            let Some(naga::Binding::Location { location, .. }) = arg.binding else {
                assert!(matches!(
                    arg.binding,
                    Some(naga::Binding::BuiltIn(naga::BuiltIn::InstanceIndex))
                ));
                continue;
            };
            let format = match module.types[arg.ty].inner {
                naga::TypeInner::Vector {
                    size: naga::VectorSize::Quad,
                    scalar:
                        naga::Scalar {
                            kind: naga::ScalarKind::Float,
                            width: 4,
                        },
                } => wgpu::VertexFormat::Float32x4,
                naga::TypeInner::Vector {
                    size: naga::VectorSize::Bi,
                    scalar:
                        naga::Scalar {
                            kind: naga::ScalarKind::Float,
                            width: 4,
                        },
                } => wgpu::VertexFormat::Float32x2,
                naga::TypeInner::Vector {
                    size: naga::VectorSize::Tri,
                    scalar:
                        naga::Scalar {
                            kind: naga::ScalarKind::Float,
                            width: 4,
                        },
                } => wgpu::VertexFormat::Float32x3,
                naga::TypeInner::Scalar(naga::Scalar {
                    kind: naga::ScalarKind::Float,
                    width: 4,
                }) => wgpu::VertexFormat::Float32,
                naga::TypeInner::Scalar(naga::Scalar {
                    kind: naga::ScalarKind::Uint,
                    width: 4,
                }) => wgpu::VertexFormat::Uint32,
                _ => panic!("unexpected vertex type"),
            };
            inputs.push((location, format));
        }
        inputs.sort_by_key(|v| v.0);
        let mut attributes: Vec<_> = VERTEX_ATTRIBUTES
            .iter()
            .chain(&INSTANCE_ATTRIBUTES)
            .map(|a| (a.shader_location, a.format))
            .collect();
        attributes.sort_by_key(|v| v.0);
        assert_eq!(inputs, attributes);
        assert_eq!(size_of::<Vertex>(), 64);
        assert_eq!(size_of::<crate::terrain::Instance>(), 336);
        assert_eq!(
            VERTEX_ATTRIBUTES.map(|a| a.offset),
            [
                std::mem::offset_of!(Vertex, position) as u64,
                std::mem::offset_of!(Vertex, normal) as u64,
                std::mem::offset_of!(Vertex, uv) as u64,
                std::mem::offset_of!(Vertex, mesh) as u64,
                std::mem::offset_of!(Vertex, color) as u64,
                std::mem::offset_of!(Vertex, detail_uv) as u64
            ]
        );
        let mut bindings = vec![];
        for (_, var) in module.global_variables.iter() {
            let Some(binding) = &var.binding else {
                continue;
            };
            bindings.push((binding.group, binding.binding));
            if let naga::TypeInner::Struct { ref members, span } = module.types[var.ty].inner {
                // The camera's five vectors, then terrain and object Lights (7 each).
                let (expected, offsets) = if binding.group == 0 {
                    (
                        size_of::<[[f32; 4]; 19]>() as u32,
                        vec![0, 16, 32, 48, 64, 80, 192],
                    )
                } else if binding.group == 1 {
                    (208, (0..208).step_by(16).collect())
                } else if binding.binding == 12 {
                    (656, vec![0, 640])
                } else {
                    assert_eq!(binding.binding, 13);
                    (176, vec![0])
                };
                assert_eq!(span, expected);
                assert_eq!(
                    members.iter().map(|m| m.offset).collect::<Vec<_>>(),
                    offsets
                );
            }
        }
        bindings.sort();
        let expected: Vec<_> = [(0, 0)]
            .into_iter()
            .chain((0..6).map(|b| (1, b)))
            .chain((0..15).map(|b| (2, b)))
            .collect();
        assert_eq!(bindings, expected);
    }
}

#[cfg(test)]
mod pose_tests {
    #[test]
    fn actor_vertex_regions_and_instance_indices_stay_aligned() {
        let at = |y: f32| {
            let mut instance: crate::terrain::Instance = bytemuck::Zeroable::zeroed();
            instance.position[1] = y;
            instance
        };
        let two = [at(0.0), at(1.0)];
        assert_eq!(
            super::pose_draws(250, &two, true, |_| true),
            vec![(0, 0..1), (250, 1..2)]
        );
        assert_eq!(
            super::pose_draws(250, &two, false, |_| true),
            vec![(0, 0..2)]
        );
        assert_eq!(
            super::pose_draws(250, &two[..1], true, |_| true),
            vec![(0, 0..1)]
        );
        // Parked placeholders keep their regions but draw nothing.
        let parked = [at(crate::terrain::PARKED), at(1.0)];
        assert_eq!(
            super::pose_draws(250, &parked, true, |_| true),
            vec![(250, 1..2)]
        );
        assert!(super::pose_draws(250, &[], false, |_| true).is_empty());
    }
}
