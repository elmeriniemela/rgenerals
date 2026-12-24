//! `ParticleEmitterDefClass::Load_W3D` (part_ldr.cpp): a W3D_CHUNK_EMITTER
//! prototype, the render object `ParticleEmitterClass::Create_From_Definition` builds.
use super::*;

/// A keyframed emitter property (`ParticlePropertyStruct`): the start value at time
/// zero, a random spread and later (time in seconds, value) keys.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Property<T> {
    pub start: T,
    pub rand: T,
    pub keys: Vec<(f32, T)>,
}
/// `Vector3Randomizer` from a W3dVolumeRandomizerStruct (`Create_Randomizer`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Randomizer {
    /// Vector3SolidBoxRandomizer: each axis uniform in ±extent.
    SolidBox([f32; 3]),
    SolidSphere(f32),
    HollowSphere(f32),
    /// Vector3SolidCylinderRandomizer: x along ±extent, y/z within the radius.
    SolidCylinder {
        extent: f32,
        radius: f32,
    },
}
impl Randomizer {
    fn new(class: u32, v: [f32; 3]) -> Option<Self> {
        Some(match class {
            0 => Randomizer::SolidBox(v.map(|x| x.max(0.0))),
            1 => Randomizer::SolidSphere(v[0].max(0.0)),
            2 => Randomizer::HollowSphere(v[0].max(0.0)),
            3 => Randomizer::SolidCylinder {
                extent: v[0].max(0.0),
                radius: v[1].max(0.0),
            },
            _ => return None,
        })
    }
}
/// The W3dShaderStruct fields the point group's shader uses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct EmitterShader {
    pub depth_compare: u8,
    pub depth_mask: u8,
    pub dest_blend: u8,
    pub pri_gradient: u8,
    pub src_blend: u8,
    pub texturing: u8,
    pub alpha_test: u8,
}
/// W3D_EMITTER_RENDER_MODE_TRI_PARTICLES.
pub const RENDER_TRIS: u32 = 0;
/// W3D_EMITTER_RENDER_MODE_QUAD_PARTICLES.
pub const RENDER_QUADS: u32 = 1;
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EmitterDef {
    pub name: String,
    pub version: u32,
    pub texture: String,
    /// Seconds.
    pub lifetime: f32,
    /// Bursts a second.
    pub emission_rate: f32,
    /// Particles before the emitter completes; zero emits forever.
    pub max_emissions: f32,
    /// Units a second.
    pub velocity: [f32; 3],
    /// Units a second squared.
    pub acceleration: [f32; 3],
    pub burst_size: u32,
    pub creation_volume: Option<Randomizer>,
    pub velocity_random: Option<Randomizer>,
    pub outward_velocity: f32,
    pub velocity_inherit: f32,
    pub shader: EmitterShader,
    pub render_mode: u32,
    /// Log2 of the texture's frame grid rows (W3D_EMITTER_FRAME_MODE_*).
    pub frame_mode: u32,
    /// RGB in 0..1.
    pub color: Property<[f32; 3]>,
    pub opacity: Property<f32>,
    pub size: Property<f32>,
    /// Rotations a second.
    pub rotation: Property<f32>,
    /// Initial orientation spread in rotations.
    pub orientation_random: f32,
    pub frame: Property<f32>,
    /// Seconds (W3D_CHUNK_EMITTER_EXTRA_INFO).
    pub future_start: f32,
}

fn rgb(b: &[u8]) -> [f32; 3] {
    [b[0], b[1], b[2]].map(|c| f32::from(c) / 255.0)
}
/// The rest of a chunk read the way `ChunkLoadClass::Read` does: a short read leaves
/// the remaining fields zero.
fn padded(data: &[u8], len: usize) -> Vec<u8> {
    let mut out = data.to_vec();
    out.resize(len.max(data.len()), 0);
    out
}
/// A key count, then (time, value) pairs: the start key and `count` more.
fn keyed(data: &[u8], header: usize, count: u32, rand: f32) -> Result<Property<f32>> {
    let rest = &data[header.min(data.len())..];
    let pairs: Vec<(f32, f32)> = rest
        .as_chunks::<8>()
        .0
        .iter()
        .map(|k| {
            let mut r = Reader::new(k);
            Ok((r.float()?, r.float()?))
        })
        .collect::<Result<_>>()?;
    let start = pairs.first().map_or(0.0, |p| p.1);
    let keys = (1..=count as usize)
        .map(|i| pairs.get(i).copied().unwrap_or_default())
        .collect();
    Ok(Property { start, rand, keys })
}
fn float_at(data: &[u8], at: usize) -> Result<f32> {
    Reader::new(&data[at..at + 4]).float()
}
fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}

