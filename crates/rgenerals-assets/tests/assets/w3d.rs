use rgenerals_assets::{vfs::VirtualFileSystem, w3d};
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
    hierarchy_named("SKL", pivots, n)
}
fn hierarchy_named(hierarchy_name: &str, pivots: &[u8], n: u32) -> Vec<u8> {
    let mut h = words(&[0x40001]);
    h.extend(name(hierarchy_name, 16));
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
            &rgenerals_assets::install::Installation::new(&zh, &generals).unwrap(),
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
    // GameFileClass::Set_Name: the language's Data/<lang>/Art/W3D copy wins.
    let localized = zh.join("data/english/art/w3d");
    fs::create_dir_all(&localized).unwrap();
    fs::write(localized.join("skn.w3d"), self::model(1, 2)).unwrap();
    let english = w3d::load(&mount(), "art/w3d/skn.w3d").unwrap();
    assert_eq!(english.files[0].path, "data/english/art/w3d/skn.w3d");
    assert_eq!(english.files[1].path, "art/w3d/skl.w3d");
    fs::remove_dir_all(zh.join("data")).unwrap();
    // Synthetic model: sampling reuses geometry storage and matches a fresh sample.
    let clip = w3d::animation::decode(&raw_animation(&[], 4)).unwrap();
    let mut workspace = w3d::animation::Workspace::default();
    let mut pose = w3d::animation::Pose::default();
    w3d::animation::sample_into(&model, &clip, 0.0, &mut workspace, &mut pose).unwrap();
    let positions = pose.meshes[0].positions.as_ptr();
    let normals = pose.meshes[0].normals.as_ptr();
    let transforms = workspace.transforms.as_ptr();
    for frame in [1.0, 2.0, 3.0, 4.0, -1.0, 0.5, 1.5] {
        w3d::animation::sample_into(&model, &clip, frame, &mut workspace, &mut pose).unwrap();
        assert_eq!(pose.meshes[0].positions.as_ptr(), positions);
        assert_eq!(pose.meshes[0].normals.as_ptr(), normals);
        assert_eq!(workspace.transforms.as_ptr(), transforms);
        let inspected = w3d::animation::sample(&model, &clip, frame).unwrap();
        assert_eq!(pose.meshes[0].positions, inspected.meshes[0].positions);
        assert_eq!(pose.meshes[0].normals, inspected.meshes[0].normals);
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
fn tga_dx8_orientation_channels_alpha_and_bounds() {
    use rgenerals_assets::texture;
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
            for (offset, value) in [(1, 1), (2, 11), (16, 16), (17, 0xc8)] {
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
        (&decoded.meshes[0].positions, &decoded.meshes[0].normals),
        (&original.meshes[0].positions, &original.meshes[0].normals)
    );
    assert_eq!(decoded.meshes[0].triangles, original.meshes[0].triangles);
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
    // Texture attributes survive alongside a non-animated, one-frame texture.
    let mut texture = chunk(0x32, b"a.tga\0", false);
    let mut info = vec![1, 0, 0, 0];
    info.extend(words(&[1]));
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
    for i in [0, 5, 6, 7, 8, 9, 10, 12] {
        let mut bad = shader;
        bad[i] = 99;
        assert!(w3d::decode(&textured_model(&[0], &uv, bad)).is_err());
    }
}

#[test]
fn texture_vfs_recovers_missing_content_and_preserves_unsupported_boundaries() {
    use rgenerals_assets::texture;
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
            &rgenerals_assets::install::Installation::new(&zh, &generals).unwrap(),
        )
        .unwrap()
    };
    let selected = texture::load(&mount(), "A.TGA").unwrap();
    assert_eq!(selected.path, "art/textures/a.dds");
    assert_eq!(selected.image.width, 4);
    assert_eq!(selected.source.as_ref().unwrap().file, "art/textures/a.dds");
    assert!(selected.sha256.is_some());
    assert!(selected.load_failures.is_empty());
    for name in ["", ".", "..", "../a.tga", "sub/a.tga", "/a.tga"] {
        assert!(texture::load(&mount(), name).is_err());
    }
    fs::write(zh.join("art/textures/a.dds"), b"bad").unwrap();
    let selected = texture::load(&mount(), "a.tga").unwrap();
    assert_eq!(selected.path, "art/textures/a.tga");
    assert_eq!(selected.image.rgba, [3, 2, 1, 4]);
    assert_eq!(selected.load_failures.len(), 1);
    assert_eq!(selected.load_failures[0].path, "art/textures/a.dds");
    // A valid but unported DDS format stays an explicit boundary, even with a
    // valid named TGA. Recovery must not conceal decoder work still required.
    let mut unported = dds(&[0; 16]);
    unported[87] = b'2';
    fs::write(zh.join("art/textures/a.dds"), unported).unwrap();
    assert!(
        texture::load(&mount(), "a.tga")
            .unwrap_err()
            .0
            .contains("unsupported DDS")
    );
    fs::remove_file(zh.join("art/textures/a.dds")).unwrap();
    let selected = texture::load(&mount(), "A.TGA").unwrap();
    assert_eq!(selected.path, "art/textures/a.tga");
    assert_eq!(selected.image.rgba, [3, 2, 1, 4]);
    assert!(selected.load_failures.is_empty());
    // DDSFileClass replaces the last three bytes, even without a dot; the
    // uncompressed loader reads Targa bytes independently of the extension.
    for name in ["a.bmp", "a.jpg", "abcxyz", "ab", "abc"] {
        fs::write(zh.join("art/textures").join(name), &tga).unwrap();
        assert_eq!(
            texture::load(&mount(), name).unwrap().image.rgba,
            [3, 2, 1, 4]
        );
    }
    fs::write(zh.join("art/textures/abcdds"), dds(&[0; 8])).unwrap();
    assert_eq!(
        texture::load(&mount(), "abcxyz").unwrap().path,
        "art/textures/abcdds"
    );
    fs::write(zh.join("art/textures/a.dds"), dds(&[0; 8])).unwrap();
    assert_eq!(
        texture::load(&mount(), "a.jpg").unwrap().path,
        "art/textures/a.dds"
    );
    fs::remove_file(zh.join("art/textures/a.dds")).unwrap();
    let localized = zh.join("data/english/art/textures");
    fs::create_dir_all(&localized).unwrap();
    let mut english = tga.clone();
    english[18..].copy_from_slice(&[9, 8, 7, 6]);
    fs::write(localized.join("a.tga"), &english).unwrap();
    fs::write(localized.join("a.dds"), b"bad").unwrap();
    let selected = texture::load_ui(&mount(), "a.tga").unwrap();
    assert_eq!(selected.path, "data/english/art/textures/a.tga");
    assert_eq!(selected.image.rgba, [7, 8, 9, 6]);
    assert_eq!(selected.load_failures.len(), 1);
    let mut unported = tga.clone();
    unported[16] = 16;
    fs::write(zh.join("art/textures/a.tga"), unported).unwrap();
    assert!(
        texture::load(&mount(), "a.tga")
            .unwrap_err()
            .0
            .contains("unsupported TGA")
    );
    fs::remove_file(zh.join("art/textures/a.tga")).unwrap();
    for name in ["a.tga", "missing.png", "short"] {
        let selected = texture::load_mipmapped(&mount(), name).unwrap();
        assert!(selected.source.is_none());
        assert!(selected.sha256.is_none());
        assert_eq!(selected.bytes, 0);
        assert_eq!(selected.load_failures.len(), 1);
        assert_eq!(selected.image.format, "missing_texture");
        assert_eq!((selected.image.width, selected.image.height), (128, 128));
        assert_eq!(selected.image.decoded_mip_count, 8);
        for pixels in std::iter::once(&selected.image.rgba).chain(&selected.image.lower_mips) {
            assert!(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| *p == [255, 0, 255, 127])
            );
        }
    }
    // Neither a corrupt named DDS nor a truncated TGA may discard its model.
    fs::write(zh.join("art/textures/a.dds"), dds(&[])).unwrap();
    assert_eq!(
        texture::load(&mount(), "a.dds").unwrap().image.format,
        "missing_texture"
    );
    fs::remove_file(zh.join("art/textures/a.dds")).unwrap();
    fs::write(zh.join("art/textures/a.tga"), &tga[..20]).unwrap();
    assert_eq!(
        texture::load(&mount(), "a.tga").unwrap().image.format,
        "missing_texture"
    );

    // The W3D command path retains geometry and surfaces dependency diagnostics.
    fs::create_dir_all(zh.join("art/w3d")).unwrap();
    let shader = [3, 1, 0, 0, 2, 1, 0, 1, 1, 0, 0, 2, 0, 0, 0, 2];
    fs::write(
        zh.join("art/w3d/skn.w3d"),
        textured_model(&[0], &[0.0; 6], shader),
    )
    .unwrap();
    // The fixture uses bone one, so include a second hierarchy pivot.
    let mut pivots = pivot("root", u32::MAX, [0.0; 3]);
    pivots.extend(pivot("body", 0, [0.0; 3]));
    fs::write(zh.join("art/w3d/skl.w3d"), hierarchy(&pivots, 2)).unwrap();
    let model = w3d::load(&mount(), "art/w3d/skn.w3d").unwrap();
    assert_eq!(model.meshes.len(), 1);
    assert_eq!(model.textures[0].image.format, "missing_texture");
    assert_eq!(
        model.textures[0].load_failures[0].path,
        "art/textures/a.tga"
    );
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
    raw_animation_named("SKL", channels, frames)
}
fn raw_animation_named(hierarchy_name: &str, channels: &[Vec<u8>], frames: u32) -> Vec<u8> {
    let mut h = words(&[0x40001]);
    h.extend(name("IDLE", 16));
    h.extend(name(hierarchy_name, 16));
    h.extend(words(&[frames, 30]));
    let mut data = chunk(0x201, &h, false);
    for c in channels {
        data.extend(chunk(0x202, c, false));
    }
    chunk(0x200, &data, true)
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
    // HRawAnimClass::add_channel drops a channel of an unused type (a mod's 15)
    // after reading it, so its data must still be there.
    let mut unused = channel.clone();
    unused[6..8].copy_from_slice(&15u16.to_le_bytes());
    let clip = animation::decode(&raw_animation(&[unused.clone(), channel.clone()], 2)).unwrap();
    assert_eq!((clip.channels.len(), clip.channels[0].kind), (1, 0));
    assert!(animation::decode(&raw_animation(&[unused[..14].to_vec()], 2)).is_err());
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

fn compressed_animation(
    channels: &[Vec<u8>],
    bits: &[Vec<u8>],
    frames: u32,
    flavor: u16,
) -> Vec<u8> {
    let mut h = words(&[1]);
    h.extend(name("IDLE", 16));
    h.extend(name("SKL", 16));
    h.extend(words(&[frames]));
    h.extend(30u16.to_le_bytes());
    h.extend(flavor.to_le_bytes());
    let mut data = chunk(0x281, &h, false);
    for c in channels {
        data.extend(chunk(0x282, c, false));
    }
    for b in bits {
        data.extend(chunk(0x283, b, false));
    }
    chunk(0x280, &data, true)
}
fn timecoded_channel(kind: u8, len: u8, entries: &[(u32, &[f32])]) -> Vec<u8> {
    let mut data = words(&[entries.len() as u32]);
    data.extend(1u16.to_le_bytes());
    data.extend([len, kind]);
    for (time, value) in entries {
        data.extend(words(&[*time]));
        data.extend(floats(value));
    }
    data
}
/// Source-derived timecoded interpolation: the *next* key's binary flag holds
/// the previous value, and quaternion interpolation follows the shortest arc.
#[test]
fn compressed_timecodes_interpolate_vectors_slerp_quaternions_and_hold_binary_keys() {
    let channel = timecoded_channel(0, 1, &[(0, &[2.0]), (0x8000_0004, &[10.0]), (8, &[18.0])]);
    let quat = timecoded_channel(
        6,
        4,
        &[(0, &[0.0, 0.0, 0.0, 1.0]), (4, &[0.0, 0.0, 1.0, 0.0])],
    );
    let mut bits = words(&[2]);
    bits.extend(1u16.to_le_bytes());
    bits.extend([0, 0]); // VIS, default false (the original still uses the first key before it).
    bits.extend(words(&[0x8000_0002, 6]));
    let bytes = compressed_animation(&[channel.clone(), quat], &[bits], 10, 0);
    let clip = w3d::animation::decode(&bytes).unwrap();
    assert_eq!(clip.flavor, Some(0));
    let c = &clip.channels[0];
    for (frame, expected) in [
        (0.0, 2.0),
        (3.5, 2.0),
        (4.0, 10.0),
        (6.0, 14.0),
        (9.5, 18.0),
    ] {
        assert_eq!(c.sample(frame)[0], expected);
    }
    assert_eq!(c.value(6)[0], 14.0);
    let q = clip.channels[1].sample(2.0);
    assert!((q[2] - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.00001);
    assert!((q[3] - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.00001);
    assert!(clip.bit_channels[0].value(0));
    assert!(clip.bit_channels[0].value(5));
    assert!(!clip.bit_channels[0].value(6));
    let flipped = timecoded_channel(
        6,
        4,
        &[(0, &[0.0, 0.0, 0.0, 1.0]), (4, &[0.0, 0.0, 0.0, -1.0])],
    );
    let flip = w3d::animation::decode(&compressed_animation(&[flipped], &[], 10, 0)).unwrap();
    assert_eq!(flip.channels[0].sample(2.0), [0.0, 0.0, 0.0, 1.0]);
    for len in 0..bytes.len() {
        assert!(
            w3d::animation::decode(&bytes[..len]).is_err(),
            "truncated {len}"
        );
    }
    let mut unordered = channel;
    unordered[16..20].copy_from_slice(&0u32.to_le_bytes());
    assert!(w3d::animation::decode(&compressed_animation(&[unordered], &[], 10, 0)).is_err());
}
/// Source-derived adaptive filter scales, signed low/high nibbles, interleaved
/// component packets, interpolation and the final-frame clamp.
#[test]
fn adaptive_delta_packets_cross_sixteen_frames_and_keep_each_component() {
    let mut channel = words(&[20]);
    channel.extend(1u16.to_le_bytes());
    channel.extend([1, 0]);
    channel.extend(floats(&[0.5, 2.0])); // scale, initial value
    channel.push(8); // filter seed 1.0
    channel.extend([0xf1; 8]); // +1, -1 in low/high nibble order
    channel.push(7); // next packet filter seed 0.1
    channel.extend([0xe2; 8]); // +2, -2
    let clip =
        w3d::animation::decode(&compressed_animation(&[channel.clone()], &[], 20, 1)).unwrap();
    assert_eq!(clip.flavor, Some(1));
    let c = &clip.channels[0];
    for (frame, expected) in [
        (0.0, 2.0),
        (0.5, 2.25),
        (1.0, 2.5),
        (16.0, 2.0),
        (17.0, 2.1),
        (19.5, 2.1),
    ] {
        assert!((c.sample(frame)[0] - expected).abs() < 0.00001, "{frame}");
    }
    let mut quat = words(&[18]);
    quat.extend(1u16.to_le_bytes());
    quat.extend([4, 6]);
    quat.extend(floats(&[0.01, 0.0, 0.0, 0.0, 1.0]));
    for axis in 1..=4 {
        quat.push(8);
        quat.extend([axis | (axis << 4); 8]);
    }
    for _ in 0..4 {
        quat.push(8);
        quat.extend([0xff; 8]);
    }
    let clip = w3d::animation::decode(&compressed_animation(&[quat], &[], 18, 1)).unwrap();
    let q = clip.channels[0].sample(17.0);
    for (value, expected) in q.into_iter().zip([0.15, 0.31, 0.47, 1.63]) {
        assert!((value - expected).abs() < 0.00001);
    }
    channel.truncate(channel.len() - 1);
    assert!(w3d::animation::decode(&compressed_animation(&[channel], &[], 20, 1)).is_err());
}
/// Source-derived BitChannelClass ranges/defaults, little-endian bit packing,
/// and HRawAnimClass accepting the visibility chunk embedded beside raw channels.
#[test]
fn raw_visibility_channels_decode_packed_bits_and_outside_range_defaults() {
    let mut bits = [2u16, 10, 0, 1]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect::<Vec<_>>();
    bits.extend([1, 0b0101_0101, 1]);
    let raw = raw_animation(&[], 12);
    let mut body = raw[8..].to_vec();
    body.extend(chunk(0x203, &bits, false));
    let clip = w3d::animation::decode(&chunk(0x200, &body, true)).unwrap();
    let c = &clip.bit_channels[0];
    for frame in 0..12 {
        assert_eq!(
            c.value(frame),
            !(2..=10).contains(&frame) || frame % 2 == 0,
            "{frame}"
        );
    }
    bits.truncate(bits.len() - 1);
    let mut bad = raw[8..].to_vec();
    bad.extend(chunk(0x203, &bits, false));
    assert!(w3d::animation::decode(&chunk(0x200, &bad, true)).is_err());
}

/// Local integration: the reached USA compressed idle and embedded command-center
/// visibility channels load through the same VFS/model sampler as the live game client.
#[test]
fn stock_usa_compressed_idle_and_command_center_visibility_sample_headlessly() {
    let Some(install) = rgenerals_assets::install::local() else {
        return;
    };
    let vfs = VirtualFileSystem::mount(&install).unwrap();
    let tech = w3d::load(&vfs, "art/w3d/aitech_skn.w3d").unwrap();
    let idle = w3d::animation::load(&vfs, "art/w3d/aitech_sta.w3d", &tech).unwrap();
    assert!(idle.clip.flavor.is_some());
    assert!(idle.clip.channels.iter().all(|c| c.interpolated));
    let first = w3d::animation::sample(&tech, &idle.clip, 10.0).unwrap();
    let fractional = w3d::animation::sample(&tech, &idle.clip, 10.5).unwrap();
    assert_eq!(fractional.sampled_frame, 10);
    assert!(
        first
            .meshes
            .iter()
            .zip(&fractional.meshes)
            .any(|(a, b)| a.positions != b.positions),
        "compressed sampling must preserve fractional pose interpolation"
    );
    let command = w3d::load(&vfs, "art/w3d/abarfrccmd.w3d").unwrap();
    let animation = w3d::animation::load(&vfs, "art/w3d/abarfrccmd.w3d", &command).unwrap();
    assert_eq!(animation.clip.flavor, None);
    assert!(!animation.clip.bit_channels.is_empty());
    let mut workspace = w3d::animation::Workspace::default();
    let mut pose = w3d::animation::Pose::default();
    let last = animation.clip.frame_count.saturating_sub(1) as f32;
    for frame in [0.0, last / 2.0, last] {
        w3d::animation::sample_into(&command, &animation.clip, frame, &mut workspace, &mut pose)
            .unwrap();
        for (mesh, sampled) in command.meshes.iter().zip(&pose.meshes) {
            assert_eq!(
                sampled.visible, workspace.visibility[mesh.bone],
                "{}",
                mesh.name
            );
        }
    }
}

/// Source-derived HAnim NumNodes comes from its declared tree, while HTree uses
/// common pivot indices on the target. Missing source trees still reject.
#[test]
fn animation_reuse_verifies_the_declared_hierarchy_and_keeps_source_bounds() {
    let temp = Temp(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../target/test-animation-reuse/{}",
        std::process::id()
    )));
    let zh = temp.0.join("zh");
    let generals = temp.0.join("generals");
    fs::create_dir_all(zh.join("art/w3d")).unwrap();
    fs::create_dir_all(&generals).unwrap();
    fs::write(zh.join("art/w3d/skn.w3d"), model(1, 2)).unwrap();
    let mut pivots = pivot("root", u32::MAX, [0.0; 3]);
    pivots.extend(pivot("child", 0, [1.0, 2.0, 3.0]));
    let mut target_pivots = pivots.clone();
    target_pivots.extend(pivot("target_only", 1, [0.0, 5.0, 0.0]));
    fs::write(zh.join("art/w3d/skl.w3d"), hierarchy(&target_pivots, 3)).unwrap();
    fs::write(
        zh.join("art/w3d/other.w3d"),
        hierarchy_named("OTHER", &pivots, 2),
    )
    .unwrap();
    let mut channel = [0u16, 1, 1, 0, 1, 0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect::<Vec<_>>();
    channel.extend(floats(&[1.0, 2.0]));
    let clip_path = zh.join("art/w3d/reuse.w3d");
    fs::write(
        &clip_path,
        raw_animation_named("OTHER", &[channel.clone()], 2),
    )
    .unwrap();
    let mount = || {
        VirtualFileSystem::mount(
            &rgenerals_assets::install::Installation::new(&zh, &generals).unwrap(),
        )
        .unwrap()
    };
    let vfs = mount();
    let target = w3d::load(&vfs, "art/w3d/skn.w3d").unwrap();
    let clip = w3d::animation::load(&vfs, "art/w3d/reuse.w3d", &target).unwrap();
    assert_eq!(clip.clip.pivot_count, Some(2));
    assert_eq!(
        clip.hierarchy_file.as_ref().unwrap().path,
        "art/w3d/other.w3d"
    );
    assert_eq!(clip.hierarchy_file.as_ref().unwrap().sha256.len(), 64);
    assert_eq!(
        w3d::animation::sample(&target, &clip.clip, 1.0)
            .unwrap()
            .meshes[0]
            .positions[0],
        [3.0, 2.0, 3.0]
    );
    // Target pivot 2 exists, but no channel may reference it in a two-pivot source.
    channel[8..10].copy_from_slice(&2u16.to_le_bytes());
    fs::write(&clip_path, raw_animation_named("OTHER", &[channel], 2)).unwrap();
    assert!(w3d::animation::load(&mount(), "art/w3d/reuse.w3d", &target).is_err());
    fs::remove_file(zh.join("art/w3d/other.w3d")).unwrap();
    assert!(w3d::animation::load(&mount(), "art/w3d/reuse.w3d", &target).is_err());
}
/// Local integration: reached USA damaged/upgrade models reuse their base clips
/// even when the source and target hierarchy names/counts differ.
#[test]
fn stock_usa_damaged_aircraft_and_battle_drone_reuse_their_original_clips() {
    let Some(path) = rgenerals_assets::install::local() else {
        return;
    };
    let vfs = VirtualFileSystem::mount(&path).unwrap();
    for (model, animation) in [
        ("avchinook_d", "avchinook"),
        ("avcomanche_d", "avcomanche"),
        ("avcargopln_d1", "avcargopln_d"),
        ("avsentry_d1", "avsentry"),
        ("avbattledr_a", "avbattledr_a1"),
        ("avbattledr_a", "avbattledr_a2"),
    ] {
        let model = w3d::load(&vfs, &format!("art/w3d/{model}.w3d")).unwrap();
        let clip = w3d::animation::load(&vfs, &format!("art/w3d/{animation}.w3d"), &model).unwrap();
        assert!(!clip.clip.hierarchy.eq_ignore_ascii_case(&model.hierarchy));
        assert!(clip.clip.pivot_count.is_some());
        for frame in [0.0, 1.5, clip.clip.frame_count.saturating_sub(1) as f32] {
            let pose = w3d::animation::sample(&model, &clip.clip, frame).unwrap();
            assert_eq!(pose.meshes.len(), model.meshes.len());
            assert!(
                pose.bounds_min
                    .iter()
                    .chain(&pose.bounds_max)
                    .all(|v| v.is_finite())
            );
        }
    }
}

/// Source-derived meshmdlio/mapper behavior with synthetic chunks: passes keep
/// their bindings, linear mapper arguments and DCG multiplied by DIG (not alpha).
#[test]
fn material_passes_retain_mappers_and_vertex_color_modulation() {
    let shader = [3, 1, 0, 0, 2, 1, 1, 1, 1, 0, 0, 2, 0, 0, 0, 2];
    let uv = [0.0, 0.0, 1.0, 1.0, 0.5, 0.25];
    let mut data = materials(&[0], &uv, shader);
    // MaterialInfo pass count and the vertex material mapper flags.
    data[8..12].copy_from_slice(&2u32.to_le_bytes());
    let children = w3d::decode(&material_model(data.clone())).err();
    assert!(children.is_some(), "declared pass count must match chunks");
    let mut pass = chunk(0x39, &words(&[0]), false);
    pass.extend(chunk(0x3a, &words(&[0]), false));
    let mut stage = chunk(0x49, &words(&[1]), false);
    stage.extend(chunk(0x4a, &floats(&uv), false));
    pass.extend(chunk(0x48, &stage, true));
    pass.extend(chunk(0x3b, &[128, 255, 64, 17].repeat(3), false));
    pass.extend(chunk(0x3c, &[128, 64, 255, 0].repeat(3), false));
    data.extend(chunk(0x38, &pass, true));
    // Find the material info chunk structurally; no proprietary fixture bytes.
    let marker = chunk(0x2d, &[], false);
    let at = data.windows(4).position(|w| w == &marker[..4]).unwrap();
    data[at + 8..at + 12].copy_from_slice(&0x40000u32.to_le_bytes());
    // Append mapper arguments inside its enclosing material/list chunks.
    let args = chunk(
        0x2e,
        b"UPerSec=0.25\nVPerSec=-0.5\nUScale=2\nVScale=3\nClampFix=true\0",
        false,
    );
    let info_len = u32::from_le_bytes(data[at + 4..at + 8].try_into().unwrap()) as usize;
    let insert = at + 8 + info_len;
    let list = data
        .windows(4)
        .position(|w| w == 0x2au32.to_le_bytes())
        .unwrap();
    let mat = list + 8;
    for start in [list, mat] {
        let size = u32::from_le_bytes(data[start + 4..start + 8].try_into().unwrap());
        data[start + 4..start + 8].copy_from_slice(&(size + args.len() as u32).to_le_bytes());
    }
    data.splice(insert..insert, args);
    let model = w3d::decode(&material_model(data.clone())).unwrap();
    let m = model.meshes[0].material.as_ref().unwrap();
    assert_eq!(m.passes.len(), 1);
    assert_eq!(m.triangle_texture_ids, [0]);
    assert_eq!(m.passes[0].triangle_texture_ids, [1]);
    assert_eq!(m.mapper.kind, 4);
    assert_eq!(m.mapper.rate, [0.25, -0.5]);
    assert_eq!(m.mapper.scale, [2.0, 3.0]);
    assert!(m.mapper.clamp);
    assert_eq!(m.passes[0].colors, [[64, 64, 64, 17]; 3]);
    assert_eq!(m.passes[0].shader[6], 1);

    // Source-derived DX8 quirk: later DCGs select the same array and do not
    // replace its contents. DIG then modulates that array for both passes.
    let pass_at = data
        .windows(4)
        .position(|w| w == 0x38u32.to_le_bytes())
        .unwrap();
    let size = u32::from_le_bytes(data[pass_at + 4..pass_at + 8].try_into().unwrap());
    let dcg = chunk(0x3b, &[255, 128, 64, 23].repeat(3), false);
    let end = pass_at + 8 + (size & 0x7fff_ffff) as usize;
    data[pass_at + 4..pass_at + 8].copy_from_slice(&(size + dcg.len() as u32).to_le_bytes());
    data.splice(end..end, dcg);
    let model = w3d::decode(&material_model(data)).unwrap();
    let m = model.meshes[0].material.as_ref().unwrap();
    assert_eq!(m.colors, [[128, 32, 64, 23]; 3]);
    assert_eq!(m.passes[0].colors, m.colors);
}

/// Source-derived MeshClass has no named hierarchy bones; pristine queries must
/// accept a bare mesh while retaining rejection of hierarchy-only assets.
#[test]
fn pristine_bones_accept_bare_meshes_without_inventing_named_pivots() {
    let temp = Temp(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../target/test-bare-mesh/{}",
        std::process::id()
    )));
    let zh = temp.0.join("zh");
    let generals = temp.0.join("generals");
    fs::create_dir_all(zh.join("art/w3d")).unwrap();
    fs::create_dir_all(&generals).unwrap();
    let mut bare = model(0, 2);
    let mesh_size = u32::from_le_bytes(bare[4..8].try_into().unwrap()) & 0x7fff_ffff;
    bare.truncate(8 + mesh_size as usize);
    fs::write(zh.join("art/w3d/bare.w3d"), bare).unwrap();
    fs::write(
        zh.join("art/w3d/tree.w3d"),
        hierarchy(&pivot("root", u32::MAX, [0.0; 3]), 1),
    )
    .unwrap();
    let vfs = VirtualFileSystem::mount(
        &rgenerals_assets::install::Installation::new(&zh, &generals).unwrap(),
    )
    .unwrap();
    assert!(
        w3d::pristine_bone_transforms(&vfs, "art/w3d/bare.w3d")
            .unwrap()
            .is_empty()
    );
    assert_eq!(w3d::load(&vfs, "art/w3d/bare.w3d").unwrap().meshes.len(), 1);
    assert!(w3d::pristine_bones(&vfs, "art/w3d/tree.w3d").is_err());
}

