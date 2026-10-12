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

#[test]
fn original_blend_parser_packing_and_quadrant_uv_bits_match() {
    use map::tiles;
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../tools/reference/terrain_tiles_vectors.json"
    ))
    .unwrap();
    for case in vectors["cases"].as_array().unwrap() {
        let w = case["width"].as_u64().unwrap() as u32;
        let h = case["height"].as_u64().unwrap() as u32;
        let map = map::HeightMap {
            width: w,
            height: h,
            border: 0,
            boundaries: vec![],
            samples: vec![0; (w * h) as usize],
            blend: None,
            polygons: None,
            world: Default::default(),
        };
        let data = case["input"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b.as_u64().unwrap() as u8)
            .collect::<Vec<_>>();
        let version = case["version"].as_u64().unwrap() as u16;
        let blend = tiles::decode(&data, version, &map).unwrap();
        assert_eq!(
            serde_json::to_value(&blend.cliff_state).unwrap(),
            case["expected"]["cliff_state"]
        );
        // Nonzero packed bits and the version-7 short row survive in the gameplay data.
        let mut flagged = data.clone();
        let stride = if version == 7 {
            (map.width as usize + 1) / 8
        } else {
            (map.width as usize).div_ceil(8)
        };
        let offset = 4 + map.samples.len() * 8;
        for y in 0..map.height as usize {
            for x in 0..stride {
                flagged[offset + y * stride + x] = (y * 31 + x + 1) as u8;
            }
        }
        let flags = tiles::decode(&flagged, version, &map).unwrap().cliff_state;
        let expanded = (map.width as usize).div_ceil(8);
        for y in 0..map.height as usize {
            assert_eq!(
                &flags[y * expanded..y * expanded + stride],
                &flagged[offset + y * stride..offset + (y + 1) * stride]
            );
            assert!(
                flags[y * expanded + stride..(y + 1) * expanded]
                    .iter()
                    .all(|b| *b == 0)
            );
        }

        let expected = &case["expected"];
        assert_eq!(json!(blend.atlas_height), expected["height"]);
        assert_eq!(json!(blend.indices), expected["indices"]);
        for (class, values) in blend
            .classes
            .iter()
            .zip(expected["classes"].as_array().unwrap())
        {
            assert_eq!(
                json!([
                    class.first_tile,
                    class.num_tiles,
                    class.width,
                    class.name,
                    class.origin[0],
                    class.origin[1]
                ]),
                *values
            );
        }
        assert_eq!(json!(blend.blend_indices), expected["blend_indices"]);
        assert_eq!(tiles::rotate([0, 1, 2, 3]), [1, 2, 3, 0]);
        for (index, bits) in blend
            .indices
            .iter()
            .zip(expected["uv_bits"].as_array().unwrap())
        {
            let uv = tiles::uv(
                *index,
                blend.positions[*index as usize >> 2],
                blend.atlas_height,
                false,
            );
            assert_eq!(
                json!(uv.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>()),
                *bits
            );
        }
        for (sample, overlay) in (0..blend.indices.len())
            .map(|sample| (sample, tiles::primary_blend(&blend, sample, false)))
        {
            assert_eq!(
                json!(
                    overlay
                        .uv
                        .iter()
                        .flatten()
                        .map(|v| v.to_bits())
                        .collect::<Vec<_>>()
                ),
                expected["blend_uv_bits"][sample]
            );
            assert_eq!(json!(overlay.alpha), expected["blend_alpha"][sample]);
            assert_eq!(
                overlay.flip,
                expected["blend_flip"][sample].as_u64().unwrap() == 1
            );
            assert_eq!(
                overlay.custom_edge,
                expected["blend_custom"][sample].as_u64().unwrap() == 1
            );
        }
        if case["name"] == "primary-blends" {
            let overlay = tiles::primary_blend(&blend, 0, false);
            assert_eq!(overlay.alpha, [255, 0, 0, 255]);
            assert!(!overlay.flip && !overlay.custom_edge);
            let right = tiles::primary_blend(&blend, 2, false);
            assert_eq!((right.alpha, right.flip), ([0, 0, 255, 0], true));
            let custom = tiles::primary_blend(&blend, 7, false);
            assert!(custom.custom_edge && !custom.flip && custom.alpha == [0; 4]);
            assert_ne!(custom.uv, tiles::primary_blend(&blend, 4, false).uv);
            let both = tiles::primary_blend(&blend, 8, false);
            assert_eq!((both.alpha, both.flip), ([255, 255, 0, 255], true));
            let flag = 0x7ada0000u32.to_le_bytes();
            let pos = data.windows(4).position(|w| w == flag).unwrap();
            for tile in [-1_i32, 64] {
                let mut bad = data.clone();
                bad[pos - 14..pos - 10].copy_from_slice(&tile.to_le_bytes());
                assert!(tiles::decode(&bad, version, &map).is_err(), "{tile}");
            }
        }
        for len in 0..data.len() {
            assert!(
                tiles::decode(&data[..len], version, &map).is_err(),
                "truncation {len}"
            );
        }
        assert!(tiles::decode(&data, 6, &map).is_err());
        let mut invalid = data.clone();
        invalid[4..6].copy_from_slice(&(-1i16).to_le_bytes());
        assert!(tiles::decode(&invalid, version, &map).is_err());
    }
}
fn tile_tga(side: usize) -> Vec<u8> {
    let mut data = vec![0; 18];
    data[2] = 10;
    data[12..14].copy_from_slice(&(side as u16).to_le_bytes());
    data[14..16].copy_from_slice(&(side as u16).to_le_bytes());
    data[16] = 24;
    data[17] = 32;
    for y in 0..side {
        for x in 0..side / 64 {
            data.extend([
                191,
                ((y * 3 + x) % 256) as u8,
                ((y * 5 + x) % 256) as u8,
                ((y * 7 + x) % 256) as u8,
            ]);
        }
    }
    data
}
#[test]
fn original_terrain_tga_stored_rows_and_complete_packed_atlas_match() {
    use rsage_assets::{profile, vfs::VirtualFileSystem};
    use sha2::{Digest, Sha256};
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../tools/reference/terrain_tiles_vectors.json"
    ))
    .unwrap();
    let tga = tile_tga(64);
    let (_, _, pixels) = map::tiles::read_tga(&tga).unwrap();
    let bgra = pixels
        .iter()
        .flat_map(|p| [p[2], p[1], p[0], p[3]])
        .collect::<Vec<_>>();
    assert_eq!(
        Sha256::digest(&bgra)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
        vectors["tga_test"]["bgra_sha256"]
    );
    for len in 0..tga.len() {
        assert!(map::tiles::read_tga(&tga[..len]).is_err());
    }
    let mut crossing = tga.clone();
    crossing[18] = 255;
    assert!(map::tiles::read_tga(&crossing).is_err());
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../target/test-terrain-tiles/{}",
        std::process::id()
    ));
    let zh = root.join("zh");
    let generals = root.join("generals");
    std::fs::create_dir_all(zh.join("art/terrain")).unwrap();
    std::fs::create_dir_all(zh.join("data/ini")).unwrap();
    std::fs::create_dir_all(&generals).unwrap();
    // Duplicate definitions reuse the existing terrain, updating Texture last.
    std::fs::write(
        zh.join("data/ini/terrain.ini"),
        "Terrain Test\nTexture = missing.tga\nEnd\nTerrain Test\nTexture = test.tga\nEnd\n",
    )
    .unwrap();
    std::fs::write(zh.join("art/terrain/test.tga"), tile_tga(128)).unwrap();
    let vfs = VirtualFileSystem::mount(
        &profile::audit(&generals, &zh, "synthetic terrain tiles".into())
            .unwrap()
            .profile,
    )
    .unwrap();
    let case = &vectors["cases"][0];
    let bytes = case["input"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b.as_u64().unwrap() as u8)
        .collect::<Vec<_>>();
    let map = map::HeightMap {
        width: 5,
        height: 4,
        border: 0,
        boundaries: vec![],
        samples: vec![0; 20],
        blend: None,
        polygons: None,
        world: Default::default(),
    };
    let blend = map::tiles::decode(&bytes, 8, &map).unwrap();
    let atlas = map::tiles::load(&vfs, &map, &blend).unwrap();
    assert_eq!(
        atlas.packed_a1r5g5b5_sha256,
        vectors["atlas_test"]["packed_sha256"]
    );
    assert_eq!(atlas.cell_uvs.len(), 12);
    assert_eq!(atlas.flipped_cells, 0);
    assert_eq!(atlas.custom_edge_cells, 0);
    assert_eq!(atlas.blend_uv_sha256, atlas.cell_uv_sha256);
    let rich = vectors["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == "primary-blends")
        .unwrap();
    let width = rich["width"].as_u64().unwrap() as u32;
    let height = rich["height"].as_u64().unwrap() as u32;
    let rich_map = map::HeightMap {
        width,
        height,
        border: 0,
        boundaries: vec![],
        samples: vec![0; (width * height) as usize],
        blend: None,
        polygons: None,
        world: Default::default(),
    };
    let rich_bytes = rich["input"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b.as_u64().unwrap() as u8)
        .collect::<Vec<_>>();
    let rich_blend = map::tiles::decode(&rich_bytes, 8, &rich_map).unwrap();
    let rich_atlas = map::tiles::load(&vfs, &rich_map, &rich_blend).unwrap();
    let expected = &rich["expected"];
    assert_eq!(
        rich_atlas.cell_uv_sha256,
        upload_sha(expected, "uv_bits", width, height, false)
    );
    assert_eq!(
        rich_atlas.blend_uv_sha256,
        upload_sha(expected, "blend_uv_bits", width, height, false)
    );
    assert_eq!(
        rich_atlas.blend_alpha_sha256,
        upload_sha(expected, "blend_alpha", width, height, true)
    );
    assert_eq!(rich_atlas.flipped_cells, 5);
    assert_eq!(rich_atlas.custom_edge_cells, 1);
    std::fs::remove_dir_all(root).unwrap();
}
fn upload_sha(expected: &Value, key: &str, width: u32, height: u32, alpha: bool) -> String {
    let rows = expected[key].as_array().unwrap();
    let flips = expected["blend_flip"].as_array().unwrap();
    let mut coords = vec![];
    let mut alphas = vec![];
    for y in 0..height - 1 {
        for x in 0..width - 1 {
            let sample = (y * width + x) as usize;
            let row = rows[sample].as_array().unwrap();
            let order = map::tiles::upload_order(flips[sample].as_u64().unwrap() == 1);
            if alpha {
                let values = row
                    .iter()
                    .map(|v| v.as_u64().unwrap() as f32 / 255.0)
                    .collect::<Vec<_>>();
                alphas.extend(order.map(|corner| values[corner]));
            } else {
                let mut uv = [[0.0; 2]; 4];
                for corner in 0..4 {
                    uv[corner] = [
                        f32::from_bits(row[corner * 2].as_u64().unwrap() as u32),
                        f32::from_bits(row[corner * 2 + 1].as_u64().unwrap() as u32),
                    ];
                }
                coords.extend(order.map(|corner| uv[corner]));
            }
        }
    }
    if alpha {
        map::tiles::alpha_sha256(alphas.into_iter())
    } else {
        map::tiles::uv_sha256(coords.into_iter())
    }
}
