//! Raw and compressed W3D animation with the original HTree sampling paths.
use super::*;
mod compressed;
mod filters;
const MAX_VALUES: usize = 8_000_000;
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
    /// Packed timecode plus binary-movement flag, empty for uniform samples.
    #[serde(skip)]
    pub timecodes: Vec<u32>,
    pub interpolated: bool,
}
impl Channel {
    pub fn value(&self, frame: i32) -> [f32; 4] {
        if self.interpolated {
            return self.sample(frame.max(0) as f32);
        }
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
/// `BitChannelClass` or `TimeCodedBitChannelClass` visibility, separate from
/// explicit HideSubObject flags. Timecoded visibility uses the last reached key.
#[derive(Debug, Serialize)]
pub struct BitChannel {
    pub first: u16,
    pub last: u16,
    pub pivot: u16,
    pub default: bool,
    pub ignored_trailing_bytes: usize,
    #[serde(skip)]
    pub bits: Vec<u8>,
    #[serde(skip)]
    pub timecodes: Vec<u32>,
}
impl BitChannel {
    pub fn value(&self, frame: i32) -> bool {
        if !self.timecodes.is_empty() {
            let index = self
                .timecodes
                .partition_point(|t| (t & 0x7fff_ffff) as i32 <= frame)
                .saturating_sub(1);
            return self.timecodes[index] & 0x8000_0000 != 0;
        }
        if frame < i32::from(self.first) || frame > i32::from(self.last) {
            return self.default;
        }
        let bit = (frame - i32::from(self.first)) as usize;
        self.bits[bit / 8] & (1 << (bit % 8)) != 0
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
    pub bit_channels: Vec<BitChannel>,
    /// None for raw clips; 0 is timecoded, 1 adaptive delta.
    pub flavor: Option<u16>,
    /// HRaw/CompressedAnimClass::NumNodes from the clip's declared hierarchy.
    /// None for a decoded clip not yet bound through the verified VFS.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pivot_count: Option<usize>,
}
/// The file holds no animation at all (stock INI names some clips that do not exist).
pub const NOT_FOUND: &str = "animation not found";
pub fn decode(data: &[u8]) -> Result<Clip> {
    if data.is_empty() || data.len() > MAX_BYTES {
        return Err(Error("animation size limit".into()));
    }
    let list = chunks(data, 0, &mut 16_384)?;
    // Construction scaffolds embed their raw clip beside the hierarchy/meshes.
    // A standalone clip and an embedded clip share the same channel decoder.
    let mut animations = list
        .iter()
        .filter(|c| matches!(c.id, super::ANIMATION | super::COMPRESSED_ANIMATION));
    let Some(root) = animations.next() else {
        // A morph animation (W3D_CHUNK_MORPH_ANIMATION) is an unported format.
        return Err(Error(if list.iter().any(|c| c.id == 0x2c0) {
            "unsupported animation: require raw or compressed W3D".into()
        } else {
            NOT_FOUND.into()
        }));
    };
    if animations.next().is_some() {
        return Err(Error(
            "unsupported animation: ambiguous embedded clips".into(),
        ));
    }
    if root.id == 0x280 {
        return compressed::decode(root);
    }
    only(root, &[0x201, 0x202, 0x203])?;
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
    let mut budget = MAX_VALUES;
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
        // HRawAnimClass::add_channel keeps only X, Y, Z, XR, YR, ZR and Q: a channel
        // of another type (some mods export type 15) loads and is dropped.
        let used = kind <= 6;
        if first > last
            || u32::from(last) >= frame_count
            || (used && !matches!((kind, vector_len), (0..=2, 1) | (6, 4)))
        {
            return Err(Error("unsupported animation channel/range".into()));
        }
        let n = (usize::from(last) - usize::from(first) + 1) * usize::from(vector_len);
        budget = budget
            .checked_sub(n)
            .ok_or_else(|| Error("animation decoded value limit".into()))?;
        let data = (0..n).map(|_| r.float()).collect::<Result<Vec<_>>>()?;
        if !used {
            continue;
        }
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
            timecodes: vec![],
            interpolated: false,
        });
    }
    let mut bit_channels = vec![];
    for chunk in root.children.iter().filter(|c| c.id == 0x203) {
        if channels.len() + bit_channels.len() >= 16_384 {
            return Err(Error("animation channel count limit".into()));
        }
        let mut r = Reader::new(chunk.data);
        let first = u16::from_le_bytes(r.take(2)?.try_into().unwrap());
        let last = u16::from_le_bytes(r.take(2)?.try_into().unwrap());
        let kind = u16::from_le_bytes(r.take(2)?.try_into().unwrap());
        let pivot = u16::from_le_bytes(r.take(2)?.try_into().unwrap());
        let default = r.take(1)?[0] == 1;
        if first > last || u32::from(last) >= frame_count || kind != 0 {
            return Err(Error("unsupported bit channel/range".into()));
        }
        let bytes = (usize::from(last) - usize::from(first) + 1).div_ceil(8);
        let bits = r.take(bytes)?.to_vec();
        bit_channels.push(BitChannel {
            first,
            last,
            pivot,
            default,
            bits,
            timecodes: vec![],
            ignored_trailing_bytes: chunk.data.len() - r.pos,
        });
    }
    Ok(Clip {
        version,
        name: format!("{hierarchy}.{name}"),
        hierarchy,
        frame_count,
        frame_rate,
        channels,
        bit_channels,
        flavor: None,
        pivot_count: None,
    })
}
#[derive(Debug, Serialize)]
pub struct LoadedClip {
    /// Verified hierarchy file when it differs from the model's loaded hierarchy.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hierarchy_file: Option<HierarchyFile>,
    pub path: String,
    pub source: Source,
    pub bytes: usize,
    pub sha256: String,
    pub clip: Clip,
}
#[derive(Debug, Serialize)]
pub struct HierarchyFile {
    pub path: String,
    pub source: Source,
    pub sha256: String,
}
fn declared_pivots(data: &[u8], name: &str) -> Result<Option<usize>> {
    let roots = chunks(data, 0, &mut 16_384)?;
    for chunk in roots.iter().filter(|c| c.id == 0x100) {
        let tree = super::hierarchy(chunk)?;
        if tree.name.eq_ignore_ascii_case(name) {
            return Ok(Some(tree.pivots.len()));
        }
    }
    Ok(None)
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
    let path = localized_path(vfs, path)?;
    let source = vfs.source(&path)?.clone();
    if source.size > MAX_BYTES as u64 {
        return Err(Error("animation stored size limit".into()));
    }
    let data = vfs.read(&path)?;
    let mut clip = decode(&data)?;
    let tree = hierarchy(model)?;
    // HLodClass::Set_Animation does not compare hierarchy names. HAnim loads its
    // own NumNodes, and HTree applies their common pivot indices to the target.
    let mut hierarchy_file = None;
    let count = if clip.hierarchy.eq_ignore_ascii_case(&tree.name) {
        tree.pivots.len()
    } else if let Some(count) = model
        .files
        .iter()
        .flat_map(|f| &f.document.hierarchies)
        .find(|h| h.name.eq_ignore_ascii_case(&clip.hierarchy))
        .map(|h| h.pivots.len())
    {
        count
    } else if let Some(count) = declared_pivots(&data, &clip.hierarchy)? {
        count
    } else {
        let path = localized_path(
            vfs,
            &format!("art/w3d/{}.w3d", clip.hierarchy.to_ascii_lowercase()),
        )?;
        let source = vfs.source(&path)?.clone();
        if source.size > MAX_BYTES as u64 {
            return Err(Error("animation hierarchy stored size limit".into()));
        }
        let bytes = vfs.read(&path)?;
        let count = declared_pivots(&bytes, &clip.hierarchy)?
            .ok_or_else(|| Error("animation declared hierarchy missing".into()))?;
        hierarchy_file = Some(HierarchyFile {
            path,
            source,
            sha256: hash(&bytes),
        });
        count
    };
    clip.pivot_count = Some(count);
    if clip.channels.iter().any(|c| usize::from(c.pivot) >= count)
        || clip
            .bit_channels
            .iter()
            .any(|c| usize::from(c.pivot) >= count)
    {
        return Err(Error(
            "animation pivot outside declared hierarchy unsupported".into(),
        ));
    }
    Ok(LoadedClip {
        hierarchy_file,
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
    pub visible: bool,
    #[serde(skip)]
    pub positions: Vec<[f32; 3]>,
    #[serde(skip)]
    pub normals: Vec<[f32; 3]>,
}
#[derive(Debug, Default, Serialize)]
pub struct Pose {
    pub requested_frame: f32,
    pub sampled_frame: i32,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub meshes: Vec<PoseMesh>,
}
/// Reusable HTree buffers. Raw clips round/reset frames; compressed clips preserve
/// fractional sampling. Neither path normalizes quaternions or animates the root.
#[derive(Default)]
pub struct Workspace {
    pub transforms: Vec<Matrix>,
    nodes: Vec<[Option<usize>; 4]>,
    pub visibility: Vec<bool>,
}
pub fn transforms(clip: &Clip, tree: &Hierarchy, frame: f32) -> Result<(i32, Vec<Matrix>)> {
    let mut workspace = Workspace::default();
    let sampled = transforms_into(clip, tree, frame, &[], &mut workspace)?;
    Ok((sampled, workspace.transforms))
}
pub fn transforms_into(
    clip: &Clip,
    tree: &Hierarchy,
    frame: f32,
    controls: &[(usize, Matrix)],
    workspace: &mut Workspace,
) -> Result<i32> {
    if !frame.is_finite() || frame.abs() > 1_000_000.0 {
        return Err(Error("animation sample frame limit".into()));
    }
    if tree.pivots.is_empty()
        || (clip.pivot_count.is_none() && !clip.hierarchy.eq_ignore_ascii_case(&tree.name))
    {
        return Err(Error("unbound animation hierarchy mismatch/empty".into()));
    }
    let source_pivots = clip.pivot_count.unwrap_or(tree.pivots.len());
    if source_pivots == 0 || source_pivots > MAX_PIVOTS {
        return Err(Error("animation pivot count limit".into()));
    }
    let mut sampled = if clip.flavor.is_some() {
        frame.max(0.0) as i32
    } else {
        rgenerals_compat::numeric::float_to_long_nearest(frame)
    };
    if clip.flavor.is_none() && sampled >= clip.frame_count as i32 {
        sampled = 0;
    }
    workspace.nodes.clear();
    workspace.nodes.resize(tree.pivots.len(), [None; 4]);
    let nodes = &mut workspace.nodes;
    for (index, c) in clip.channels.iter().enumerate() {
        let pivot = usize::from(c.pivot);
        if pivot >= source_pivots {
            return Err(Error(
                "animation pivot outside declared hierarchy unsupported".into(),
            ));
        }
        // The target may have fewer pivots than the animation skeleton.
        if let Some(node) = nodes.get_mut(pivot) {
            node[if c.kind == 6 { 3 } else { usize::from(c.kind) }] = Some(index);
        }
    }
    workspace.visibility.clear();
    workspace.visibility.resize(tree.pivots.len(), true);
    for channel in &clip.bit_channels {
        let pivot = usize::from(channel.pivot);
        if pivot >= source_pivots {
            return Err(Error(
                "animation visibility pivot outside declared hierarchy".into(),
            ));
        }
        if pivot != 0
            && let Some(value) = workspace.visibility.get_mut(pivot)
        {
            *value = channel.value(sampled);
        }
    }
    let value = |index: usize| {
        if clip.flavor.is_some() {
            clip.channels[index].sample(frame.max(0.0))
        } else {
            clip.channels[index].value(sampled)
        }
    };
    let out = &mut workspace.transforms;
    out.clear();
    out.push(identity());
    for (i, p) in tree.pivots.iter().enumerate().skip(1) {
        let parent = p
            .parent
            .filter(|v| *v < i)
            .ok_or_else(|| Error("animation parent order".into()))?;
        let mut tm = multiply(out[parent], local_transform(p));
        let trans: [f32; 3] =
            std::array::from_fn(|axis| nodes[i][axis].map_or(0.0, |c| value(c)[0]));
        for row in &mut tm {
            row[3] += row[0] * trans[0] + row[1] * trans[1] + row[2] * trans[2];
        }
        if let Some(q) = nodes[i][3] {
            tm = multiply(tm, rotation(value(q), [0.0; 3]));
        }
        for (_, control) in controls.iter().filter(|(pivot, _)| *pivot == i) {
            tm = multiply(tm, *control);
            workspace.visibility[i] = true;
        }
        if tm.iter().flatten().any(|v| !v.is_finite()) {
            return Err(Error("animation transform overflow".into()));
        }
        out.push(tm);
    }
    Ok(sampled)
}
/// Evaluate into reusable buffers without diagnostics or byte serialization.
pub fn sample_into(
    model: &LoadedModel,
    clip: &Clip,
    frame: f32,
    workspace: &mut Workspace,
    pose: &mut Pose,
) -> Result<()> {
    sample_controlled_into(model, clip, frame, &[], workspace, pose)
}
/// A clip of no channels for the hierarchy: sampling it gives the base pose.
pub fn bind_clip(model: &LoadedModel) -> Result<Clip> {
    let tree = hierarchy(model)?;
    Ok(Clip {
        version: 0,
        name: format!("{}.bind", tree.name),
        hierarchy: tree.name.clone(),
        frame_count: 1,
        frame_rate: 30,
        channels: vec![],
        bit_channels: vec![],
        flavor: None,
        pivot_count: Some(tree.pivots.len()),
    })
}
/// The pivot index of a bone by name (`HTreeClass::Get_Bone_Index`; 0 when absent).
pub fn bone_index(model: &LoadedModel, name: &str) -> usize {
    hierarchy(model).map_or(0, |tree| {
        tree.pivots
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(name))
            .unwrap_or(0)
    })
}
/// `sample_into` with `Capture_Bone`/`Control_Bone` overrides: each controlled pivot's
/// transform is post-multiplied by its control, so its children follow.
pub fn sample_controlled_into(
    model: &LoadedModel,
    clip: &Clip,
    frame: f32,
    controls: &[(usize, Matrix)],
    workspace: &mut Workspace,
    pose: &mut Pose,
) -> Result<()> {
    let sampled_frame = transforms_into(clip, hierarchy(model)?, frame, controls, workspace)?;
    let mut bounds_min = [f32::INFINITY; 3];
    let mut bounds_max = [f32::NEG_INFINITY; 3];
    let doc = &model.files[0].document;
    let hlod = &doc.hlods[0];
    pose.meshes.resize_with(model.meshes.len(), || PoseMesh {
        name: String::new(),
        visible: true,
        positions: vec![],
        normals: vec![],
    });
    for (mesh_index, posed) in model.meshes.iter().enumerate() {
        let source = doc
            .meshes
            .iter()
            .find(|m| m.name == posed.name)
            .ok_or_else(|| Error("animation mesh source missing".into()))?;
        let sub = hlod.lods[model.lod_index]
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(&posed.name))
            .ok_or_else(|| Error("animation attachment missing".into()))?;
        let output = &mut pose.meshes[mesh_index];
        if output.name != posed.name {
            output.name.clone_from(&posed.name);
        }
        output.visible = *workspace
            .visibility
            .get(sub.bone)
            .ok_or_else(|| Error("animation attachment bone out of range".into()))?;
        let positions = &mut output.positions;
        let normals = &mut output.normals;
        positions.clear();
        normals.clear();
        let bone_of = |bone: usize| {
            workspace
                .transforms
                .get(bone)
                .copied()
                .ok_or_else(|| Error("animation vertex bone out of range".into()))
        };
        // A rigid mesh follows its attachment bone alone.
        let rigid = match &source.bones {
            None => Some(bone_of(sub.bone)?),
            Some(_) => None,
        };
        let count = source.vertex_count;
        let source_positions = &source.positions[..count];
        let source_normals = &source.normals[..count];
        let mut finite = true;
        for i in 0..count {
            let tm = match (rigid, &source.bones) {
                (Some(tm), _) => tm,
                (None, Some(b)) => bone_of(usize::from(b[i]))?,
                (None, None) => unreachable!(),
            };
            let p = transform(tm, source_positions[i], false);
            let n = transform(tm, source_normals[i], true);
            finite &= p.iter().chain(&n).all(|v| v.is_finite());
            for j in 0..3 {
                bounds_min[j] = bounds_min[j].min(p[j]);
                bounds_max[j] = bounds_max[j].max(p[j]);
            }
            positions.push(p);
            normals.push(n);
        }
        if !finite {
            return Err(Error("animation pose overflow".into()));
        }
    }
    pose.requested_frame = frame;
    pose.sampled_frame = sampled_frame;
    pose.bounds_min = bounds_min;
    pose.bounds_max = bounds_max;
    Ok(())
}
pub fn sample(model: &LoadedModel, clip: &Clip, frame: f32) -> Result<Pose> {
    let mut pose = Pose::default();
    let mut workspace = Workspace::default();
    sample_into(model, clip, frame, &mut workspace, &mut pose)?;
    Ok(pose)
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

/// Bone transforms by lowercase name in pivot order at the first (or last) frame of the
/// clip at `clip_path` on the model at `model_path`: a drawable's animated bones in a
/// MANUAL condition state (START_FRAME_FIRST or START_FRAME_LAST).
pub fn bone_transforms_at(
    vfs: &VirtualFileSystem,
    model_path: &str,
    clip_path: &str,
    last_frame: bool,
) -> Result<Vec<(String, Matrix)>> {
    let model = super::load(vfs, model_path)?;
    let clip = load(vfs, clip_path, &model)?.clip;
    let frame = if last_frame {
        clip.frame_count.saturating_sub(1) as f32
    } else {
        0.0
    };
    let tree = hierarchy(&model)?;
    let (_, transforms) = transforms(&clip, tree, frame)?;
    Ok(tree
        .pivots
        .iter()
        .zip(transforms)
        .map(|(p, t)| (p.name.to_ascii_lowercase(), t))
        .collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Source-derived HTree index intersection in both size directions. Target-only
    /// pivots keep their base transforms and source-only channels are not visited.
    #[test]
    fn cross_hierarchy_sampling_intersects_pivots_without_retargeting_names() {
        let pivot = |name: &str, parent, translation| Pivot {
            name: name.into(),
            parent,
            translation,
            quaternion: [0.0, 0.0, 0.0, 1.0],
        };
        let mut tree = Hierarchy {
            name: "DAMAGED".into(),
            version: 0x40001,
            pivots: vec![
                pivot("root", None, [0.0; 3]),
                pivot("different_name", Some(0), [10.0, 0.0, 0.0]),
                pivot("target_only", Some(1), [0.0, 5.0, 0.0]),
            ],
        };
        let mut clip = Clip {
            version: 0x40001,
            name: "SOURCE.TEST".into(),
            hierarchy: "SOURCE".into(),
            frame_count: 2,
            frame_rate: 30,
            flavor: None,
            pivot_count: Some(2),
            channels: vec![Channel {
                first: 0,
                last: 1,
                kind: 0,
                pivot: 1,
                vector_len: 1,
                ignored_trailing_bytes: 0,
                data: vec![2.0, 4.0],
                timecodes: vec![],
                interpolated: false,
            }],
            bit_channels: vec![],
        };
        for flavor in [None, Some(1)] {
            clip.flavor = flavor;
            clip.channels[0].interpolated = flavor.is_some();
            let (_, transforms) = super::transforms(&clip, &tree, 0.0).unwrap();
            assert_eq!(transforms[1][0][3], 12.0);
            assert_eq!(transforms[2][0][3], 12.0);
            assert_eq!(transforms[2][1][3], 5.0);
        }
        clip.pivot_count = Some(3);
        clip.channels[0].pivot = 2;
        tree.pivots.pop();
        let (_, transforms) = super::transforms(&clip, &tree, 0.0).unwrap();
        assert_eq!(
            transforms[1][0][3], 10.0,
            "a channel beyond the target is not read"
        );
        clip.pivot_count = Some(2);
        assert!(
            super::transforms(&clip, &tree, 0.0).is_err(),
            "source channel bounds still apply"
        );
        clip.pivot_count = None;
        assert!(
            super::transforms(&clip, &tree, 0.0).is_err(),
            "cross-hierarchy sampling requires verified source binding"
        );
    }
    /// Source-derived raw HTree rounding, last channel assignment, root visibility,
    /// independent child visibility and Capture_Update forcing a controlled bone on.
    #[test]
    fn visibility_sampling_rounds_raw_frames_and_keeps_controlled_bones_visible() {
        let pivot = |name: &str, parent| Pivot {
            name: name.into(),
            parent,
            translation: [0.0; 3],
            quaternion: [0.0, 0.0, 0.0, 1.0],
        };
        let tree = Hierarchy {
            name: "SKL".into(),
            version: 0x40001,
            pivots: vec![
                pivot("root", None),
                pivot("parent", Some(0)),
                pivot("child", Some(1)),
            ],
        };
        let bits = |pivot, bits| BitChannel {
            first: 0,
            last: 3,
            pivot,
            default: true,
            ignored_trailing_bytes: 0,
            bits: vec![bits],
            timecodes: vec![],
        };
        let clip = Clip {
            version: 0x40001,
            name: "SKL.TEST".into(),
            hierarchy: "SKL".into(),
            frame_count: 4,
            frame_rate: 30,
            flavor: None,
            pivot_count: None,
            channels: vec![],
            bit_channels: vec![bits(0, 0), bits(1, 0xff), bits(1, 1)],
        };
        let mut workspace = Workspace::default();
        assert_eq!(
            transforms_into(&clip, &tree, 1.5, &[], &mut workspace).unwrap(),
            2
        );
        assert_eq!(workspace.visibility, [true, false, true]);
        assert_eq!(
            transforms_into(&clip, &tree, 0.5, &[], &mut workspace).unwrap(),
            0
        );
        assert_eq!(workspace.visibility, [true, true, true]);
        assert_eq!(
            transforms_into(&clip, &tree, 3.8, &[], &mut workspace).unwrap(),
            0
        );
        transforms_into(&clip, &tree, 1.5, &[(1, identity())], &mut workspace).unwrap();
        assert_eq!(workspace.visibility, [true, true, true]);
    }
}