/// `ParticleEmitterDefClass::Load_W3D` for one W3D_CHUNK_EMITTER.
fn emitter(chunk: &Chunk<'_>) -> Result<EmitterDef> {
    let mut r = Reader::new(chunk.one(0x501)?.data);
    let version = r.u32()?;
    let name = r.name(16)?;
    if version <= 0x10000 {
        // Convert_To_Ver2 picks its shader from the texture's alpha channel.
        return Err(Error("pre-2.0 W3D emitters unsupported".into()));
    }
    let info = padded(chunk.one(0x503)?.data, 332);
    let texture = Reader::new(&info[..260]).name(260)?;
    let f = |i: usize| float_at(&info, 260 + 4 * i);
    let mut def = EmitterDef {
        name,
        version,
        texture,
        lifetime: f(2)?,
        emission_rate: f(3)?,
        max_emissions: f(4)?,
        velocity: [f(10)?, f(11)?, f(12)?],
        acceleration: [f(13)?, f(14)?, f(15)?],
        burst_size: 1,
        creation_volume: None,
        velocity_random: None,
        outward_velocity: 0.0,
        velocity_inherit: 0.0,
        shader: EmitterShader::default(),
        render_mode: 0,
        frame_mode: 0,
        color: Property::default(),
        opacity: Property::default(),
        size: Property::default(),
        rotation: Property::default(),
        orientation_random: 0.0,
        frame: Property::default(),
        future_start: 0.0,
    };
    // W3dEmitterInfoStructV2.
    let v2 = padded(chunk.one(0x504)?.data, 124);
    let volume = |at: usize| -> Result<Option<Randomizer>> {
        Ok(Randomizer::new(
            u32_at(&v2, at),
            [
                float_at(&v2, at + 4)?,
                float_at(&v2, at + 8)?,
                float_at(&v2, at + 12)?,
            ],
        ))
    };
    def.burst_size = u32_at(&v2, 0);
    def.creation_volume = volume(4)?;
    def.velocity_random = volume(36)?;
    def.outward_velocity = float_at(&v2, 68)?;
    def.velocity_inherit = float_at(&v2, 72)?;
    let s = &v2[76..92];
    def.shader = EmitterShader {
        depth_compare: s[0],
        depth_mask: s[1],
        dest_blend: s[3],
        pri_gradient: s[5],
        src_blend: s[7],
        texturing: s[8],
        alpha_test: s[12],
    };
    def.render_mode = u32_at(&v2, 92);
    def.frame_mode = u32_at(&v2, 96).min(4);
    // W3dEmitterPropertyStruct, then the color, opacity and size keys.
    let props = chunk.one(0x505)?.data;
    let head = padded(props, 40);
    let counts = [0, 4, 8].map(|at| u32_at(&head, at).saturating_sub(1) as usize);
    let mut keys = Reader::new(&props[40.min(props.len())..]);
    let mut next = |color: bool| -> Result<(f32, [f32; 3])> {
        let Ok(k) = keys.take(8) else {
            return Ok((0.0, [0.0; 3]));
        };
        let t = float_at(k, 0)?;
        Ok(if color {
            (t, rgb(&k[4..]))
        } else {
            (t, [float_at(k, 4)?, 0.0, 0.0])
        })
    };
    let color_rand = rgb(&head[12..16]);
    def.color = Property {
        start: next(true)?.1,
        rand: color_rand,
        keys: (0..counts[0]).map(|_| next(true)).collect::<Result<_>>()?,
    };
    // Read_Props: a black last key with a color spread ends at minus the spread.
    if def.color.keys.len() > 1
        && let Some(last) = def.color.keys.last_mut()
        && last.1 == [0.0; 3]
        && color_rand.iter().any(|c| *c > 0.0)
    {
        last.1 = color_rand.map(|c| -c);
    }
    let mut scalar = |n: usize, rand: f32| -> Result<Property<f32>> {
        let start = next(false)?.1[0];
        let keys = (0..n)
            .map(|_| next(false).map(|(t, v)| (t, v[0])))
            .collect::<Result<_>>()?;
        Ok(Property { start, rand, keys })
    };
    def.opacity = scalar(counts[1], float_at(&head, 16)?)?;
    def.size = scalar(counts[2], float_at(&head, 20)?)?;
    for c in &chunk.children {
        match c.id {
            // W3dEmitterRotationHeaderStruct: count, random, orientation random.
            0x50a => {
                let h = padded(c.data, 16);
                def.rotation = keyed(c.data, 16, u32_at(&h, 0), float_at(&h, 4)?)?;
                def.orientation_random = float_at(&h, 8)?;
            }
            // W3dEmitterFrameHeaderStruct: count, random.
            0x50b => {
                let h = padded(c.data, 16);
                def.frame = keyed(c.data, 16, u32_at(&h, 0), float_at(&h, 4)?)?;
            }
            0x50e => def.future_start = float_at(&padded(c.data, 4), 0)?,
            _ => {}
        }
    }
    Ok(def)
}

