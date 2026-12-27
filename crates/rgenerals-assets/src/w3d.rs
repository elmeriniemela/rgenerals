//! Bounded W3D 4.x geometry, hierarchy and HLOD inspection/static base pose.
//! Derived from WW3D2/w3d_file.h, htree.cpp, meshgeometry.cpp and WWMath.
//! See docs/MODELS.md for unsupported rendering/animation paths.
use crate::{
    Error, Result, normalize_path,
    vfs::{Source, VirtualFileSystem},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub mod animation;
pub mod emitter;

const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_VERTICES: usize = 500_000;
const MAX_TRIANGLES: usize = 500_000;
const MAX_PIVOTS: usize = 4096;
pub type Matrix = [[f32; 4]; 3];
pub fn identity() -> Matrix {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ]
}
/// Original Build_Matrix3D mixed float products/double constants; no normalization.
pub fn rotation(q: [f32; 4], t: [f32; 3]) -> Matrix {
    let [x, y, z, w] = q;
    [
        [
            (1.0 - 2.0 * f64::from(y * y + z * z)) as f32,
            (2.0 * f64::from(x * y - z * w)) as f32,
            (2.0 * f64::from(z * x + y * w)) as f32,
            t[0],
        ],
        [
            (2.0 * f64::from(x * y + z * w)) as f32,
            (1.0 - f64::from(2.0f32 * (z * z + x * x))) as f32,
            (2.0 * f64::from(y * z - x * w)) as f32,
            t[1],
        ],
        [
            (2.0 * f64::from(z * x - y * w)) as f32,
            (2.0 * f64::from(y * z + x * w)) as f32,
            (1.0 - 2.0 * f64::from(y * y + x * x)) as f32,
            t[2],
        ],
    ]
}
pub fn multiply(a: Matrix, b: Matrix) -> Matrix {
    let mut out = [[0.0; 4]; 3];
    for r in 0..3 {
        for c in 0..4 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
            if c == 3 {
                out[r][c] += a[r][3];
            }
        }
    }
    out
}
pub fn transform(m: Matrix, v: [f32; 3], normal: bool) -> [f32; 3] {
    let mut out = [0.0; 3];
    for r in 0..3 {
        out[r] =
            m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2] + if normal { 0.0 } else { m[r][3] };
    }
    out
}
fn hash(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}
impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| Error("W3D offset overflow".into()))?;
        let out = self
            .data
            .get(self.pos..end)
            .ok_or_else(|| Error("truncated W3D".into()))?;
        self.pos = end;
        Ok(out)
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn float(&mut self) -> Result<f32> {
        let v = f32::from_bits(self.u32()?);
        if !v.is_finite() {
            return Err(Error("non-finite W3D value".into()));
        }
        Ok(v)
    }
    fn vec3(&mut self) -> Result<[f32; 3]> {
        Ok([self.float()?, self.float()?, self.float()?])
    }
    fn name(&mut self, n: usize) -> Result<String> {
        let b = self.take(n)?;
        let end = b
            .iter()
            .position(|v| *v == 0)
            .ok_or_else(|| Error("unterminated W3D name".into()))?;
        // The original keeps the raw chars; a byte outside ASCII (a mod's model) reads
        // as its Latin-1 character.
        Ok(b[..end].iter().map(|&c| char::from(c)).collect())
    }
    fn done(&self) -> Result<()> {
        if self.pos != self.data.len() {
            return Err(Error("unexpected W3D payload size".into()));
        }
        Ok(())
    }
}
#[derive(Debug, Serialize)]
pub struct ChunkInfo {
    pub id: u32,
    pub bytes: usize,
    pub container: bool,
    pub children: Vec<ChunkInfo>,
}
struct Chunk<'a> {
    id: u32,
    data: &'a [u8],
    children: Vec<Chunk<'a>>,
    container: bool,
}
fn chunks<'a>(data: &'a [u8], depth: usize, budget: &mut usize) -> Result<Vec<Chunk<'a>>> {
    if depth > 16 {
        return Err(Error("W3D nesting limit".into()));
    }
    let mut r = Reader::new(data);
    let mut out = vec![];
    while r.pos < data.len() {
        if *budget == 0 {
            return Err(Error("W3D chunk limit".into()));
        }
        *budget -= 1;
        let id = r.u32()?;
        let size = r.u32()?;
        let container = size & 0x80000000 != 0;
        let payload = r.take((size & 0x7fffffff) as usize)?;
        let children = if container {
            chunks(payload, depth + 1, budget)?
        } else {
            vec![]
        };
        out.push(Chunk {
            id,
            data: payload,
            children,
            container,
        });
    }
    Ok(out)
}
impl Chunk<'_> {
    fn info(&self) -> ChunkInfo {
        ChunkInfo {
            id: self.id,
            bytes: self.data.len(),
            container: self.container,
            children: self.children.iter().map(Self::info).collect(),
        }
    }
    fn one(&self, id: u32) -> Result<&Chunk<'_>> {
        let mut iter = self.children.iter().filter(|c| c.id == id);
        let v = iter
            .next()
            .ok_or_else(|| Error(format!("missing W3D chunk {id:x}")))?;
        if iter.next().is_some() {
            return Err(Error(format!("duplicate W3D chunk {id:x}")));
        }
        Ok(v)
    }
}
/// Per-stage mapper arguments from mapper.cpp. Rates use original UV axes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct TextureMapper {
    pub kind: u32,
    pub scale: [f32; 2],
    pub offset: [f32; 2],
    pub rate: [f32; 2],
    pub clamp: bool,
    pub grid: GridMapper,
}
/// GridTextureMapperClass::initialize: quantized frame period and reset frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct GridMapper {
    pub width: u32,
    pub last_frame: u32,
    pub first_frame: u32,
    /// Negative runs backwards; zero freezes at first_frame.
    pub period_ms: i32,
}
impl Default for GridMapper {
    fn default() -> Self {
        Self {
            width: 2,
            last_frame: 4,
            first_frame: 0,
            period_ms: 1000,
        }
    }
}
impl Default for TextureMapper {
    fn default() -> Self {
        Self {
            kind: 0,
            scale: [1.0; 2],
            offset: [0.0; 2],
            rate: [0.0; 2],
            clamp: false,
            grid: GridMapper::default(),
        }
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct MaterialStyle {
    pub mapper: TextureMapper,
    pub detail_mapper: TextureMapper,
    pub name: String,
    pub ambient: [u8; 3],
    pub diffuse: [u8; 3],
    pub specular: [u8; 3],
    pub emissive: [u8; 3],
    pub shininess: f32,
    pub opacity: f32,
    pub translucency: f32,
}
/// A material pass, followed by any later passes in original order.
#[derive(Debug, Clone, Serialize)]
pub struct Material {
    pub mapper: TextureMapper,
    pub detail_mapper: TextureMapper,
    pub passes: Vec<Material>,
    pub texture_attributes: Vec<u16>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<MaterialStyle>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub vertex_material_ids: Vec<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub triangle_material_ids: Vec<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shaders: Vec<[u8; 16]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub triangle_shader_ids: Vec<usize>,
    pub name: String,
    pub ambient: [u8; 3],
    pub diffuse: [u8; 3],
    pub specular: [u8; 3],
    pub emissive: [u8; 3],
    pub shininess: f32,
    pub opacity: f32,
    pub translucency: f32,
    pub shader: [u8; 16],
    pub texture_names: Vec<String>,
    pub triangle_texture_ids: Vec<usize>,
    pub detail_triangle_texture_ids: Vec<usize>,
    #[serde(skip)]
    pub detail_uvs: Vec<[f32; 2]>,
    #[serde(skip)]
    pub uvs: Vec<[f32; 2]>,
    /// Shared DX8 COLOR1 (DCG/DIG) RGBA, when this pass selects vertex colors.
    #[serde(skip)]
    pub colors: Vec<[u8; 4]>,
}
impl Material {
    pub fn additive(&self) -> bool {
        self.shader[7] == 1 && self.shader[3] == 1
    }
    pub fn alpha_blended(&self) -> bool {
        self.shader[7] == 2 && self.shader[3] == 5
    }
    pub fn depth_write(&self) -> bool {
        self.shader[1] != 0
    }
}
/// Original MeshModelClass::read_stage_texcoords uses float 1.0f - V.
pub fn texture_coordinate(u: f32, v: f32) -> [f32; 2] {
    [u, 1.0f32 - v]
}
fn only(chunk: &Chunk<'_>, allowed: &[u32]) -> Result<()> {
    if let Some(c) = chunk.children.iter().find(|c| !allowed.contains(&c.id)) {
        return Err(Error(format!(
            "unsupported W3D child chunk {:#x} in {:#x}",
            c.id, chunk.id
        )));
    }
    Ok(())
}
fn read_mapper(mat: &Chunk<'_>, kind: u32, args_id: u32) -> Result<TextureMapper> {
    let mut mapper = TextureMapper {
        kind,
        ..Default::default()
    };
    let (mut fps, mut log2_width, mut last, mut offset) = (1.0f32, 1u32, 0u32, 0u32);
    if let Some(args) = mat.children.iter().find(|c| c.id == args_id) {
        let args =
            std::str::from_utf8(args.data).map_err(|_| Error("invalid mapper arguments".into()))?;
        for line in args.trim_end_matches('\0').lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.split(';').next().unwrap_or("").trim();
            if kind == 7 {
                let slot = match key.to_ascii_lowercase().as_str() {
                    "log2width" => Some(&mut log2_width),
                    "last" => Some(&mut last),
                    "offset" => Some(&mut offset),
                    _ => None,
                };
                if let Some(slot) = slot {
                    *slot = value
                        .parse()
                        .map_err(|_| Error("invalid grid mapper integer".into()))?;
                    continue;
                }
            }
            // EdgeMapperClass: UseReflect (kept in `clamp`, which it has no use for).
            if kind == 17 && key.eq_ignore_ascii_case("UseReflect") {
                mapper.clamp = ["true", "yes", "1"]
                    .iter()
                    .any(|t| value.eq_ignore_ascii_case(t));
                continue;
            }
            if key.eq_ignore_ascii_case("ClampFix") {
                mapper.clamp = value.eq_ignore_ascii_case("true") || value == "1";
                continue;
            }
            let slot = match key.to_ascii_lowercase().as_str() {
                "fps" if kind == 7 => &mut fps,
                // EdgeMapperClass's VStart.
                "vstart" if kind == 17 => &mut mapper.offset[1],
                "uscale" => &mut mapper.scale[0],
                "vscale" => &mut mapper.scale[1],
                "uoffset" => &mut mapper.offset[0],
                "voffset" => &mut mapper.offset[1],
                "upersec" => &mut mapper.rate[0],
                "vpersec" => &mut mapper.rate[1],
                _ => continue,
            };
            *slot = value
                .parse()
                .map_err(|_| Error("invalid mapper real".into()))?;
            if !slot.is_finite() {
                return Err(Error("nonfinite mapper real".into()));
            }
        }
    }
    if kind == 7 {
        // Bound undefined shifts, zero periods and overflowing frame arithmetic.
        if log2_width > 15 || last > i32::MAX as u32 {
            return Err(Error("unsupported grid mapper dimensions".into()));
        }
        let width = 1u32 << log2_width;
        let last = if last == 0 { width * width } else { last };
        let offset = offset % last;
        let duration = 1000.0 / fps.abs();
        if fps != 0.0 && !(1.0..i32::MAX as f32).contains(&duration) {
            return Err(Error("unsupported grid mapper frame period".into()));
        }
        mapper.grid = GridMapper {
            width,
            last_frame: last,
            first_frame: if fps < 0.0 { last - 1 - offset } else { offset },
            period_ms: if fps == 0.0 {
                0
            } else {
                duration as i32 * if fps < 0.0 { -1 } else { 1 }
            },
        };
    }
    Ok(mapper)
}
/// The texture mappings drawn: UV, environment, cheap environment, linear offset,
/// scale, grid and edge.
const DRAWN_MAPPINGS: [u32; 7] = [0, 1, 2, 4, 6, 7, 17];
fn read_material_style(mat: &Chunk<'_>) -> Result<MaterialStyle> {
    only(mat, &[0x2c, 0x2d, 0x2e, 0x2f])?;
    let n = mat.one(0x2c)?.data;
    let name = Reader::new(n).name(n.len())?;
    let mut r = Reader::new(mat.one(0x2d)?.data);
    let attributes = r.u32()?;
    let kind = (attributes >> 16) & 0xff;
    let detail_kind = (attributes >> 8) & 0xff;
    // A detail mapping only matters with a second texture stage (`material_pass`
    // rejects it there); VertexMaterialClass applies it to an empty stage otherwise.
    if attributes & 0xff00_00ff != 0 || !DRAWN_MAPPINGS.contains(&kind) {
        return Err(Error(format!(
            "unsupported W3D vertex material mapping/flags {attributes:#x}"
        )));
    }
    let mapper = read_mapper(mat, kind, 0x2e)?;
    let detail_mapper = read_mapper(mat, detail_kind, 0x2f)?;
    let ambient = r.take(4)?[..3].try_into().unwrap();
    let diffuse = r.take(4)?[..3].try_into().unwrap();
    let specular = r.take(4)?[..3].try_into().unwrap();
    let emissive = r.take(4)?[..3].try_into().unwrap();
    let shininess = r.float()?;
    let opacity = r.float()?;
    let translucency = r.float()?;
    r.done()?;
    // Parse_W3dVertexMaterialStruct sets Opacity and ignores Translucency.
    Ok(MaterialStyle {
        mapper,
        detail_mapper,
        name,
        ambient,
        diffuse,
        specular,
        emissive,
        shininess,
        opacity,
        translucency,
    })
}
fn material_ids(bytes: &[u8], count: usize, limit: usize) -> Result<Vec<usize>> {
    if ![4, count * 4].contains(&bytes.len()) {
        return Err(Error("W3D material/shader ID count mismatch".into()));
    }
    let ids: Vec<usize> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b) as usize)
        .collect();
    if ids.iter().any(|&i| i >= limit) {
        return Err(Error("W3D material/shader ID out of range".into()));
    }
    Ok(if ids.len() == 1 {
        vec![ids[0]; count]
    } else {
        ids
    })
}
/// MeshModelClass::read_texture_stage: two independently bound stages per pass.
fn read_texture_stage(
    stage: Option<&Chunk<'_>>,
    nv: usize,
    nt: usize,
    texture_count: usize,
) -> Result<(Vec<usize>, Vec<[f32; 2]>)> {
    let Some(stage) = stage else {
        return Ok((vec![usize::MAX; nt], vec![[0.0; 2]; nv]));
    };
    only(stage, &[0x49, 0x4a, 0x4b, 0x5])?;
    // read_per_face_texcoord_ids only checks the length and seeks past the bytes;
    // the original UV remapping implementation is commented out.
    if stage
        .children
        .iter()
        .any(|c| c.id == 0x4b && c.data.len() != nt * 12)
    {
        return Err(Error("W3D per-face UV ID count mismatch".into()));
    }
    let triangle_texture_ids = if let Some(ids) = stage.children.iter().find(|c| c.id == 0x49) {
        let bytes = ids.data;
        if ![4, nt * 4].contains(&bytes.len()) {
            return Err(Error("W3D texture ID count mismatch".into()));
        }
        // MeshModelClass::read_texture_ids: 0xffffffff leaves a face untextured.
        let ids: Vec<usize> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| match u32::from_le_bytes(*b) {
                0xffff_ffff => usize::MAX,
                id => id as usize,
            })
            .collect();
        if ids.iter().any(|i| *i != usize::MAX && *i >= texture_count) {
            return Err(Error("W3D texture ID out of range".into()));
        }
        if ids.len() == 1 {
            vec![ids[0]; nt]
        } else {
            ids
        }
    } else {
        vec![usize::MAX; nt]
    };
    // read_texture_stage accepts a stage without a texcoord chunk. The static
    // preview supplies zero coordinates when no stored UV array exists.
    let uvs = if let Some(uv) = stage.children.iter().find(|c| matches!(c.id, 0x4a | 0x5)) {
        let uv = uv.data;
        if uv.len() != nv * 8 {
            return Err(Error("W3D UV count mismatch".into()));
        }
        let mut r = Reader::new(uv);
        // Stock UVs can be NaN (the Raptor's); such a coordinate draws as zero.
        let mut coordinate = || -> Result<f32> {
            let v = f32::from_bits(r.u32()?);
            Ok(if v.is_finite() { v } else { 0.0 })
        };
        let uvs: Vec<[f32; 2]> = (0..nv)
            .map(|_| Ok(texture_coordinate(coordinate()?, coordinate()?)))
            .collect::<Result<_>>()?;
        uvs
    } else {
        vec![[0.0; 2]; nv]
    };
    Ok((triangle_texture_ids, uvs))
}
fn material_pass(
    chunk: &Chunk<'_>,
    nv: usize,
    nt: usize,
    triangles: &[[u32; 3]],
    pass_index: usize,
) -> Result<Option<Material>> {
    if chunk.children.iter().any(|c| matches!(c.id, 0x23..=0x26)) {
        return Err(Error("unsupported W3D prelit materials".into()));
    }
    let present = chunk.children.iter().any(|c| matches!(c.id, 0x28..=0x38));
    if !present {
        return Ok(None);
    } // geometry-only synthetic/inspection data
    let mut info = Reader::new(chunk.one(0x28)?.data);
    let counts = [info.u32()?, info.u32()?, info.u32()?, info.u32()?];
    info.done()?;
    if !(1..=4).contains(&counts[0])
        || counts[1..3].iter().any(|&n| n == 0 || n > 64)
        || counts[3] > 64
    {
        return Err(Error(format!(
            "unsupported W3D material/pass counts {counts:?}"
        )));
    }
    let shaders = chunk.one(0x29)?;
    if shaders.data.len() != counts[2] as usize * 16 {
        return Err(Error("W3D shader size mismatch".into()));
    }
    let shaders: Vec<[u8; 16]> = shaders.data.as_chunks::<16>().0.to_vec();
    let passes: Vec<_> = chunk.children.iter().filter(|c| c.id == 0x38).collect();
    if passes.len() != counts[0] as usize {
        return Err(Error("W3D material pass count mismatch".into()));
    }
    let pass = passes[pass_index];
    only(pass, &[0x39, 0x3a, 0x3b, 0x3c, 0x3e, 0x48])?;
    // MeshModelClass::read_scg deliberately skips secondary color arrays in DX8.
    let triangle_shader_ids = material_ids(pass.one(0x3a)?.data, nt, shaders.len())?;
    for &id in &triangle_shader_ids {
        let shader = &shaders[id];
        if shader[0] > 7
            || shader[1] > 1
            || shader[7] > 3
            || shader[3] > 5
            // PriGradient DISABLE (unlit, drawn full bright), MODULATE or ADD.
            || shader[5] > 2
            || shader[6] > 1
            || shader[8] > 1
            || shader[12] > 1
            // Convert_Shader maps Detail* to runtime PostDetail*, ignoring bytes 13/14.
            || shader[9] > 12
            || shader[10] > 3
        {
            return Err(Error(format!("unsupported W3D shader {shader:?}")));
        }
    }
    let mats = chunk.one(0x2a)?;
    only(mats, &[0x2b])?;
    if mats.children.len() != counts[1] as usize {
        return Err(Error("W3D vertex material count mismatch".into()));
    }
    // Validate every material referenced by this pass; unused table entries do not
    // constrain the selected draw state.
    let parsed: Vec<Result<MaterialStyle>> =
        mats.children.iter().map(read_material_style).collect();
    let vertex_material_ids = material_ids(pass.one(0x39)?.data, nv, parsed.len())?;
    let fallback = vertex_material_ids[0];
    if let Err(e) = &parsed[fallback] {
        return Err(Error(e.0.clone()));
    }
    let mut styles = vec![];
    for (i, style) in parsed.iter().enumerate() {
        match style {
            Ok(style) => styles.push(style.clone()),
            Err(e) if vertex_material_ids.contains(&i) => return Err(Error(e.0.clone())),
            Err(_) => styles.push(parsed[fallback].as_ref().unwrap().clone()),
        }
    }
    let MaterialStyle {
        mapper,
        detail_mapper,
        name,
        ambient,
        diffuse,
        specular,
        emissive,
        shininess,
        opacity,
        translucency,
    } = styles[fallback].clone();
    let shader = shaders[triangle_shader_ids[0]];
    let mut texture_names = vec![];
    let mut texture_attributes = vec![];
    if let Some(textures) = chunk.children.iter().find(|c| c.id == 0x30) {
        only(textures, &[0x31])?;
        for t in &textures.children {
            only(t, &[0x32, 0x33])?;
            let attributes = if let Some(info) = t.children.iter().find(|c| c.id == 0x33) {
                if info.data.len() != 12
                    || u32::from_le_bytes(info.data[4..8].try_into().unwrap()) != 1
                {
                    return Err(Error("unsupported W3D animated texture".into()));
                }
                u16::from_le_bytes(info.data[..2].try_into().unwrap())
            } else {
                0
            };
            if attributes & 0x1000 != 0 {
                return Err(Error("W3D bump texture not ported".into()));
            }
            texture_attributes.push(attributes);
            let bytes = t.one(0x32)?.data;
            texture_names.push(Reader::new(bytes).name(bytes.len())?);
        }
    }
    if texture_names.len() != counts[3] as usize {
        return Err(Error("W3D texture count mismatch".into()));
    }
    let triangle_material_ids = triangles
        .iter()
        .map(|t| {
            let ids = t.map(|v| vertex_material_ids[v as usize]);
            if ids[0] != ids[1] || ids[0] != ids[2] {
                return Err(Error("W3D interpolated vertex materials not ported".into()));
            }
            Ok(ids[0])
        })
        .collect::<Result<Vec<_>>>()?;
    let stages: Vec<_> = pass.children.iter().filter(|c| c.id == 0x48).collect();
    if stages.len() > 2 {
        return Err(Error("W3D supports at most two texture stages".into()));
    }
    let (triangle_texture_ids, uvs) =
        read_texture_stage(stages.first().copied(), nv, nt, texture_names.len())?;
    let (detail_triangle_texture_ids, detail_uvs) =
        read_texture_stage(stages.get(1).copied(), nv, nt, texture_names.len())?;
    if stages.len() > 1
        && let Some(style) = styles
            .iter()
            .find(|s| !DRAWN_MAPPINGS.contains(&s.detail_mapper.kind))
    {
        return Err(Error(format!(
            "unsupported W3D detail texture mapping {}",
            style.detail_mapper.kind
        )));
    }
    Ok(Some(Material {
        mapper,
        detail_mapper,
        passes: vec![],
        texture_attributes,
        vertex_material_ids: if styles.len() > 1 {
            vertex_material_ids
        } else {
            vec![]
        },
        triangle_material_ids: if styles.len() > 1 {
            triangle_material_ids
        } else {
            vec![]
        },
        styles: if styles.len() > 1 { styles } else { vec![] },
        triangle_shader_ids: if shaders.len() > 1 {
            triangle_shader_ids
        } else {
            vec![]
        },
        shaders: if shaders.len() > 1 { shaders } else { vec![] },
        name,
        ambient,
        diffuse,
        specular,
        emissive,
        shininess,
        opacity,
        translucency,
        shader,
        texture_names,
        triangle_texture_ids,
        detail_triangle_texture_ids,
        detail_uvs,
        uvs,
        colors: vec![],
    }))
}
fn material(
    chunk: &Chunk<'_>,
    nv: usize,
    nt: usize,
    triangles: &[[u32; 3]],
) -> Result<Option<Material>> {
    let Some(mut first) = material_pass(chunk, nv, nt, triangles, 0)? else {
        return Ok(None);
    };
    // DX8 shares one COLOR1 array across default passes: the first DCG wins,
    // and the first DIG multiplies its RGB without replacing alpha. Passes opt
    // into that shared array only when they contain DCG or DIG themselves.
    let mut colors = vec![];
    let mut loaded_dig = false;
    let mut uses_colors = vec![];
    for pass in chunk.children.iter().filter(|c| c.id == 0x38) {
        let mut uses = false;
        let mut loaded_dcg = false;
        for c in &pass.children {
            if !matches!(c.id, 0x3b | 0x3c) {
                continue;
            }
            if c.data.len() != nv * 4 {
                return Err(Error("W3D vertex color/intensity size mismatch".into()));
            }
            uses = true;
            if c.id == 0x3b {
                if loaded_dcg {
                    return Err(Error("W3D alternate DCG material not ported".into()));
                }
                loaded_dcg = true;
                if colors.is_empty() {
                    colors = c.data.as_chunks::<4>().0.to_vec();
                }
            } else {
                if loaded_dig {
                    return Err(Error("W3D alternate DIG material not ported".into()));
                }
                loaded_dig = true;
                if colors.is_empty() {
                    colors = vec![[255; 4]; nv];
                }
                for (color, intensity) in colors.iter_mut().zip(c.data.as_chunks::<4>().0) {
                    for i in 0..3 {
                        color[i] = (u16::from(color[i]) * u16::from(intensity[i]) / 255) as u8;
                    }
                }
            }
        }
        uses_colors.push(uses);
    }
    for index in 1..uses_colors.len() {
        first
            .passes
            .push(material_pass(chunk, nv, nt, triangles, index)?.unwrap());
    }
    if uses_colors[0] {
        first.colors = colors.clone();
    }
    for (mat, uses) in first.passes.iter_mut().zip(&uses_colors[1..]) {
        if *uses {
            mat.colors = colors.clone();
        }
    }
    Ok(Some(first))
}
#[derive(Debug, Serialize)]
pub struct Mesh {
    pub material: Option<Material>,
    pub name: String,
    pub version: u32,
    pub attributes: u32,
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub sphere: ([f32; 3], f32),
    #[serde(skip)]
    pub positions: Vec<[f32; 3]>,
    #[serde(skip)]
    pub normals: Vec<[f32; 3]>,
    #[serde(skip)]
    pub triangles: Vec<[u32; 3]>,
    #[serde(skip)]
    pub bones: Option<Vec<u16>>,
}
#[derive(Debug, Serialize)]
pub struct Pivot {
    pub name: String,
    pub parent: Option<usize>,
    pub translation: [f32; 3],
    pub quaternion: [f32; 4],
}
#[derive(Debug, Serialize)]
pub struct Hierarchy {
    pub name: String,
    pub version: u32,
    pub pivots: Vec<Pivot>,
}
impl Hierarchy {
    pub fn base_transforms(&self) -> Result<Vec<Matrix>> {
        if self.pivots.is_empty() {
            return Err(Error("empty W3D hierarchy".into()));
        }
        // Original Base_Update ignores pivot zero's local transform and assigns root.
        let mut out = vec![identity()];
        for (i, p) in self.pivots.iter().enumerate().skip(1) {
            let parent = p
                .parent
                .filter(|v| *v < i)
                .ok_or_else(|| Error("W3D parent must precede child".into()))?;
            let base = local_transform(p);
            out.push(multiply(out[parent], base));
        }
        if out.iter().flatten().flatten().any(|v| !v.is_finite()) {
            return Err(Error("W3D hierarchy transform overflow".into()));
        }
        Ok(out)
    }
}
fn local_transform(p: &Pivot) -> Matrix {
    // Literal read_pivots: identity, Translate, postmultiply quaternion matrix.
    let mut translation = identity();
    let t = transform(identity(), p.translation, false);
    for r in 0..3 {
        translation[r][3] = t[r];
    }
    multiply(translation, rotation(p.quaternion, [0.0; 3]))
}
#[derive(Debug, Serialize)]
pub struct SubObject {
    pub bone: usize,
    pub name: String,
}
#[derive(Debug, Serialize)]
pub struct Hlod {
    pub name: String,
    pub version: u32,
    pub hierarchy: String,
    pub lods: Vec<Vec<SubObject>>,
}
/// One W3dBoxStruct (OBBoxRenderObjClass / AABoxRenderObjClass prototype).
#[derive(Debug, Clone, Serialize)]
pub struct W3dBox {
    pub name: String,
    /// W3D_BOX_ATTRIBUTE flags (ORIENTED 1, ALIGNED 2, collision types).
    pub attributes: u32,
    pub center: [f32; 3],
    pub extent: [f32; 3],
}
#[derive(Debug, Serialize)]
pub struct Document {
    pub boxes: Vec<W3dBox>,
    pub chunks: Vec<ChunkInfo>,
    pub meshes: Vec<Mesh>,
    pub hierarchies: Vec<Hierarchy>,
    pub hlods: Vec<Hlod>,
}
fn mesh(chunk: &Chunk<'_>) -> Result<Mesh> {
    let header = chunk.one(0x1f)?;
    let mut r = Reader::new(header.data);
    let version = r.u32()?;
    // MeshModelClass::Load_W3D reads any newer version the same way (mods ship 5.0
    // meshes); the pre-4.1 materials are not ported.
    if version < 0x40001 {
        return Err(Error("unsupported W3D mesh version".into()));
    }
    let attributes = r.u32()?;
    // NORMAL, CAMERA_ALIGNED, SKIN and CAMERA_ORIENTED (MeshModelClass's ALIGNED and
    // ORIENTED flags stay in `attributes`; the client does not yet turn such a mesh
    // to the camera).
    if !matches!(attributes & 0xff0000, 0 | 0x10000 | 0x20000 | 0x60000) {
        return Err(Error("unsupported W3D geometry type".into()));
    }
    let name = r.name(16)?;
    let container = r.name(16)?;
    let nt = r.u32()? as usize;
    let nv = r.u32()? as usize;
    if nv == 0 || nv > MAX_VERTICES || nt == 0 || nt > MAX_TRIANGLES {
        return Err(Error("W3D mesh count limit".into()));
    }
    r.take(7 * 4)?;
    let min = r.vec3()?;
    let max = r.vec3()?;
    let sphere = (r.vec3()?, r.float()?);
    r.done()?;
    let read_vectors = |id| -> Result<Vec<[f32; 3]>> {
        let c = chunk.one(id)?;
        if c.data.len() != nv * 12 {
            return Err(Error("W3D vertex/normal count mismatch".into()));
        }
        let mut r = Reader::new(c.data);
        (0..nv).map(|_| r.vec3()).collect()
    };
    let positions = read_vectors(2)?;
    let normals = read_vectors(3)?;
    let tris = chunk.one(0x20)?;
    if tris.data.len() != nt * 32 {
        return Err(Error("W3D triangle count mismatch".into()));
    }
    let mut r = Reader::new(tris.data);
    let mut triangles = vec![];
    for _ in 0..nt {
        let tri = [r.u32()?, r.u32()?, r.u32()?];
        if tri.iter().any(|v| *v as usize >= nv) {
            return Err(Error("W3D triangle vertex out of range".into()));
        }
        r.u32()?;
        r.vec3()?;
        r.float()?;
        triangles.push(tri);
    }
    let bones = if attributes & 0xff0000 == 0x20000 {
        let c = chunk.one(0xe)?;
        if c.data.len() != nv * 8 {
            return Err(Error("W3D influence count mismatch".into()));
        }
        Some(
            c.data
                .as_chunks::<8>()
                .0
                .iter()
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .collect(),
        )
    } else {
        if chunk.children.iter().any(|c| c.id == 0xe) {
            return Err(Error(
                "W3D influences on unskinned geometry unsupported".into(),
            ));
        }
        None
    };
    Ok(Mesh {
        material: material(chunk, nv, nt, &triangles)?,
        name: format!("{container}.{name}"),
        version,
        attributes,
        vertex_count: nv,
        triangle_count: nt,
        min,
        max,
        sphere,
        positions,
        normals,
        triangles,
        bones,
    })
}
fn hierarchy(chunk: &Chunk<'_>) -> Result<Hierarchy> {
    let mut r = Reader::new(chunk.one(0x101)?.data);
    let version = r.u32()?;
    if !(0x30000..=0x40001).contains(&version) {
        return Err(Error(
            "unsupported W3D hierarchy version (pre-3.0 fixup excluded)".into(),
        ));
    }
    let name = r.name(16)?;
    let n = r.u32()? as usize;
    r.vec3()?;
    r.done()?;
    if n == 0 || n > MAX_PIVOTS {
        return Err(Error("W3D pivot count limit".into()));
    }
    let data = chunk.one(0x102)?.data;
    if data.len() != n * 60 {
        return Err(Error("W3D pivot count mismatch".into()));
    }
    let mut r = Reader::new(data);
    let mut pivots = vec![];
    for i in 0..n {
        let name = r.name(16)?;
        let parent = r.u32()?;
        let translation = r.vec3()?;
        r.vec3()?;
        let quaternion = [r.float()?, r.float()?, r.float()?, r.float()?];
        if (i == 0 && parent != u32::MAX) || (i > 0 && parent as usize >= i) {
            return Err(Error("invalid W3D hierarchy parent order".into()));
        }
        pivots.push(Pivot {
            name,
            parent: if i == 0 { None } else { Some(parent as usize) },
            translation,
            quaternion,
        });
    }
    Ok(Hierarchy {
        name,
        version,
        pivots,
    })
}
fn hlod(chunk: &Chunk<'_>) -> Result<Hlod> {
    let mut r = Reader::new(chunk.one(0x701)?.data);
    let version = r.u32()?;
    if version != 0x10000 {
        return Err(Error("unsupported W3D HLOD version".into()));
    }
    let count = r.u32()? as usize;
    let name = r.name(16)?;
    let hierarchy = r.name(16)?;
    r.done()?;
    if count == 0 || count > 32 {
        return Err(Error("W3D LOD count limit".into()));
    }
    let mut lods = vec![];
    for lod in chunk.children.iter().filter(|c| c.id == 0x702) {
        let mut r = Reader::new(lod.one(0x703)?.data);
        let n = r.u32()? as usize;
        r.float()?;
        r.done()?;
        if n > 4096 {
            return Err(Error("W3D subobject limit".into()));
        }
        let mut objects = vec![];
        for c in lod.children.iter().filter(|c| c.id == 0x704) {
            let mut r = Reader::new(c.data);
            let bone = r.u32()? as usize;
            let name = r.name(32)?;
            r.done()?;
            objects.push(SubObject { bone, name });
        }
        if objects.len() != n {
            return Err(Error("W3D subobject count mismatch".into()));
        }
        lods.push(objects);
    }
    if lods.len() != count {
        return Err(Error("W3D LOD count mismatch".into()));
    }
    Ok(Hlod {
        name,
        version,
        hierarchy,
        lods,
    })
}
/// W3D_CHUNK_MESH, W3D_CHUNK_HIERARCHY, W3D_CHUNK_ANIMATION,
/// W3D_CHUNK_COMPRESSED_ANIMATION, W3D_CHUNK_EMITTER, W3D_CHUNK_HLOD and W3D_CHUNK_BOX:
/// the top-level chunks `decode`, `animation` and `emitter` read; every other
/// top-level chunk is skipped.
pub const MESH: u32 = 0;
pub const HIERARCHY: u32 = 0x100;
pub const ANIMATION: u32 = 0x200;
pub const COMPRESSED_ANIMATION: u32 = 0x280;
pub const EMITTER: u32 = 0x500;
pub const HLOD: u32 = 0x700;
pub const BOX: u32 = 0x740;
pub const READ_CHUNKS: &[u32] = &[
    MESH,
    HIERARCHY,
    ANIMATION,
    COMPRESSED_ANIMATION,
    EMITTER,
    HLOD,
    BOX,
];
/// `w3d_file.h`'s name of a top-level chunk id.
pub fn chunk_name(id: u32) -> String {
    match id {
        0 => "MESH".into(),
        0x100 => "HIERARCHY".into(),
        0x200 => "ANIMATION".into(),
        0x280 => "COMPRESSED_ANIMATION".into(),
        0x2c0 => "MORPH_ANIMATION".into(),
        0x300 => "HMODEL".into(),
        0x400 => "LODMODEL".into(),
        0x420 => "COLLECTION".into(),
        0x440 => "POINTS".into(),
        0x460 => "LIGHT".into(),
        0x500 => "EMITTER".into(),
        0x600 => "AGGREGATE".into(),
        0x700 => "HLOD".into(),
        0x740 => "BOX".into(),
        0x750 => "NULL_OBJECT".into(),
        0x800 => "LIGHTSCAPE".into(),
        0x900 => "DAZZLE".into(),
        0xa00 => "SOUNDROBJ".into(),
        0xb00 => "SHDMESH".into(),
        _ => format!("{id:#x}"),
    }
}
/// The ids of a W3D file's top-level chunks, in file order.
pub fn top_level_chunks(data: &[u8]) -> Result<Vec<u32>> {
    Ok(chunks(data, 0, &mut 16_384)?.iter().map(|c| c.id).collect())
}
pub fn decode(data: &[u8]) -> Result<Document> {
    decode_chunks(data, true)
}
/// With `meshes` false, mesh chunks are skipped unread (hierarchy-only queries).
fn decode_chunks(data: &[u8], meshes_wanted: bool) -> Result<Document> {
    if data.is_empty() || data.len() > MAX_BYTES {
        return Err(Error("W3D file size limit".into()));
    }
    let list = chunks(data, 0, &mut 16_384)?;
    let mut meshes = vec![];
    let mut hierarchies = vec![];
    let mut hlods = vec![];
    let mut boxes = vec![];
    for c in &list {
        match c.id {
            MESH if meshes_wanted => meshes.push(mesh(c)?),
            HIERARCHY => hierarchies.push(hierarchy(c)?),
            HLOD => hlods.push(hlod(c)?),
            BOX => {
                let mut r = Reader::new(c.data);
                if r.u32()? != 0x10000 {
                    return Err(Error("unsupported W3D box version".into()));
                }
                let attributes = r.u32()?;
                let name = r.name(32)?;
                r.u32()?;
                let (center, extent) = (r.vec3()?, r.vec3()?);
                r.done()?;
                boxes.push(W3dBox {
                    name,
                    attributes,
                    center,
                    extent,
                });
            }
            _ => {}
        }
    }
    let mut names = BTreeSet::new();
    let mut total = 0;
    for m in &meshes {
        if !names.insert(m.name.to_ascii_lowercase()) {
            return Err(Error("duplicate W3D mesh name".into()));
        }
        total += m.vertex_count;
        if total > MAX_VERTICES {
            return Err(Error("W3D total vertex limit".into()));
        }
    }
    Ok(Document {
        boxes,
        chunks: list.iter().map(Chunk::info).collect(),
        meshes,
        hierarchies,
        hlods,
    })
}
#[derive(Debug, Serialize)]
pub struct FileInfo {
    pub path: String,
    pub source: Source,
    pub bytes: usize,
    pub sha256: String,
    pub document: Document,
}
fn read(vfs: &VirtualFileSystem, path: &str) -> Result<FileInfo> {
    read_chunks(vfs, path, true)
}
/// Every subobject is a box, a hidden mesh or an absent local helper.
pub const NOTHING_VISIBLE: &str = "W3D model has no visible supported meshes";
/// Load failures where the original's asset manager draws or animates nothing as
/// well (`Create_Render_Obj` or `Get_HAnim` returns NULL in a release build): a
/// missing file, a model with nothing visible, or a file without an animation.
pub fn absent_in_original(error: &Error) -> bool {
    error.0.starts_with("virtual file not found")
        || error.0 == NOTHING_VISIBLE
        || error.0 == animation::NOT_FOUND
}
/// `GameFileClass::Set_Name`: a .w3d under Art/W3D is first looked up in the
/// language's Data/<lang>/Art/W3D folder (localized models such as UITRST_SKNP).
pub(crate) fn localized_path(vfs: &VirtualFileSystem, path: &str) -> Result<String> {
    let path = normalize_path(path)?;
    if let Some(name) = path.strip_prefix("art/w3d/") {
        let localized = format!("data/english/art/w3d/{name}");
        if vfs.source(&localized).is_ok() {
            return Ok(localized);
        }
    }
    Ok(path)
}
fn read_chunks(vfs: &VirtualFileSystem, path: &str, meshes: bool) -> Result<FileInfo> {
    let path = localized_path(vfs, path)?;
    let source = vfs.source(&path)?.clone();
    if source.size > MAX_BYTES as u64 {
        return Err(Error("W3D stored size limit".into()));
    }
    let data = vfs.read(&path)?;
    Ok(FileInfo {
        path,
        source,
        bytes: data.len(),
        sha256: hash(&data),
        document: decode_chunks(&data, meshes)?,
    })
}
#[derive(Debug, Serialize)]
pub struct PosedMesh {
    pub material: Option<Material>,
    /// The mesh header's W3D_MESH_FLAG attributes.
    pub attributes: u32,
    /// The HLOD sub-object's bone (`Get_Sub_Object_Bone_Index`).
    pub bone: usize,
    pub texture_indices: Vec<usize>,
    pub name: String,
    pub vertex_count: usize,
    pub triangle_count: usize,
    #[serde(skip)]
    pub positions: Vec<[f32; 3]>,
    #[serde(skip)]
    pub normals: Vec<[f32; 3]>,
    #[serde(skip)]
    pub triangles: Vec<[u32; 3]>,
    /// A skin's file positions, each in its vertex bone's space (`MeshClass::Cast_Ray`
    /// tests these undeformed, at the mesh's own transform).
    #[serde(skip)]
    pub skin_positions: Option<Vec<[f32; 3]>>,
}
/// A top-LOD box sub-object: its prototype, HLOD bone and that bone's base pose.
#[derive(Debug, Clone, Serialize)]
pub struct ModelBox {
    pub w3d: W3dBox,
    pub bone: usize,
    pub rest: Matrix,
}
#[derive(Debug, Serialize)]
pub struct LoadedModel {
    pub textures: Vec<crate::texture::Texture>,
    pub files: Vec<FileInfo>,
    pub name: String,
    pub hierarchy: String,
    pub lod_index: usize,
    pub meshes: Vec<PosedMesh>,
    /// Each pivot's parent (`HTreeClass::Get_Parent_Index`; the root has none).
    pub parents: Vec<Option<usize>>,
    pub omitted_subobjects: Vec<String>,
    /// The top LOD's box sub-objects (omitted from drawing).
    pub boxes: Vec<ModelBox>,
    /// The base pose transform of each mesh's sub-object bone, in `meshes` order.
    pub mesh_rest: Vec<Matrix>,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub sphere: ([f32; 3], f32),
}
/// The HLOD's referenced hierarchy name and its base-pose transforms; an external
/// skeleton file is appended to `files`.
fn resolve_hierarchy(
    vfs: &VirtualFileSystem,
    files: &mut Vec<FileInfo>,
    meshes: bool,
) -> Result<(String, Vec<Matrix>)> {
    // Bone queries skip decoding mesh contents but retain the top-level chunk IDs.
    if files[0].document.hlods.is_empty()
        && ((!meshes && files[0].document.chunks.iter().any(|c| c.id == 0))
            || !files[0].document.meshes.is_empty())
    {
        // A bare mesh asset (a shell): Create_Render_Obj builds the mesh itself, with
        // no hierarchy, so its single pivot is the identity.
        return Ok((String::new(), vec![identity()]));
    }
    if files[0].document.hlods.len() != 1 {
        return Err(Error(format!(
            "model {} requires exactly one HLOD",
            files[0].path
        )));
    }
    let hname = files[0].document.hlods[0].hierarchy.clone();
    if !hname.is_empty()
        && !files[0]
            .document
            .hierarchies
            .iter()
            .any(|h| h.name.eq_ignore_ascii_case(&hname))
    {
        if !hname
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(Error("unsupported hierarchy asset name".into()));
        }
        files.push(read_chunks(vfs, &format!("art/w3d/{hname}.w3d"), meshes)?);
    }
    let hierarchy = files
        .iter()
        .flat_map(|f| &f.document.hierarchies)
        .find(|h| h.name.eq_ignore_ascii_case(&hname));
    let transforms = if hname.is_empty() {
        vec![identity()]
    } else {
        hierarchy
            .ok_or_else(|| Error("missing referenced W3D hierarchy".into()))?
            .base_transforms()?
    };
    Ok((hname, transforms))
}
/// Pristine (unanimated) bone translations by lowercase name, in pivot order:
/// what `W3DModelDraw::getPristineBonePositions` reads. Meshes are not validated.
pub fn pristine_bones(vfs: &VirtualFileSystem, path: &str) -> Result<Vec<(String, [f32; 3])>> {
    Ok(pristine_bone_transforms(vfs, path)?
        .into_iter()
        .map(|(name, m)| (name, [m[0][3], m[1][3], m[2][3]]))
        .collect())
}
/// Pristine bone transforms by lowercase name, in pivot order (`findPristineBone`).
pub fn pristine_bone_transforms(
    vfs: &VirtualFileSystem,
    path: &str,
) -> Result<Vec<(String, Matrix)>> {
    let mut files = vec![read_chunks(vfs, path, false)?];
    let (hname, transforms) = resolve_hierarchy(vfs, &mut files, false)?;
    let Some(hierarchy) = files
        .iter()
        .flat_map(|f| &f.document.hierarchies)
        .find(|h| h.name.eq_ignore_ascii_case(&hname))
    else {
        return Ok(vec![]);
    };
    Ok(hierarchy
        .pivots
        .iter()
        .zip(&transforms)
        .map(|(p, t)| (p.name.to_ascii_lowercase(), *t))
        .collect())
}
/// Resolve the HLOD's referenced hierarchy through the same verified VFS.
/// Render only supported mesh subobjects; collision boxes are inventory only.
pub fn load(vfs: &VirtualFileSystem, path: &str) -> Result<LoadedModel> {
    let mut files = vec![read(vfs, path)?];
    let (hname, transforms) = resolve_hierarchy(vfs, &mut files, true)?;
    // A bare mesh asset behaves as an HLOD holding its meshes on the root pivot.
    let bare;
    let hlod = match files[0].document.hlods.first() {
        Some(hlod) => hlod,
        None => {
            bare = Hlod {
                name: files[0].document.meshes[0].name.clone(),
                version: 0,
                hierarchy: String::new(),
                lods: vec![
                    files[0]
                        .document
                        .meshes
                        .iter()
                        .map(|m| SubObject {
                            bone: 0,
                            name: m.name.clone(),
                        })
                        .collect(),
                ],
            };
            &bare
        }
    };
    let lod_index = hlod.lods.len() - 1;
    let mut meshes = vec![];
    let mut omitted_subobjects = vec![];
    let mut boxes = vec![];
    let mut mesh_rest = vec![];
    let mut bounds_min = [f32::INFINITY; 3];
    let mut bounds_max = [f32::NEG_INFINITY; 3];
    let mut geometry = vec![];
    let mut textures: Vec<crate::texture::Texture> = vec![];
    let mut decoded_bytes = 0usize;
    let mut sphere = None;
    for sub in &hlod.lods[lod_index] {
        if sub.bone >= transforms.len() {
            return Err(Error("W3D subobject bone out of range".into()));
        }
        let mesh = files[0]
            .document
            .meshes
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case(&sub.name));
        let Some(mesh) = mesh else {
            // HLodClass::Init skips a missing local prototype when Create_Render_Obj
            // returns NULL. Stock Pathfinder HLODs reference absent toe helpers.
            // External prototypes still require on-demand loading, which is unported.
            let local = sub
                .name
                .split_once('.')
                .is_some_and(|(container, _)| container.eq_ignore_ascii_case(&hlod.name));
            if let Some(b) = files[0]
                .document
                .boxes
                .iter()
                .find(|b| b.name.eq_ignore_ascii_case(&sub.name))
            {
                boxes.push(ModelBox {
                    w3d: b.clone(),
                    bone: sub.bone,
                    rest: transforms[sub.bone],
                });
            } else if !local {
                return Err(Error(format!("unresolved W3D subobject {}", sub.name)));
            }
            omitted_subobjects.push(sub.name.clone());
            continue;
        };
        let s = (
            transform(transforms[sub.bone], mesh.sphere.0, false),
            mesh.sphere.1,
        );
        sphere = Some(sphere.map_or(s, |a| add_spheres(a, s)));
        if mesh.attributes & 0x1000 != 0 {
            omitted_subobjects.push(sub.name.clone());
            continue;
        }
        let mut positions = vec![];
        let mut normals = vec![];
        for i in 0..mesh.vertex_count {
            let bone = mesh.bones.as_ref().map_or(sub.bone, |b| usize::from(b[i]));
            let tm = *transforms
                .get(bone)
                .ok_or_else(|| Error("W3D vertex bone out of range".into()))?;
            let p = transform(tm, mesh.positions[i], false);
            let n = transform(tm, mesh.normals[i], true);
            if p.iter().chain(n.iter()).any(|v| !v.is_finite()) {
                return Err(Error("W3D pose overflow".into()));
            }
            for j in 0..3 {
                bounds_min[j] = bounds_min[j].min(p[j]);
                bounds_max[j] = bounds_max[j].max(p[j]);
            }
            for v in p.into_iter().chain(n) {
                geometry.extend(v.to_le_bytes());
            }
            positions.push(p);
            normals.push(n);
        }
        for tri in &mesh.triangles {
            for index in tri {
                geometry.extend(index.to_le_bytes());
            }
        }
        let mut texture_indices = vec![];
        if let Some(material) = &mesh.material {
            for name in &material.texture_names {
                let index = if let Some(i) = textures
                    .iter()
                    .position(|t| t.requested_name.eq_ignore_ascii_case(name))
                {
                    i
                } else {
                    let texture = crate::texture::load_mipmapped(vfs, name)?;
                    decoded_bytes += texture.image.rgba.len()
                        + texture.image.lower_mips.iter().map(Vec::len).sum::<usize>();
                    if decoded_bytes > 64 * 1024 * 1024 {
                        return Err(Error("W3D model texture memory limit".into()));
                    }
                    textures.push(texture);
                    textures.len() - 1
                };
                texture_indices.push(index);
            }
        }
        mesh_rest.push(transforms[sub.bone]);
        meshes.push(PosedMesh {
            skin_positions: mesh.bones.as_ref().map(|_| mesh.positions.clone()),
            material: mesh.material.clone(),
            attributes: mesh.attributes,
            bone: sub.bone,
            texture_indices,
            name: mesh.name.clone(),
            vertex_count: mesh.vertex_count,
            triangle_count: mesh.triangle_count,
            positions,
            normals,
            triangles: mesh.triangles.clone(),
        });
    }
    if meshes.is_empty() {
        return Err(Error(NOTHING_VISIBLE.into()));
    }
    let parents = files
        .iter()
        .flat_map(|f| &f.document.hierarchies)
        .find(|h| h.name.eq_ignore_ascii_case(&hname))
        .map_or_else(
            || vec![None],
            |h| h.pivots.iter().map(|p| p.parent).collect(),
        );
    Ok(LoadedModel {
        textures,
        name: hlod.name.clone(),
        hierarchy: hname,
        parents,
        lod_index,
        meshes,
        omitted_subobjects,
        boxes,
        mesh_rest,
        bounds_min,
        bounds_max,
        sphere: sphere.unwrap_or(([0.0; 3], 0.0)),
        files,
    })
}
/// HLodClass::Update_Obj_Space_Bounding_Volumes / SphereClass::Add_Sphere.
fn add_spheres(a: ([f32; 3], f32), b: ([f32; 3], f32)) -> ([f32; 3], f32) {
    if b.1 == 0.0 {
        return a;
    }
    let delta = [0, 1, 2].map(|i| b.0[i] - a.0[i]);
    let distance = delta.iter().map(|d| d * d).sum::<f32>().sqrt();
    if distance == 0.0 {
        return (a.0, a.1.max(b.1));
    }
    let radius = (distance + a.1 + b.1) / 2.0;
    if radius < a.1 {
        a
    } else if radius < b.1 {
        b
    } else {
        (
            std::array::from_fn(|i| a.0[i] + delta[i] * ((radius - a.1) / distance)),
            radius,
        )
    }
}

