use rsage_assets::map;
use serde_json::{Value, json};
use std::io::Write;

fn container(payload: &[u8], version: u16) -> Vec<u8> {
    let mut data = b"CkMp".to_vec();
    data.extend(1_i32.to_le_bytes());
    data.push(13);
    data.extend(b"HeightMapData");
    data.extend(1_u32.to_le_bytes());
    data.extend(1_u32.to_le_bytes());
    data.extend(version.to_le_bytes());
    data.extend((payload.len() as i32).to_le_bytes());
    data.extend(payload);
    data
}
fn payload() -> Vec<u8> {
    let mut data = vec![];
    for value in [3_i32, 2, 0, 1, 3, 2, 6] {
        data.extend(value.to_le_bytes());
    }
    data.extend([0, 16, 32, 64, 128, 255]);
    data
}
fn literal_refpack(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x10, 0xfb];
    out.extend((data.len() as u32).to_be_bytes()[1..].iter());
    let mut offset = 0;
    while data.len() - offset >= 4 {
        let count = ((data.len() - offset).min(112) / 4) * 4;
        out.push(0xe0 + (count / 4 - 1) as u8);
        out.extend(&data[offset..offset + count]);
        offset += count;
    }
    out.push(0xfc + (data.len() - offset) as u8);
    out.extend(&data[offset..]);
    out
}
#[test]
fn original_refpack_and_height_methods_match_synthetic_source_vectors() {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../tools/reference/terrain_vectors.json"
    ))
    .unwrap();
    for case in vectors["cases"].as_array().unwrap() {
        let input: Vec<u8> = case["input"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u8)
            .collect();
        if case["kind"] == "refpack" {
            let (out, consumed) =
                map::refpack(&input, case["size"].as_u64().unwrap() as usize).unwrap();
            assert_eq!(
                json!({"length":out.len(),"consumed":consumed,"bytes":out}),
                case["expected"],
                "{}",
                case["name"]
            );
        } else {
            let (height, _) =
                map::decode(&container(&input, case["version"].as_u64().unwrap() as u16)).unwrap();
            assert_eq!(
                json!({"width":height.width,"height":height.height,"border":height.border,"boundaries":height.boundaries,"bytes":height.samples}),
                case["expected"]
            );
        }
    }
}
#[test]
fn raw_refpack_and_zlib_containers_share_identical_height_samples_and_hashes() {
    let raw = container(&payload(), 4);
    let mut ear = b"EAR\0".to_vec();
    ear.extend((raw.len() as u32).to_le_bytes());
    ear.extend(literal_refpack(&raw));
    let mut encoder = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    encoder.write_all(&raw).unwrap();
    let mut zl = b"ZL5\0".to_vec();
    zl.extend((raw.len() as u32).to_le_bytes());
    zl.extend(encoder.finish().unwrap());
    let (height, original) = map::decode(&raw).unwrap();
    assert_eq!(height.samples, [0, 16, 32, 64, 128, 255]);
    assert_eq!((original.xy_scale, original.height_scale), (10.0, 0.625));
    for data in [ear, zl] {
        let (height, summary) = map::decode(&data).unwrap();
        assert_eq!(height.samples, [0, 16, 32, 64, 128, 255]);
        assert_eq!(summary.heights_sha256, original.heights_sha256);
        assert_eq!(summary.decoded_sha256, original.decoded_sha256);
        assert_ne!(summary.stored_sha256, original.stored_sha256);
        for len in 0..data.len() {
            assert!(map::decode(&data[..len]).is_err());
        }
        let mut trailing = data;
        trailing.push(0);
        assert!(map::decode(&trailing).is_err());
    }
    for len in 0..raw.len() {
        assert!(map::decode(&raw[..len]).is_err());
    }
}
#[test]
fn malformed_refpack_dimensions_borders_versions_and_chunk_sizes_reject_without_panics() {
    for bytes in [
        vec![],
        vec![0x10, 0xfb, 0, 0, 3, 0, 0, 0xfc],
        vec![0x10, 0xfb, 0, 0, 3, 0xfc],
    ] {
        assert!(map::refpack(&bytes, 3).is_err());
    }
    assert!(map::refpack(&[0; 8], map::MAX_MAP_BYTES + 1).is_err());
    let good = payload();
    for (offset, value) in [
        (0, -1_i32),
        (0, i32::MAX),
        (4, 1),
        (8, i32::MAX),
        (12, -1),
        (12, 257),
        (24, 5),
    ] {
        let mut bad = good.clone();
        bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        assert!(
            map::decode(&container(&bad, 4)).is_err(),
            "{offset} {value}"
        );
    }
    for version in [0, 1, 5, u16::MAX] {
        assert!(map::decode(&container(&good, version)).is_err());
    }
    let mut negative_chunk = container(&good, 4);
    negative_chunk[32..36].copy_from_slice(&(-1_i32).to_le_bytes());
    assert!(map::decode(&negative_chunk).is_err());
}