/// The emitter prototypes of a decoded file, in file order.
pub fn decode(data: &[u8]) -> Result<Vec<EmitterDef>> {
    if data.is_empty() || data.len() > MAX_BYTES {
        return Err(Error("W3D file size limit".into()));
    }
    chunks(data, 0, &mut 16_384)?
        .iter()
        .filter(|c| c.id == EMITTER)
        .map(emitter)
        .collect()
}
/// `Create_Render_Obj` of an emitter-only model file: its first emitter prototype.
pub fn load(vfs: &VirtualFileSystem, path: &str) -> Result<EmitterDef> {
    let path = localized_path(vfs, path)?;
    decode(&vfs.read(&path)?)?
        .into_iter()
        .next()
        .ok_or_else(|| Error("W3D file has no emitter".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Local integration: the fire hydrant's spray, its only stock use.
    #[test]
    fn stock_hydrant_emitter_decodes() {
        let Some(path) = crate::install::local() else {
            return;
        };
        let vfs = crate::vfs::VirtualFileSystem::mount(&path).unwrap();
        let def = load(&vfs, "art/w3d/exhydrant.w3d").unwrap();
        assert_eq!(def.name, "EXHydrant");
        assert_eq!(def.texture, "exhydrant.tga");
        assert_eq!((def.lifetime, def.burst_size, def.render_mode), (1.5, 5, 1));
        assert!((def.velocity[2] - 80.0).abs() < 1e-3 && def.velocity[..2] == [0.0; 2]);
        assert_eq!(def.acceleration, [0.0, 0.0, -100.0]);
        assert_eq!(def.creation_volume, Some(Randomizer::SolidBox([0.1; 3])));
        assert_eq!(def.outward_velocity, 7.0);
        assert_eq!(def.color.keys.len(), 1);
        assert_eq!(def.color.keys[0].0, 1.5);
        assert_eq!(
            def.opacity,
            Property {
                start: 1.0,
                rand: 0.0,
                keys: vec![]
            }
        );
        assert_eq!(
            (def.size.start, def.size.rand, def.size.keys[0].1),
            (1.5, 1.0, 1.0)
        );
        assert_eq!(
            (
                def.shader.src_blend,
                def.shader.dest_blend,
                def.shader.alpha_test
            ),
            (1, 0, 1)
        );
        let leaves = load(&vfs, "art/w3d/exleaffall.w3d").unwrap();
        assert_eq!((leaves.frame_mode, leaves.rotation.keys.len()), (2, 1));
        assert!((leaves.orientation_random - 0.17).abs() < 1e-6);
    }
}