#[cfg(test)]
mod sphere_tests {
    use super::add_spheres;
    /// Source-derived SphereClass::Add_Sphere: separate, contained, concentric
    /// and zero-radius subobjects retain the original accumulation behavior.
    #[test]
    fn hlod_spheres_combine_in_subobject_order() {
        let a = ([0., 0., 0.], 2.);
        assert_eq!(add_spheres(a, ([6., 0., 0.], 2.)), ([3., 0., 0.], 5.));
        assert_eq!(add_spheres(a, ([0., 0., 0.], 3.)), ([0., 0., 0.], 3.));
        assert_eq!(add_spheres(a, ([1., 0., 0.], 0.5)), a);
        assert_eq!(add_spheres(a, ([1., 0., 0.], 8.)), ([1., 0., 0.], 8.));
        assert_eq!(add_spheres(a, ([50., 0., 0.], 0.)), a);
    }
}

#[cfg(test)]
mod material_inventory_tests {
    use std::collections::{BTreeMap, BTreeSet};
    type Inventory = BTreeMap<String, (usize, BTreeSet<String>)>;
    #[derive(Default, serde::Serialize)]
    struct Recovery {
        models: BTreeSet<String>,
        failures: BTreeSet<String>,
    }
    fn walk(c: &super::Chunk<'_>, file: &str, inventory: &mut Inventory) {
        let mut add = |key: String| {
            let entry = inventory.entry(key).or_default();
            entry.0 += 1;
            entry.1.insert(file.to_owned());
        };
        match c.id {
            0x2d if c.data.len() >= 32 => {
                let a = u32::from_le_bytes(c.data[..4].try_into().unwrap());
                add(format!(
                    "vertex material: mapper0={}, mapper1={}, flags={:#x}",
                    (a >> 16) & 255,
                    (a >> 8) & 255,
                    a & 0xff00_00ff
                ));
                let opacity = f32::from_le_bytes(c.data[24..28].try_into().unwrap());
                let translucency = f32::from_le_bytes(c.data[28..32].try_into().unwrap());
                if !(0.0..=1.0).contains(&opacity) || translucency != 0.0 {
                    add(format!(
                        "vertex material: opacity={opacity}, ignored translucency={translucency}"
                    ));
                }
            }
            0x29 => {
                for s in c.data.as_chunks::<16>().0 {
                    add(format!(
                        "shader: depth={}, mask={}, dst={}, primary={}, secondary={}, src={}, textured={}, detail color={}, detail alpha={}, alpha test={}",
                        s[0], s[1], s[3], s[5], s[6], s[7], s[8], s[9], s[10], s[12]
                    ));
                }
            }
            0x38 => {
                add(format!(
                    "pass: {} texture stages",
                    c.children.iter().filter(|k| k.id == 0x48).count()
                ));
                for child in &c.children {
                    if !matches!(child.id, 0x39 | 0x3a | 0x48) {
                        add(format!("pass child: {:#x}", child.id));
                    }
                }
            }
            0x48 => {
                for child in &c.children {
                    add(format!("texture stage child: {:#x}", child.id));
                }
            }
            0x23..=0x26 => add(format!("prelit mesh: {:#x}", c.id)),
            _ => {}
        }
        for child in &c.children {
            walk(child, file, inventory);
        }
    }
    /// Local integration: inventory all stock model/scenery material branches and
    /// preserve model names for every unsupported load, without copying game data.
    #[test]
    fn stock_material_inventory_reports_used_and_rejected_branches() {
        let Some(path) = crate::install::local() else {
            return;
        };
        let vfs = crate::vfs::VirtualFileSystem::mount(&path).unwrap();
        let mut branches = Inventory::new();
        let mut rejected = BTreeMap::<String, BTreeSet<String>>::new();
        let mut unreadable = BTreeMap::<String, BTreeSet<String>>::new();
        let mut non_mesh = BTreeSet::new();
        let mut loaded = BTreeSet::new();
        let mut recovered = BTreeMap::<String, Recovery>::new();
        let mut dxt3_models = BTreeSet::new();
        for file in vfs.list("art/w3d/").unwrap() {
            if !file.path.ends_with(".w3d") {
                continue;
            }
            let data = vfs.read(&file.path).unwrap();
            let mut budget = 1 << 20;
            let chunks = match super::chunks(&data, 0, &mut budget) {
                Ok(chunks) => chunks,
                Err(error) => {
                    unreadable.entry(error.0).or_default().insert(file.path);
                    continue;
                }
            };
            if !chunks.iter().any(|c| c.id == 0) {
                non_mesh.insert(file.path);
                continue;
            }
            for c in &chunks {
                walk(c, &file.path, &mut branches);
            }
            // HLodClass's LOD choice never matters: every stock HLOD has one LOD.
            if let Ok(doc) = super::decode(&data) {
                assert!(doc.hlods.iter().all(|h| h.lods.len() == 1), "{}", file.path);
            }
            match super::load(&vfs, &file.path) {
                Ok(model) => {
                    for texture in &model.textures {
                        if texture.image.format == "dds_dxt3" {
                            dxt3_models.insert(file.path.clone());
                        }
                        if !texture.load_failures.is_empty() {
                            let recovery = recovered
                                .entry(texture.requested_name.to_ascii_lowercase())
                                .or_default();
                            recovery.models.insert(file.path.clone());
                            recovery.failures.extend(
                                texture
                                    .load_failures
                                    .iter()
                                    .map(|f| format!("{}: {}", f.path, f.reason)),
                            );
                        }
                    }
                    loaded.insert(file.path);
                }
                Err(error) => {
                    rejected.entry(error.0).or_default().insert(file.path);
                }
            }
        }
        // An explicit INI reference establishes a dependency, not that every
        // exported model is used. Maps/scripts can also request models directly.
        let interesting: BTreeSet<_> = recovered
            .values()
            .flat_map(|r| &r.models)
            .chain(rejected.values().flatten())
            .chain(&dxt3_models)
            .cloned()
            .collect();
        let mut ini_references = BTreeMap::<String, BTreeSet<String>>::new();
        for file in vfs.list("data/ini/").unwrap() {
            if !file.path.ends_with(".ini") {
                continue;
            }
            for line in crate::ini::lines(&vfs.read(&file.path).unwrap(), &file.path).unwrap() {
                let mut tokens = crate::ini::Tokens::new(&line.text);
                if !tokens
                    .next()
                    .is_some_and(|s| s.to_ascii_lowercase().contains("model"))
                {
                    continue;
                }
                for token in tokens {
                    let name = token.trim_matches('"').to_ascii_lowercase();
                    let model = format!("art/w3d/{}.w3d", name.trim_end_matches(".w3d"));
                    if interesting.contains(&model) {
                        ini_references
                            .entry(model)
                            .or_default()
                            .insert(format!("{}:{}", file.path, line.number));
                    }
                }
            }
        }
        let mut dxt3_textures = BTreeSet::new();
        for file in vfs.list("art/textures/").unwrap() {
            if !file.path.ends_with(".dds") {
                continue;
            }
            let bytes = vfs.read(&file.path).unwrap();
            if bytes.get(84..88) != Some(b"DXT3".as_slice()) {
                continue;
            }
            let texture = crate::texture::load_mipmapped(
                &vfs,
                file.path.strip_prefix("art/textures/").unwrap(),
            )
            .unwrap();
            assert_eq!(texture.image.format, "dds_dxt3");
            assert!(texture.load_failures.is_empty());
            dxt3_textures.insert(file.path);
        }
        let artifact = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../artifacts/w3d-material-inventory.json");
        std::fs::create_dir_all(artifact.parent().unwrap()).unwrap();
        std::fs::write(&artifact, serde_json::to_vec_pretty(&serde_json::json!({
            "evidence": "local integration; material metadata and load boundaries, not runtime compatibility",
            "branches": branches, "loaded": loaded, "rejected": rejected,
            "unreadable": unreadable, "non_mesh": non_mesh,
            "texture_recovery": recovered, "explicit_ini_model_references": ini_references,
            "dxt3_models": dxt3_models, "dxt3_textures": dxt3_textures,
        })).unwrap()).unwrap();
        assert!(
            loaded.len() > 1000,
            "stock model inventory must reach the installation"
        );
        for name in [
            "abbtcmdhqa",
            "avsolodrn",
            "cbairport2",
            "pmfountain3",
            "cmsmpyra",
            "cbcthdrl_dsng",
            "cbeurocnd2_dn",
            "ubsnatk_n",
            "locater01",
            "locater02",
            "exempsphere",
            "wb_light1",
            "wb_light2",
            "wb_light3",
            "cine_flag",
            "extestobject",
            "nbptower_s",
            "nbptower_ds",
            "nbptower_es",
            "nbptower_ns",
            "nbptower_dns",
            "nbptower_ens",
            "cbtsmlrtl2_esn",
            "cbtaltower_n",
            "cbtaltower_dn",
            "cbtaltower_ng",
            "cbtaltower_dng",
        ] {
            assert!(
                loaded.contains(&format!("art/w3d/{name}.w3d")),
                "newly supported model {name}; see {}",
                artifact.display()
            );
        }
        assert_eq!(dxt3_textures.len(), 9);
        for name in [
            "nbptower_s",
            "cbtsmlrtl2_esn",
            "cbtaltower_n",
            "extestobject",
        ] {
            assert!(
                ini_references.contains_key(&format!("art/w3d/{name}.w3d")),
                "stock INI dependency {name}"
            );
        }
        assert!(
            recovered["housecolor2_s.tga"]
                .models
                .contains("art/w3d/nbptower_s.w3d")
        );
        assert!(
            recovered["back.jpg"]
                .models
                .contains("art/w3d/cine_flag.w3d")
        );
        eprintln!(
            "{} loaded models; {} load boundary groups; inventory: {}",
            loaded.len(),
            rejected.len(),
            artifact.display()
        );
    }
}