/// Transform a named synthetic chunk payload while rebuilding its ancestor sizes.
fn rewrite_chunk(data: &[u8], path: &[u32], change: &mut impl FnMut(&[u8]) -> Vec<u8>) -> Vec<u8> {
    if path.is_empty() {
        return change(data);
    }
    let mut result = vec![];
    let mut offset = 0;
    let mut found = false;
    while offset < data.len() {
        let id = u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap());
        let size = u32::from_le_bytes(data[offset + 4..offset + 8].try_into().unwrap());
        let end = offset + 8 + (size & 0x7fff_ffff) as usize;
        let payload = &data[offset + 8..end];
        if id == path[0] {
            found = true;
            result.extend(chunk(
                id,
                &rewrite_chunk(payload, &path[1..], change),
                size >> 31 != 0,
            ));
        } else {
            result.extend(&data[offset..end]);
        }
        offset = end;
    }
    assert!(found, "missing synthetic chunk {path:?}");
    result
}

/// Source-derived MeshModelClass/VertexMaterialClass with synthetic bytes: the
/// second texture has independent binding, UVs and arguments. File PostDetail*
/// and Translucency are ignored; per-face IDs are length-checked then skipped.
#[test]
fn two_texture_stages_keep_independent_mappers_and_original_ignored_fields() {
    let mut shader = [3, 1, 0, 0, 2, 1, 1, 1, 1, 2, 3, 2, 0, 255, 255, 2];
    let uv = [0.0, 0.0, 1.0, 1.0, 0.5, 0.25];
    let detail_uv = [0.25, 0.75, 0.0, 0.5, 2.0, -1.0];
    let mut data = materials(&[0], &uv, shader);
    data = rewrite_chunk(&data, &[0x2a, 0x2b, 0x2d], &mut |info| {
        let mut info = info.to_vec();
        info[..4].copy_from_slice(&0x0006_0400u32.to_le_bytes());
        info[24..28].copy_from_slice(&1.25f32.to_le_bytes());
        info[28..32].copy_from_slice(&0.75f32.to_le_bytes());
        info
    });
    data = rewrite_chunk(&data, &[0x2a, 0x2b], &mut |mat| {
        let mut mat = mat.to_vec();
        mat.extend(chunk(0x2e, b"UScale=2\nVScale=3\0", false));
        mat.extend(chunk(0x2f, b"UScale=4\nVScale=5\nUOffset=0.25\nVOffset=-0.5\nUPerSec=0.125\nVPerSec=-0.75\nClampFix=true\0", false));
        mat
    });
    let mut stage = chunk(0x49, &words(&[1]), false);
    // The obsolete TEXCOORDS chunk is accepted by read_texture_stage too.
    stage.extend(chunk(0x5, &floats(&detail_uv), false));
    stage.extend(chunk(0x4b, &words(&[99, u32::MAX, 42]), false));
    let data = rewrite_chunk(&data, &[0x38], &mut |pass| {
        let mut pass = pass.to_vec();
        pass.extend(chunk(0x48, &stage, true));
        pass
    });
    let decoded = w3d::decode(&material_model(data.clone())).unwrap();
    let mat = decoded.meshes[0].material.as_ref().unwrap();
    assert_eq!(mat.triangle_texture_ids, [0]);
    assert_eq!(mat.detail_triangle_texture_ids, [1]);
    assert_eq!(mat.uvs, [[0.0, 1.0], [1.0, 0.0], [0.5, 0.75]]);
    assert_eq!(mat.detail_uvs, [[0.25, 0.25], [0.0, 0.5], [2.0, 2.0]]);
    assert_eq!(mat.mapper.kind, 6);
    assert_eq!(mat.mapper.scale, [2.0, 3.0]);
    assert_eq!(mat.detail_mapper.kind, 4);
    assert_eq!(mat.detail_mapper.scale, [4.0, 5.0]);
    assert_eq!(mat.detail_mapper.offset, [0.25, -0.5]);
    assert_eq!(mat.detail_mapper.rate, [0.125, -0.75]);
    assert!(mat.detail_mapper.clamp);
    assert_eq!(mat.opacity, 1.25);
    assert_eq!(mat.translucency, 0.75);
    // Every non-bump detail color/alpha operation reaches the renderer unchanged.
    for color in 0..=12 {
        for alpha in 0..=3 {
            shader[9] = color;
            shader[10] = alpha;
            let data = rewrite_chunk(&data, &[0x29], &mut |_| shader.to_vec());
            let doc = w3d::decode(&material_model(data)).unwrap();
            assert_eq!(doc.meshes[0].material.as_ref().unwrap().shader, shader);
        }
    }
    let bad = rewrite_chunk(&data, &[0x38, 0x48, 0x49], &mut |_| words(&[2]));
    assert!(
        w3d::decode(&material_model(bad))
            .unwrap_err()
            .0
            .contains("texture ID out of range")
    );
    let bad = rewrite_chunk(&data, &[0x38, 0x48], &mut |stage| {
        // Both stages get a second malformed per-face chunk: its length rejects.
        let mut stage = stage.to_vec();
        stage.extend(chunk(0x4b, &words(&[0]), false));
        stage
    });
    assert!(
        w3d::decode(&material_model(bad))
            .unwrap_err()
            .0
            .contains("per-face UV ID count")
    );
    let bad = rewrite_chunk(&data, &[0x38], &mut |pass| {
        let mut pass = pass.to_vec();
        pass.extend(chunk(0x48, &[], true));
        pass
    });
    assert!(
        w3d::decode(&material_model(bad))
            .unwrap_err()
            .0
            .contains("at most two")
    );
    let bad = rewrite_chunk(&data, &[0x2a, 0x2b, 0x2f], &mut |_| {
        b"UPerSec=NaN\0".to_vec()
    });
    assert!(w3d::decode(&material_model(bad)).is_err());
}

