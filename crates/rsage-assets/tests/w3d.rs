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
    let mut lodheader = words(&[1]);
    lodheader.extend(f32::MAX.to_le_bytes());
    let mut sub = words(&[0]);
    sub.extend(name("SKN.BODY", 32));
    let mut lod = chunk(0x703, &lodheader, false);
    lod.extend(chunk(0x704, &sub, false));
    let mut hlod = chunk(0x701, &header, false);
    hlod.extend(chunk(0x702, &lod, true));
    let mut out = chunk(0, &mesh, true);
    out.extend(chunk(0x700, &hlod, true));
    out
}
#[test]
fn source_derived_original_base_pose_and_skin_transform_bits_match() {
    let vectors: Value =
        serde_json::from_str(include_str!("../../../tools/reference/w3d_vectors.json")).unwrap();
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
    fs::write(&path, self::model(2, 2)).unwrap();
    assert!(w3d::load(&mount(), "art/w3d/skn.w3d").is_err());
    fs::remove_file(zh.join("art/w3d/skl.w3d")).unwrap();
    assert!(w3d::load(&mount(), "art/w3d/skn.w3d").is_err());
}
