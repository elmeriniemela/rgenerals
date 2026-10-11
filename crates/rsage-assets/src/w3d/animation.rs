//! Original raw W3D animation subset and Generals' non-interpolating HTree path.
use super::*;
#[derive(Debug, Serialize)]
pub struct Channel {
    pub first: u16,
    pub last: u16,
    pub kind: u16,
    pub pivot: u16,
    pub vector_len: u16,
    pub ignored_trailing_bytes: usize,
    #[serde(skip)]
    pub data: Vec<f32>,
}
impl Channel {
    pub fn value(&self, frame: i32) -> [f32; 4] {
        if frame < i32::from(self.first) || frame > i32::from(self.last) {
            return if self.kind == 6 {
                [0.0, 0.0, 0.0, 1.0]
            } else {
                [0.0; 4]
            };
        }
        let mut out = [0.0; 4];
        let n = usize::from(self.vector_len);
        let offset = (frame - i32::from(self.first)) as usize * n;
        out[..n].copy_from_slice(&self.data[offset..offset + n]);
        out
    }
}
#[derive(Debug, Serialize)]
pub struct Clip {
    pub version: u32,
    pub name: String,
    pub hierarchy: String,
    pub frame_count: u32,
    pub frame_rate: u32,
    pub channels: Vec<Channel>,
}
pub fn decode(data: &[u8]) -> Result<Clip> {
    if data.is_empty() || data.len() > MAX_BYTES {
        return Err(Error("animation size limit".into()));
    }
    let list = chunks(data, 0, &mut 16_384)?;
    if list.len() != 1 || list[0].id != 0x200 {
        return Err(Error("unsupported animation: require raw W3D".into()));
    }
    let root = &list[0];
    only(root, &[0x201, 0x202])?; // Bit channels/compressed data are not needed by this clip.
    let mut r = Reader::new(root.one(0x201)?.data);
    let version = r.u32()?;
    if version != 0x40001 {
        return Err(Error("unsupported raw animation version".into()));
    }
    let name = r.name(16)?;
    let hierarchy = r.name(16)?;
    let frame_count = r.u32()?;
    let frame_rate = r.u32()?;
    r.done()?;
    if frame_count == 0 || frame_count > 65_536 || frame_rate == 0 || frame_rate > 240 {
        return Err(Error("animation frame/rate limit".into()));
    }
    let mut channels = vec![];
    for chunk in root.children.iter().filter(|c| c.id == 0x202) {
        if channels.len() >= 4096 * 4 {
            return Err(Error("animation channel count limit".into()));
        }
        let mut r = Reader::new(chunk.data);
        let mut u16word =
            || -> Result<u16> { Ok(u16::from_le_bytes(r.take(2)?.try_into().unwrap())) };
        let first = u16word()?;
        let last = u16word()?;
        let vector_len = u16word()?;
        let kind = u16word()?;
        let pivot = u16word()?;
        u16word()?; // exporter padding is not necessarily zero
        if first > last
            || u32::from(last) >= frame_count
            || !matches!((kind, vector_len), (0..=2, 1) | (6, 4))
        {
            return Err(Error("unsupported animation channel/range".into()));
        }
        let n = (usize::from(last) - usize::from(first) + 1) * usize::from(vector_len);
        let data = (0..n).map(|_| r.float()).collect::<Result<Vec<_>>>()?;
        // Original MotionChannel::Load_W3D skips exporter excess bytes.
        let ignored_trailing_bytes = chunk.data.len() - r.pos;
        channels.push(Channel {
            first,
            last,
            kind,
            pivot,
            vector_len,
            ignored_trailing_bytes,
            data,
        });
    }
    Ok(Clip {
        version,
        name: format!("{hierarchy}.{name}"),
        hierarchy,
        frame_count,
        frame_rate,
        channels,
    })
}
#[derive(Debug, Serialize)]
pub struct LoadedClip {
    pub content_fingerprint: String,
    pub path: String,
    pub source: Source,
    pub bytes: usize,
    pub sha256: String,
    pub clip: Clip,
}
pub fn hierarchy(model: &LoadedModel) -> Result<&Hierarchy> {
    model
        .files
        .iter()
        .flat_map(|f| &f.document.hierarchies)
        .find(|h| h.name.eq_ignore_ascii_case(&model.hierarchy))
        .ok_or_else(|| Error("animation requires model hierarchy".into()))
}
pub fn load(vfs: &VirtualFileSystem, path: &str, model: &LoadedModel) -> Result<LoadedClip> {
    let path = normalize_path(path)?;
    let source = vfs.source(&path)?.clone();
    if source.size > MAX_BYTES as u64 {
        return Err(Error("animation stored size limit".into()));
    }
    let data = vfs.read(&path)?;
    let clip = decode(&data)?;
    let tree = hierarchy(model)?;
    if !clip.hierarchy.eq_ignore_ascii_case(&tree.name) {
        return Err(Error("animation/model hierarchy mismatch".into()));
    }
    if clip
        .channels
        .iter()
        .any(|c| usize::from(c.pivot) >= tree.pivots.len())
    {
        return Err(Error(
            "animation pivot outside hierarchy unsupported".into(),
        ));
    }
    Ok(LoadedClip {
        content_fingerprint: vfs.fingerprint.clone(),
        path,
        source,
        bytes: data.len(),
        sha256: hash(&data),
        clip,
    })
}
#[derive(Debug, Serialize)]
pub struct PoseMesh {
    pub name: String,
    #[serde(skip)]
    pub positions: Vec<[f32; 3]>,
    #[serde(skip)]
    pub normals: Vec<[f32; 3]>,
}
#[derive(Debug, Serialize)]
pub struct Pose {
    pub requested_frame: f32,
    pub sampled_frame: i32,
    pub transforms_sha256: String,
    pub geometry_sha256: String,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub meshes: Vec<PoseMesh>,
}
/// Original raw overload rounds with Float_To_Long and resets frames >= NumFrames.
/// No interpolation, quaternion normalization, or root animation is introduced.
pub fn transforms(clip: &Clip, tree: &Hierarchy, frame: f32) -> Result<(i32, Vec<Matrix>)> {
    if !frame.is_finite() || frame.abs() > 1_000_000.0 {
        return Err(Error("animation sample frame limit".into()));
    }
    if !clip.hierarchy.eq_ignore_ascii_case(&tree.name) || tree.pivots.is_empty() {
        return Err(Error("animation hierarchy mismatch/empty".into()));
    }
    let mut sampled = frame.round_ties_even() as i32;
    if sampled >= clip.frame_count as i32 {
        sampled = 0;
    }
    let mut nodes = vec![[None; 4]; tree.pivots.len()];
    for c in &clip.channels {
        let node = nodes
            .get_mut(usize::from(c.pivot))
            .ok_or_else(|| Error("animation pivot outside hierarchy unsupported".into()))?;
        node[if c.kind == 6 { 3 } else { usize::from(c.kind) }] = Some(c); // original last assignment wins
    }
    let mut out = vec![identity()];
    for (i, p) in tree.pivots.iter().enumerate().skip(1) {
        let parent = p
            .parent
            .filter(|v| *v < i)
            .ok_or_else(|| Error("animation parent order".into()))?;
        let mut tm = multiply(out[parent], local_transform(p));
        let trans: [f32; 3] =
            std::array::from_fn(|axis| nodes[i][axis].map_or(0.0, |c| c.value(sampled)[0]));
        for row in &mut tm {
            row[3] += row[0] * trans[0] + row[1] * trans[1] + row[2] * trans[2];
        }
        if let Some(q) = nodes[i][3] {
            tm = multiply(tm, rotation(q.value(sampled), [0.0; 3]));
        }
        if tm.iter().flatten().any(|v| !v.is_finite()) {
            return Err(Error("animation transform overflow".into()));
        }
        out.push(tm);
    }
    Ok((sampled, out))
}
pub fn sample(model: &LoadedModel, clip: &Clip, frame: f32) -> Result<Pose> {
    let (sampled_frame, transforms) = transforms(clip, hierarchy(model)?, frame)?;
    let transform_bytes: Vec<u8> = transforms
        .iter()
        .flatten()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let mut geometry = vec![];
    let mut meshes = vec![];
    let mut bounds_min = [f32::INFINITY; 3];
    let mut bounds_max = [f32::NEG_INFINITY; 3];
    let doc = &model.files[0].document;
    let hlod = &doc.hlods[0];
    for posed in &model.meshes {
        let source = doc
            .meshes
            .iter()
            .find(|m| m.name == posed.name)
            .ok_or_else(|| Error("animation mesh source missing".into()))?;
        let sub = hlod.lods[model.lod_index]
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(&posed.name))
            .ok_or_else(|| Error("animation attachment missing".into()))?;
        let mut positions = vec![];
        let mut normals = vec![];
        for i in 0..source.vertex_count {
            let bone = source
                .bones
                .as_ref()
                .map_or(sub.bone, |b| usize::from(b[i]));
            let tm = *transforms
                .get(bone)
                .ok_or_else(|| Error("animation vertex bone out of range".into()))?;
            let p = transform(tm, source.positions[i], false);
            let n = transform(tm, source.normals[i], true);
            if p.iter().chain(&n).any(|v| !v.is_finite()) {
                return Err(Error("animation pose overflow".into()));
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
        for tri in &source.triangles {
            for v in tri {
                geometry.extend(v.to_le_bytes());
            }
        }
        meshes.push(PoseMesh {
            name: posed.name.clone(),
            positions,
            normals,
        });
    }
    Ok(Pose {
        requested_frame: frame,
        sampled_frame,
        transforms_sha256: hash(&transform_bytes),
        geometry_sha256: hash(&geometry),
        bounds_min,
        bounds_max,
        meshes,
    })
}
/// Original ANIM_MODE_LOOP branch subtracts NumFrames-1 once, then resets if
/// still beyond it. The host supplies deterministic tick deltas instead of clocks.
pub fn advance_loop(frame: f32, delta: f32, frame_count: u32) -> f32 {
    let mut frame = frame + delta;
    let end = frame_count as f32 - 1.0;
    if frame >= end {
        frame -= end;
    }
    if frame >= end {
        frame = 0.0;
    }
    frame
}
#[derive(Serialize)]
pub struct Inspection<'a> {
    pub animation: &'a LoadedClip,
    pub poses: Vec<Pose>,
}