/// Source-derived synthetic omission cases: texture tables do not require a
/// stage, and an empty stage does not invent a bound texture or stored UV array.
#[test]
fn optional_texture_stages_and_null_bindings_remain_untextured() {
    let shader = [3, 1, 0, 0, 2, 1, 0, 1, 1, 2, 1, 2, 0, 0, 0, 2];
    for stages in [
        vec![],
        chunk(0x48, &[], true),
        [
            chunk(0x48, &[], true),
            chunk(0x48, &chunk(0x49, &words(&[u32::MAX]), false), true),
        ]
        .concat(),
    ] {
        let data = rewrite_chunk(&materials(&[0], &[0.0; 6], shader), &[0x38], &mut |_| {
            [
                chunk(0x39, &words(&[0]), false),
                chunk(0x3a, &words(&[0]), false),
                stages.clone(),
            ]
            .concat()
        });
        let doc = w3d::decode(&material_model(data)).unwrap();
        let mat = doc.meshes[0].material.as_ref().unwrap();
        assert_eq!(mat.triangle_texture_ids, [usize::MAX]);
        assert_eq!(mat.detail_triangle_texture_ids, [usize::MAX]);
        assert_eq!(mat.uvs, [[0.0; 2]; 3]);
        assert_eq!(mat.detail_uvs, [[0.0; 2]; 3]);
    }
}

