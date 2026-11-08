use rsage_assets::{profile, vfs::VirtualFileSystem, w3d};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};
fn chunk(id: u32, data: &[u8], container: bool) -> Vec<u8> {
    let mut out = id.to_le_bytes().to_vec();
    out.extend(((data.len() as u32) | if container { 0x80000000 } else { 0 }).to_le_bytes());
    out.extend(data);
    out
}
fn name(text: &str, n: usize) -> Vec<u8> {
    let mut out = vec![0; n];
    out[..text.len()].copy_from_slice(text.as_bytes());
    out
}
fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}
fn floats(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}
fn hierarchy(pivots: &[u8], n: u32) -> Vec<u8> {
    let mut h = words(&[0x40001]);
    h.extend(name("SKL", 16));
    h.extend(words(&[n]));
    h.extend([0; 12]);
    let mut data = chunk(0x101, &h, false);
    data.extend(chunk(0x102, pivots, false));
    chunk(0x100, &data, true)
}
fn pivot(text: &str, parent: u32, t: [f32; 3]) -> Vec<u8> {
    let mut p = name(text, 16);
    p.extend(words(&[parent]));
    p.extend(floats(&t));
    p.extend(floats(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]));
    p
}
fn model(bone: u16, index: u32) -> Vec<u8> {
    model_with_subobject(bone, index, None)
}
fn model_with_subobject(bone: u16, index: u32, missing: Option<&str>) -> Vec<u8> {
    let mut h = words(&[0x40002, 0x20000]);
    h.extend(name("BODY", 16));
    h.extend(name("SKN", 16));
    h.extend(words(&[1, 3, 1, 0, 0, 0, 0, 0, 0]));
    h.extend(floats(&[0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]));
    assert_eq!(h.len(), 116);
    let mut mesh = chunk(0x1f, &h, false);
    mesh.extend(chunk(
        2,
        &floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
        false,
    ));
    mesh.extend(chunk(3, &floats(&[0.0, 0.0, 1.0].repeat(3)), false));
    let mut tri = words(&[0, 1, index, 13]);
    tri.extend(floats(&[0.0, 0.0, 1.0, 0.0]));
    mesh.extend(chunk(0x20, &tri, false));
    let mut influences = vec![];
    for b in [bone, 0, bone] {
        influences.extend(b.to_le_bytes());
        influences.extend([0; 6]);
    }
    mesh.extend(chunk(0xe, &influences, false));
    let mut header = words(&[0x10000, 1]);
    header.extend(name("SKN", 16));
    header.extend(name("SKL", 16));
    let mut lodheader = words(&[if missing.is_some() { 2 } else { 1 }]);
    lodheader.extend(f32::MAX.to_le_bytes());
    let mut sub = words(&[0]);
    sub.extend(name("SKN.BODY", 32));
    let mut lod = chunk(0x703, &lodheader, false);
    lod.extend(chunk(0x704, &sub, false));
    if let Some(missing) = missing {
        let mut sub = words(&[0]);
        sub.extend(name(missing, 32));
        lod.extend(chunk(0x704, &sub, false));
    }
    let mut hlod = chunk(0x701, &header, false);
    hlod.extend(chunk(0x702, &lod, true));
    let mut out = chunk(0, &mesh, true);
    out.extend(chunk(0x700, &hlod, true));
    out
}
#[test]
fn source_derived_original_base_pose_and_skin_transform_bits_match() {
    let vectors: Value =
        serde_json::from_str(include_str!("../../../tools/w3d_vectors.json")).unwrap();
    for case in vectors["cases"].as_array().unwrap() {
        let pivots: Vec<u8> = case["pivots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b.as_u64().unwrap() as u8)
            .collect();
        let doc = w3d::decode(&hierarchy(&pivots, (pivots.len() / 60) as u32)).unwrap();
        let transforms = doc.hierarchies[0].base_transforms().unwrap();
        let matrices: Vec<Vec<u32>> = transforms
            .iter()
            .map(|m| m.iter().flatten().map(|v| v.to_bits()).collect())
            .collect();
        assert_eq!(
            json!(matrices),
            case["expected"]["transforms"],
            "{}",
            case["name"]
        );
        let mut vertices = vec![];
        for v in case["vertices"].as_array().unwrap() {
            let bone = v[0].as_u64().unwrap() as usize;
            let values: Vec<f32> = v.as_array().unwrap()[1..]
                .iter()
                .map(|b| f32::from_bits(b.as_u64().unwrap() as u32))
                .collect();
            let p = w3d::transform(transforms[bone], values[..3].try_into().unwrap(), false);
            let n = w3d::transform(transforms[bone], values[3..].try_into().unwrap(), true);
            vertices.push(p.into_iter().chain(n).map(f32::to_bits).collect::<Vec<_>>());
        }
        assert_eq!(
            json!(vertices),
            case["expected"]["vertices"],
            "{}",
            case["name"]
        );
    }
}
#[test]
fn bounded_chunks_mesh_indices_pivots_and_float_values_reject_malformed_data() {
    let good = model(1, 2);
    let doc = w3d::decode(&good).unwrap();
    assert_eq!(doc.meshes[0].triangles, [[0, 1, 2]]);
    assert_eq!(doc.meshes[0].bones.as_ref().unwrap(), &[1, 0, 1]);
    assert_eq!(doc.hlods[0].lods[0][0].name, "SKN.BODY");
    assert!(w3d::decode(&model(1, 3)).is_err());
    let mut p = pivot("root", u32::MAX, [99.0, 0.0, 0.0]);
    p.extend(pivot("child", 0, [1.0, 2.0, 3.0]));
    let good = hierarchy(&p, 2);
    for len in 0..good.len() {
        assert!(w3d::decode(&good[..len]).is_err(), "truncation {len}");
    }
    for offset in [16, 76] {
        let mut bad = p.clone();
        bad[offset..offset + 4].copy_from_slice(&1u32.to_le_bytes());
        assert!(w3d::decode(&hierarchy(&bad, 2)).is_err());
    }
    let mut bad = p.clone();
    bad[20..24].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(w3d::decode(&hierarchy(&bad, 2)).is_err());
    assert!(w3d::decode(&hierarchy(&p, 4097)).is_err());
    let mut duplicate = chunk(0x101, &[0; 36], false);
    duplicate.extend(chunk(0x101, &[0; 36], false));
    assert!(w3d::decode(&chunk(0x100, &duplicate, true)).is_err());
    let mut nested = chunk(99, &[], false);
    for _ in 0..18 {
        nested = chunk(99, &nested, true);
    }
    assert!(w3d::decode(&nested).is_err());
}
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
#[test]
fn model_resolves_verified_external_hierarchy_and_rejects_missing_bones() {
    let temp = Temp(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../target/test-w3d/{}", std::process::id())),
    );
    let zh = temp.0.join("zh");
    let generals = temp.0.join("generals");
    fs::create_dir_all(zh.join("art/w3d")).unwrap();
    fs::create_dir_all(&generals).unwrap();
    let path = zh.join("art/w3d/skn.w3d");
    fs::write(&path, model(1, 2)).unwrap();
    let mut pivots = pivot("root", u32::MAX, [99.0, 99.0, 99.0]);
    pivots.extend(pivot("child", 0, [1.0, 2.0, 3.0]));
    fs::write(zh.join("art/w3d/skl.w3d"), hierarchy(&pivots, 2)).unwrap();
    let mount = || {
        VirtualFileSystem::mount(
            &profile::audit(&generals, &zh, "synthetic W3D fixture".into())
                .unwrap()
                .profile,
        )
        .unwrap()
    };
    let model = w3d::load(&mount(), "ART\\W3D\\SKN.W3D").unwrap();
    assert_eq!(model.files.len(), 2);
    assert_eq!(
        model.meshes[0].positions,
        [[1.0, 2.0, 3.0], [1.0, 0.0, 0.0], [1.0, 3.0, 3.0]]
    );
    assert_eq!(model.bounds_min, [1.0, 0.0, 0.0]);
    assert_eq!(model.bounds_max, [1.0, 3.0, 3.0]);
    // Synthetic model: the normal path must reuse geometry storage and omit hashes.
    let clip = w3d::animation::decode(&raw_animation(&[], 4)).unwrap();
    let mut workspace = w3d::animation::Workspace::default();
    let mut pose = w3d::animation::Pose::default();
    w3d::animation::sample_into(&model, &clip, 0.0, &mut workspace, &mut pose).unwrap();
    let positions = pose.meshes[0].positions.as_ptr();
    let normals = pose.meshes[0].normals.as_ptr();
    let transforms = workspace.transforms.as_ptr();
    for frame in [1.0, 2.0, 3.0, 4.0, -1.0, 0.5, 1.5] {
        w3d::animation::sample_into(&model, &clip, frame, &mut workspace, &mut pose).unwrap();
        assert!(pose.geometry_sha256.is_empty() && pose.transforms_sha256.is_empty());
        assert_eq!(pose.meshes[0].positions.as_ptr(), positions);
        assert_eq!(pose.meshes[0].normals.as_ptr(), normals);
        assert_eq!(workspace.transforms.as_ptr(), transforms);
        w3d::animation::hash_pose(&model, &workspace, &mut pose);
        let inspected = w3d::animation::sample(&model, &clip, frame).unwrap();
        assert_eq!(pose.geometry_sha256, inspected.geometry_sha256);
        assert_eq!(pose.transforms_sha256, inspected.transforms_sha256);
    }
    fs::write(
        &path,
        model_with_subobject(1, 2, Some("skn.missing_helper")),
    )
    .unwrap();
    let local = w3d::load(&mount(), "art/w3d/skn.w3d").unwrap();
    assert_eq!(local.meshes.len(), 1);
    assert_eq!(local.omitted_subobjects, ["skn.missing_helper"]);
    fs::write(&path, model_with_subobject(1, 2, Some("external.mesh"))).unwrap();
    assert!(w3d::load(&mount(), "art/w3d/skn.w3d").is_err());
    fs::write(&path, self::model(2, 2)).unwrap();
    assert!(w3d::load(&mount(), "art/w3d/skn.w3d").is_err());
    fs::remove_file(zh.join("art/w3d/skl.w3d")).unwrap();
    assert!(w3d::load(&mount(), "art/w3d/skn.w3d").is_err());
}

fn dds(block: &[u8]) -> Vec<u8> {
    let mut out = vec![0; 128];
    out[..4].copy_from_slice(b"DDS ");
    for (offset, v) in [(4, 124u32), (12, 4), (16, 4), (76, 32), (80, 4)] {
        out[offset..offset + 4].copy_from_slice(&v.to_le_bytes());
    }
    out[84..88].copy_from_slice(b"DXT1");
    out.extend(block);
    out
}
#[test]
fn original_uv_and_dxt1_dxt5_cpu_fallback_vectors_match() {
    use rsage_assets::texture;
    let vectors: Value =
        serde_json::from_str(include_str!("../../../tools/material_vectors.json")).unwrap();
    let input: Vec<f32> = vectors["uv_bits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| f32::from_bits(v.as_u64().unwrap() as u32))
        .collect();
    let output: Vec<u32> = input
        .as_chunks::<2>()
        .0
        .iter()
        .flat_map(|v| w3d::texture_coordinate(v[0], v[1]).map(f32::to_bits))
        .collect();
    assert_eq!(json!(output), vectors["expected_uv_bits"]);
    for case in vectors["dds_cases"].as_array().unwrap() {
        let block: Vec<u8> = case["block"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u8)
            .collect();
        let mut data = dds(&block);
        if case["format"] == "DXT5" {
            data[84..88].copy_from_slice(b"DXT5");
        }
        let image = texture::decode_dds(&data).unwrap();
        assert_eq!(json!(image.rgba), case["rgba"], "{}", case["name"]);
        assert_eq!(image.width, 4);
        assert_eq!(image.height, 4);
        assert!(serde_json::to_value(image).unwrap().get("rgba").is_none());
    }
    let good = dds(&[0; 8]);
    for n in 0..good.len() {
        assert!(texture::decode_dds(&good[..n]).is_err());
    }
    for (offset, value) in [(16, 4097u32), (16, 3), (28, 4), (112, 0x200)] {
        let mut bad = good.clone();
        bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        assert!(texture::decode_dds(&bad).is_err());
    }
    let mut extra = good.clone();
    extra.push(0);
    assert!(texture::decode_dds(&extra).is_err());
}
#[test]
fn tga_dx8_orientation_channels_alpha_and_bounds() {
    use rsage_assets::texture;
    // Synthetic 2x2 canonical top-left RGBA. Exercise all four TGA origins.
    let pixels = [
        [1, 2, 3, 4],
        [5, 6, 7, 8],
        [9, 10, 11, 12],
        [13, 14, 15, 16],
    ];
    for desc in [8, 0x18, 0x28, 0x38] {
        for bpp in [3, 4] {
            let mut data = vec![0; 18];
            data[2] = 2;
            data[12] = 2;
            data[14] = 2;
            data[16] = bpp * 8;
            data[17] = if bpp == 3 { desc & 0xf0 } else { desc };
            for y in 0..2 {
                for x in 0..2 {
                    let sy = if desc & 0x20 == 0 { 1 - y } else { y };
                    let sx = if desc & 0x10 != 0 { 1 - x } else { x };
                    let p = pixels[sy * 2 + sx];
                    data.extend([p[2], p[1], p[0]]);
                    if bpp == 4 {
                        data.push(p[3]);
                    }
                }
            }
            let mut expected = pixels.concat();
            if bpp == 3 {
                for p in expected.as_chunks_mut::<4>().0 {
                    p[3] = 255;
                }
            }
            assert_eq!(texture::decode_tga(&data).unwrap().rgba, expected);
            for n in 0..data.len() {
                assert!(texture::decode_tga(&data[..n]).is_err());
            }
            for (offset, value) in [(1, 1), (2, 10), (16, 16), (17, 0xc8)] {
                let mut bad = data.clone();
                bad[offset] = value;
                assert!(texture::decode_tga(&bad).is_err());
            }
        }
    }
}
fn materials(texture_ids: &[u32], uv: &[f32], shader: [u8; 16]) -> Vec<u8> {
    materials_with(texture_ids, uv, shader, chunk(0x32, b"a.tga\0", false))
}
/// `first_texture`: the first W3D_CHUNK_TEXTURE's children.
fn materials_with(
    texture_ids: &[u32],
    uv: &[f32],
    shader: [u8; 16],
    first_texture: Vec<u8>,
) -> Vec<u8> {
    let mut out = chunk(0x28, &words(&[1, 1, 1, 2]), false);
    out.extend(chunk(0x29, &shader, false));
    let mut mat = chunk(0x2c, b"test\0", false);
    let mut info = words(&[0]);
    info.extend([255, 255, 255, 0, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    info.extend(floats(&[0.0, 1.0, 0.0]));
    mat.extend(chunk(0x2d, &info, false));
    out.extend(chunk(0x2a, &chunk(0x2b, &mat, true), true));
    let mut textures = chunk(0x31, &first_texture, true);
    textures.extend(chunk(0x31, &chunk(0x32, b"b.tga\0", false), true));
    out.extend(chunk(0x30, &textures, true));
    let mut pass = chunk(0x39, &words(&[0]), false);
    pass.extend(chunk(0x3a, &words(&[0]), false));
    let mut stage = chunk(0x49, &words(texture_ids), false);
    stage.extend(chunk(0x4a, &floats(uv), false));
    pass.extend(chunk(0x48, &stage, true));
    out.extend(chunk(0x38, &pass, true));
    out
}
fn textured_model(ids: &[u32], uv: &[f32], shader: [u8; 16]) -> Vec<u8> {
    material_model(materials(ids, uv, shader))
}
fn material_model(material_data: Vec<u8>) -> Vec<u8> {
    let original = model(1, 2);
    let mesh_size = (u32::from_le_bytes(original[4..8].try_into().unwrap()) & 0x7fffffff) as usize;
    let mut mesh = original[8..8 + mesh_size].to_vec();
    mesh.extend(material_data);
    let mut out = chunk(0, &mesh, true);
    out.extend(&original[8 + mesh_size..]);
    out
}
#[test]
fn material_binding_indices_counts_and_unsupported_branches() {
    let shader = [3, 1, 0, 0, 2, 1, 0, 1, 1, 0, 0, 2, 0, 0, 0, 2];
    let uv = [0.0, 0.0, 1.0, 1.0, 0.5, 0.25];
    let original = w3d::decode(&model(1, 2)).unwrap();
    let decoded = w3d::decode(&textured_model(&[1], &uv, shader)).unwrap();
    assert_eq!(
        decoded.meshes[0].geometry_sha256,
        original.meshes[0].geometry_sha256
    );
    let mat = decoded.meshes[0].material.as_ref().unwrap();
    assert_eq!(mat.texture_names, ["a.tga", "b.tga"]);
    assert_eq!(mat.triangle_texture_ids, [1]);
    assert_eq!(mat.uvs, [[0.0, 1.0], [1.0, 0.0], [0.5, 0.75]]);
    assert!(!mat.additive());
    assert!(mat.depth_write());
    for ids in [&[][..], &[2][..], &[0, 1][..]] {
        assert!(w3d::decode(&textured_model(ids, &uv, shader)).is_err());
    }
    // MeshModelClass::read_texture_ids: 0xffffffff leaves the face untextured.
    let decoded = w3d::decode(&textured_model(&[u32::MAX], &uv, shader)).unwrap();
    let mat = decoded.meshes[0].material.as_ref().unwrap();
    assert_eq!(mat.triangle_texture_ids, [usize::MAX]);
    // W3D_CHUNK_TEXTURE_INFO (attributes, animation type, frame count, rate) is read past.
    let mut texture = chunk(0x32, b"a.tga\0", false);
    let mut info = vec![1, 0, 0, 0];
    info.extend(words(&[0]));
    info.extend(floats(&[0.0]));
    texture.extend(chunk(0x33, &info, false));
    let model = material_model(materials_with(&[0], &uv, shader, texture));
    let mat = w3d::decode(&model).unwrap().meshes[0]
        .material
        .clone()
        .unwrap();
    assert_eq!(mat.texture_names, ["a.tga", "b.tga"]);
    assert!(w3d::decode(&textured_model(&[0], &uv[..4], shader)).is_err());
    // A NaN coordinate (the stock Raptor has one) decodes as zero.
    let mut baduv = uv;
    baduv[0] = f32::NAN;
    let decoded = w3d::decode(&textured_model(&[0], &baduv, shader)).unwrap();
    let mat = decoded.meshes[0].material.as_ref().unwrap();
    assert_eq!(mat.uvs[0][0], 0.0);
    for i in [0, 5, 6, 7, 8, 9, 10, 12, 13, 14] {
        let mut bad = shader;
        bad[i] = 99;
        assert!(w3d::decode(&textured_model(&[0], &uv, bad)).is_err());
    }
}

#[test]
fn texture_vfs_prefers_dds_preserves_sources_and_fails_unsupported_content() {
    use rsage_assets::texture;
    let temp = Temp(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../target/test-textures/{}", std::process::id())),
    );
    let zh = temp.0.join("zh");
    let generals = temp.0.join("generals");
    fs::create_dir_all(zh.join("art/textures")).unwrap();
    fs::create_dir_all(&generals).unwrap();
    let mut tga = vec![0; 18];
    tga[2] = 2;
    tga[12] = 1;
    tga[14] = 1;
    tga[16] = 32;
    tga[17] = 0x28;
    tga.extend([1, 2, 3, 4]);
    fs::write(zh.join("art/textures/a.tga"), &tga).unwrap();
    fs::write(zh.join("art/textures/a.dds"), dds(&[0; 8])).unwrap();
    let mount = || {
        VirtualFileSystem::mount(
            &profile::audit(&generals, &zh, "synthetic texture fixture".into())
                .unwrap()
                .profile,
        )
        .unwrap()
    };
    let selected = texture::load(&mount(), "A.TGA").unwrap();
    assert_eq!(selected.path, "art/textures/a.dds");
    assert_eq!(selected.image.width, 4);
    for name in ["../a.tga", "sub/a.tga", "a.png", "/a.tga"] {
        assert!(texture::load(&mount(), name).is_err());
    }
    fs::write(zh.join("art/textures/a.dds"), b"bad").unwrap();
    assert!(texture::load(&mount(), "a.tga").is_err());
    fs::remove_file(zh.join("art/textures/a.dds")).unwrap();
    let selected = texture::load(&mount(), "A.TGA").unwrap();
    assert_eq!(selected.path, "art/textures/a.tga");
    assert_eq!(selected.image.rgba, [3, 2, 1, 4]);
    fs::remove_file(zh.join("art/textures/a.tga")).unwrap();
    assert!(texture::load(&mount(), "a.tga").is_err());
}
#[test]
fn per_triangle_textures_and_duplicate_stages_are_checked() {
    let shader = [3, 1, 0, 0, 2, 1, 0, 1, 1, 0, 0, 2, 0, 0, 0, 2];
    let uv = [0.0; 6];
    let original = model(1, 2);
    let size = (u32::from_le_bytes(original[4..8].try_into().unwrap()) & 0x7fffffff) as usize;
    let mut geometry = vec![];
    let mut pos = 8;
    while pos < 8 + size {
        let id = u32::from_le_bytes(original[pos..pos + 4].try_into().unwrap());
        let n = u32::from_le_bytes(original[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let mut data = original[pos + 8..pos + 8 + n].to_vec();
        if id == 0x1f {
            data[40..44].copy_from_slice(&2u32.to_le_bytes());
        }
        if id == 0x20 {
            let second = data.clone();
            data.extend(second);
        }
        geometry.extend(chunk(id, &data, false));
        pos += 8 + n;
    }
    let mut mesh = geometry.clone();
    mesh.extend(materials(&[0, 1], &uv, shader));
    let decoded = w3d::decode(&chunk(0, &mesh, true)).unwrap();
    assert_eq!(
        decoded.meshes[0]
            .material
            .as_ref()
            .unwrap()
            .triangle_texture_ids,
        [0, 1]
    );
    let mut duplicate = geometry;
    duplicate.extend(materials(&[0, 1], &uv, shader));
    duplicate.extend(materials(&[0, 1], &uv, shader));
    assert!(w3d::decode(&chunk(0, &duplicate, true)).is_err());
}

fn raw_animation(channels: &[Vec<u8>], frames: u32) -> Vec<u8> {
    let mut h = words(&[0x40001]);
    h.extend(name("IDLE", 16));
    h.extend(name("SKL", 16));
    h.extend(words(&[frames, 30]));
    let mut data = chunk(0x201, &h, false);
    for c in channels {
        data.extend(chunk(0x202, c, false));
    }
    chunk(0x200, &data, true)
}
#[test]
fn original_raw_animation_sampling_pose_bits_and_loop_quirks_match() {
    use w3d::animation;
    let vectors: Value =
        serde_json::from_str(include_str!("../../../tools/animation_vectors.json")).unwrap();
    let bytes = |value: &Value| {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u8)
            .collect::<Vec<_>>()
    };
    let common = &vectors["inputs"];
    let pivots = bytes(&common["pivots"]);
    let tree = w3d::decode(&hierarchy(&pivots, (pivots.len() / 60) as u32)).unwrap();
    for case in vectors["cases"].as_array().unwrap() {
        let channels = case
            .get("channels")
            .unwrap_or(&common["channels"])
            .as_array()
            .unwrap()
            .iter()
            .map(bytes)
            .collect::<Vec<_>>();
        let clip = animation::decode(&raw_animation(&channels, 4)).unwrap();
        let mut frame = f32::from_bits(case["frame_bits"].as_u64().unwrap() as u32);
        if case["advance"].as_bool().unwrap() {
            frame = animation::advance_loop(
                frame,
                f32::from_bits(case["delta_bits"].as_u64().unwrap() as u32),
                4,
            );
        }
        assert_eq!(
            frame.to_bits(),
            case["expected"]["frame_bits"].as_u64().unwrap() as u32
        );
        let (sampled, transforms) =
            animation::transforms(&clip, &tree.hierarchies[0], frame).unwrap();
        assert_eq!(json!(sampled), case["expected"]["sampled_frame"]);
        let bits = transforms
            .iter()
            .map(|m| m.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        assert_eq!(
            json!(bits),
            case["expected"]["transforms"],
            "{}",
            case["name"]
        );
        let mut vertices = vec![];
        for v in common["vertices"].as_array().unwrap() {
            let bone = v[0].as_u64().unwrap() as usize;
            let f = v.as_array().unwrap()[1..]
                .iter()
                .map(|v| f32::from_bits(v.as_u64().unwrap() as u32))
                .collect::<Vec<_>>();
            vertices.push(
                w3d::transform(transforms[bone], f[..3].try_into().unwrap(), false)
                    .into_iter()
                    .chain(w3d::transform(
                        transforms[bone],
                        f[3..].try_into().unwrap(),
                        true,
                    ))
                    .map(f32::to_bits)
                    .collect::<Vec<_>>(),
            );
        }
        assert_eq!(
            json!(vertices),
            case["expected"]["vertices"],
            "{}",
            case["name"]
        );
    }
}
#[test]
fn raw_animation_embedded_in_a_model_uses_the_same_channels() {
    let raw = raw_animation(&[], 4);
    let mut embedded = chunk(0x100, &[], true);
    embedded.extend_from_slice(&raw);
    embedded.extend(chunk(0x700, &[], true));
    let clip = w3d::animation::decode(&embedded).unwrap();
    assert_eq!(clip.frame_count, 4);
    embedded.extend_from_slice(&raw);
    assert!(w3d::animation::decode(&embedded).is_err());
}

#[test]
fn raw_animation_rejects_malformed_channels_and_retains_exporter_excess() {
    use w3d::animation;
    let mut channel = [0u16, 1, 1, 0, 1, 0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect::<Vec<_>>();
    channel.extend(floats(&[1.0, 2.0]));
    let good = raw_animation(&[channel.clone()], 2);
    assert_eq!(
        animation::decode(&good).unwrap().channels[0].value(1)[0],
        2.0
    );
    for len in 0..good.len() {
        assert!(animation::decode(&good[..len]).is_err(), "truncation {len}");
    }
    for (offset, v) in [(0, 2u16), (2, 2), (4, 4), (6, 3)] {
        let mut bad = channel.clone();
        bad[offset..offset + 2].copy_from_slice(&v.to_le_bytes());
        assert!(animation::decode(&raw_animation(&[bad], 2)).is_err());
    }
    let mut nonfinite = channel.clone();
    nonfinite[12..16].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(animation::decode(&raw_animation(&[nonfinite], 2)).is_err());
    channel.extend(b"exporter excess");
    assert_eq!(
        animation::decode(&raw_animation(&[channel], 2))
            .unwrap()
            .channels[0]
            .ignored_trailing_bytes,
        15
    );
    assert!(animation::decode(&raw_animation(&[], 0)).is_err());
    let mut bad = good.clone();
    bad[..4].copy_from_slice(&0x280u32.to_le_bytes());
    assert!(animation::decode(&bad).is_err());
}

#[test]
fn single_pass_material_shader_arrays_alpha_test_and_untextured_meshes() {
    let make = |vertex_ids: &[u32], shader_id: u32, textured: bool, with_uv: bool| {
        let mut out = chunk(
            0x28,
            &words(&[1, 2, 2, if textured { 1 } else { 0 }]),
            false,
        );
        let mut shaders = [
            3,
            1,
            0,
            0,
            2,
            1,
            0,
            1,
            u8::from(textured),
            0,
            0,
            2,
            0,
            0,
            0,
            2,
        ]
        .to_vec();
        let mut second = shaders.clone();
        second[12] = 1;
        shaders.extend(second);
        out.extend(chunk(0x29, &shaders, false));
        let mut mats = vec![];
        for (name, color) in [
            (b"white\0".as_slice(), [255, 255, 255]),
            (b"green\0".as_slice(), [0, 128, 0]),
        ] {
            let mut mat = chunk(0x2c, name, false);
            let mut info = words(&[0]);
            info.extend([255, 255, 255, 0]);
            info.extend(color);
            info.push(0);
            info.extend([0; 8]);
            info.extend(floats(&[0.0, 1.0, 0.0]));
            mat.extend(chunk(0x2d, &info, false));
            mats.extend(chunk(0x2b, &mat, true));
        }
        out.extend(chunk(0x2a, &mats, true));
        if textured {
            out.extend(chunk(
                0x30,
                &chunk(0x31, &chunk(0x32, b"a.tga\0", false), true),
                true,
            ));
        }
        let mut pass = chunk(0x39, &words(vertex_ids), false);
        pass.extend(chunk(0x3a, &words(&[shader_id]), false));
        if textured {
            let mut stage = chunk(0x49, &words(&[0]), false);
            if with_uv {
                stage.extend(chunk(0x4a, &floats(&[0.0; 6]), false));
            }
            pass.extend(chunk(0x48, &stage, true));
        }
        out.extend(chunk(0x38, &pass, true));
        material_model(out)
    };
    for textured in [true, false] {
        let decoded = w3d::decode(&make(&[1], 1, textured, true)).unwrap();
        let m = decoded.meshes[0].material.as_ref().unwrap();
        assert_eq!(m.styles.len(), 2);
        assert_eq!(m.styles[1].diffuse, [0, 128, 0]);
        assert_eq!(m.vertex_material_ids, [1, 1, 1]);
        assert_eq!(m.triangle_material_ids, [1]);
        assert_eq!(m.triangle_shader_ids, [1]);
        assert_eq!(m.shaders[1][12], 1);
        if !textured {
            assert!(m.texture_names.is_empty());
            assert_eq!(m.triangle_texture_ids, [usize::MAX]);
            assert_eq!(m.uvs, [[0.0; 2]; 3]);
        }
    }
    for (ids, shader) in [(&[2][..], 0), (&[0, 1, 0][..], 0), (&[0][..], 2)] {
        assert!(w3d::decode(&make(ids, shader, true, true)).is_err());
    }
    let no_uv = w3d::decode(&make(&[1], 1, true, false)).unwrap();
    assert_eq!(
        no_uv.meshes[0].material.as_ref().unwrap().uvs,
        [[0.0; 2]; 3]
    );
}