/// Source-derived GridTextureMapperClass::initialize/reset, with synthetic INI
/// arguments on both stages: integer periods, reverse start, wrapping and freeze.
#[test]
fn grid_mapper_keeps_quantized_timing_and_reset_frames() {
    let shader = [3, 1, 0, 0, 2, 1, 0, 1, 1, 0, 0, 2, 0, 0, 0, 2];
    let data = rewrite_chunk(
        &materials(&[0], &[0.0; 6], shader),
        &[0x2a, 0x2b, 0x2d],
        &mut |info| {
            let mut info = info.to_vec();
            info[..4].copy_from_slice(&0x0007_0700u32.to_le_bytes());
            info
        },
    );
    for (args, width, last, first, period) in [
        ("", 2, 4, 0, 1000),
        ("FPS=30\nLog2Width=2\nOffset=18", 4, 16, 2, 33),
        ("FPS=-12\nLog2Width=3\nLast=17\nOffset=20", 8, 17, 13, -83),
        ("FPS=0\nLog2Width=0\nLast=9\nOffset=14", 1, 9, 5, 0),
    ] {
        let data = rewrite_chunk(&data, &[0x2a, 0x2b], &mut |mat| {
            let mut mat = mat.to_vec();
            mat.extend(chunk(0x2e, args.as_bytes(), false));
            mat.extend(chunk(0x2f, args.as_bytes(), false));
            mat
        });
        let doc = w3d::decode(&material_model(data)).unwrap();
        let mat = doc.meshes[0].material.as_ref().unwrap();
        assert_eq!(mat.mapper.grid, mat.detail_mapper.grid);
        assert_eq!(
            mat.mapper.grid,
            w3d::GridMapper {
                width,
                last_frame: last,
                first_frame: first,
                period_ms: period,
            }
        );
        assert_eq!(mat.mapper.scale, [1.0; 2]);
    }
    for args in [
        "FPS=NaN",
        "FPS=1001",
        "Log2Width=32",
        "Last=4294967295",
        "Offset=-1",
    ] {
        let bad = rewrite_chunk(&data, &[0x2a, 0x2b], &mut |mat| {
            [mat, &chunk(0x2e, args.as_bytes(), false)].concat()
        });
        assert!(w3d::decode(&material_model(bad)).is_err(), "{args}");
    }
}

/// Source-derived ShaderClass enums retain stock screen/multiply blends and
/// ALWAYS depth; unsupported factors must still fail explicitly.
#[test]
fn shader_blend_factors_and_depth_comparisons_reach_materials() {
    for (src, dst, depth) in [
        (1, 3, 3),
        (0, 2, 3),
        (2, 5, 7),
        (0, 0, 0),
        (3, 4, 2),
        (1, 1, 6),
    ] {
        let shader = [depth, 0, 0, dst, 2, 1, 0, src, 1, 0, 0, 2, 0, 0, 0, 2];
        let doc = w3d::decode(&textured_model(&[0], &[0.0; 6], shader)).unwrap();
        let mat = doc.meshes[0].material.as_ref().unwrap();
        assert_eq!(mat.shader, shader);
        assert_eq!(mat.additive(), (src, dst) == (1, 1));
        assert!(!mat.depth_write());
    }
    let shader = [3, 1, 0, 0, 2, 1, 0, 1, 1, 0, 0, 2, 0, 0, 0, 2];
    for (field, value) in [(0, 8), (1, 2), (3, 6), (7, 4)] {
        let mut shader = shader;
        shader[field] = value;
        assert!(w3d::decode(&textured_model(&[0], &[0.0; 6], shader)).is_err());
    }
}
