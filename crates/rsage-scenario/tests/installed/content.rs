//! Installed content against extracted original routines (source-derived, local
//! integration; never stock-executable verification). Skips without the local content profile.
use crate::common::*;
use serde_json::{Value, json};

const MAP: &str = "maps/tournament desert/tournament desert.map";
const ISLAND: &str = "maps/tournament island/tournament island.map";
const MODEL: &str = "art/w3d/airngr_skn.w3d";

/// Original height map and blend-tile data for an installed map.
struct Original {
    map: MapData,
    heights: Value,
    tiles: Value,
    /// BlendTileData request prefix: `width height version\nlength\nbytes\n`.
    prefix: String,
}
fn original(vfs: &rsage_assets::vfs::VirtualFileSystem, path: &str) -> Original {
    let map = map_data(vfs, path);
    let (version, payload) = map.chunk("HeightMapData").unwrap();
    let heights = terrain_oracle(1, payload, version.into());
    let (version, payload) = map.chunk("BlendTileData").unwrap();
    let prefix = format!(
        "{} {} {version}\n{}\n{}\n",
        heights["width"],
        heights["height"],
        payload.len(),
        join(payload)
    );
    let tiles = oracle_json("terrain_tiles", &format!("0 {prefix}"));
    Original {
        map,
        heights,
        tiles,
        prefix,
    }
}

#[test]
fn map_decoder_heights_tiles_and_atlas_match_original_routines() {
    let Some(vfs) = vfs() else { return };
    let report = json(rsage_assets::map::load(vfs, MAP).unwrap());
    let o = original(vfs, MAP);
    let summary = &report["summary"];
    assert_eq!(summary["stored_sha256"], sha(&o.map.stored));
    assert_eq!(summary["decoded_sha256"], sha(&o.map.decoded));
    let chunks: Vec<Value> = o
        .map
        .chunks
        .iter()
        .map(|(n, v, p)| json!({"name": n, "version": v, "bytes": p.len()}))
        .collect();
    assert_eq!(summary["chunks"], Value::Array(chunks));
    for field in ["width", "height", "border", "boundaries"] {
        assert_eq!(o.heights[field], summary[field], "{field}");
    }
    let samples: Vec<u8> = values(&o.heights["bytes"])
        .iter()
        .map(|&v| v as u8)
        .collect();
    assert_eq!(summary["heights_sha256"], sha(&samples));
    assert_eq!(summary["min_height_sample"], *samples.iter().min().unwrap());
    assert_eq!(summary["max_height_sample"], *samples.iter().max().unwrap());

    // Independent original base-atlas packing/UV paths on the installed data.
    let (tiles, blend, atlas) = (&o.tiles, &summary["blend"], &report["terrain_texture"]);
    assert_eq!(tiles["height"], atlas["height"]);
    assert_eq!(tiles["height"], blend["atlas_height"]);
    let classes: Vec<Value> = blend["classes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let mut row: Vec<Value> = ["first_tile", "num_tiles", "width", "name"]
                .iter()
                .map(|k| c[k].clone())
                .collect();
            row.extend(c["origin"].as_array().unwrap().iter().cloned());
            Value::Array(row)
        })
        .collect();
    assert_eq!(tiles["classes"], Value::Array(classes));
    let i16s = |v: &Value| -> Vec<u8> {
        v.as_array()
            .unwrap()
            .iter()
            .flat_map(|x| (x.as_i64().unwrap() as i16).to_le_bytes())
            .collect()
    };
    assert_eq!(blend["tile_indices_sha256"], sha(&i16s(&tiles["indices"])));
    assert_eq!(
        blend["blend_indices_sha256"],
        sha(&i16s(&tiles["blend_indices"]))
    );
    let (width, height) = (
        summary["width"].as_u64().unwrap() as usize,
        summary["height"].as_u64().unwrap() as usize,
    );
    let (mut cell_uv, mut blend_uv, mut blend_alpha) = (vec![], vec![], vec![]);
    let (mut flipped, mut custom) = (0, 0);
    for y in 0..height - 1 {
        for x in 0..width - 1 {
            let sample = y * width + x;
            let flip = tiles["blend_flip"][sample].as_u64().unwrap() != 0;
            let rotate = |v: &Value, by: usize| {
                let mut v = values(v);
                if flip {
                    v.rotate_left(by);
                }
                v
            };
            for v in rotate(&tiles["uv_bits"][sample], 2) {
                cell_uv.extend((v as u32).to_le_bytes());
            }
            for v in rotate(&tiles["blend_uv_bits"][sample], 2) {
                blend_uv.extend((v as u32).to_le_bytes());
            }
            for v in rotate(&tiles["blend_alpha"][sample], 1) {
                blend_alpha.extend(((v as f64 / 255.0) as f32).to_le_bytes());
            }
            flipped += usize::from(flip);
            custom += tiles["blend_custom"][sample].as_u64().unwrap();
        }
    }
    assert_eq!(atlas["cell_uv_sha256"], sha(&cell_uv));
    assert_eq!(atlas["blend_uv_sha256"], sha(&blend_uv));
    assert_eq!(atlas["blend_alpha_sha256"], sha(&blend_alpha));
    assert_eq!(atlas["flipped_cells"], flipped);
    assert_eq!(atlas["custom_edge_cells"], custom);
    let mut request = format!("2 {}", o.prefix).into_bytes();
    for texture in atlas["textures"].as_array().unwrap() {
        let image = vfs.read(texture["path"].as_str().unwrap()).unwrap();
        assert_eq!(texture["sha256"], sha(&image));
        request.extend(format!("{}\n{}\n", image.len(), join(&image)).bytes());
    }
    let packed = oracle("terrain_tiles", &request);
    assert_eq!(atlas["packed_a1r5g5b5_sha256"], sha(&packed));
    let mut rgba = vec![];
    for pixel in packed.as_chunks::<2>().0 {
        let pixel = u16::from_le_bytes(*pixel);
        for shift in [10, 5, 0] {
            let v = ((pixel >> shift) & 31) as u8;
            rgba.push((v << 3) | (v >> 2));
        }
        rgba.push(if pixel & 0x8000 != 0 { 255 } else { 0 });
    }
    assert_eq!(atlas["rgba_sha256"], sha(&rgba));
}

#[test]
fn logical_terrain_samples_and_los_match_original_routines() {
    let Some(vfs) = vfs() else { return };
    let o = original(vfs, MAP);
    let h = &o.heights;
    let (w, ht) = (h["width"].as_u64().unwrap(), h["height"].as_u64().unwrap());
    let mut points: Vec<[f64; 2]> = vec![
        [0.0, 0.0],
        [950.0, 1350.0],
        [1061.5, 1350.0],
        [-0.001, 0.0],
        [-1000.0, -1000.0],
        [(w * 10) as f64, (ht * 10) as f64],
    ];
    for y in (0..ht).step_by((ht / 9).max(1) as usize) {
        for x in (0..w).step_by((w / 9).max(1) as usize) {
            points.push([x as f64 * 10.0 + 2.5, y as f64 * 10.0 + 7.5]);
        }
    }
    let rays: Vec<[f64; 6]> = vec![
        [950.0, 1350.0, 0.0, 1061.5, 1350.0, 0.0],
        [950.0, 1350.0, 200.0, 1061.5, 1350.0, 200.0],
        [0.0, 0.0, 0.0, 0.0, 0.0, -100.0],
        [-1000.0, -1000.0, 0.0, 950.0, 1350.0, 0.0],
        [0.0, 0.0, 0.0, 1000.0, 1000.0, 160.0],
        [1000.0, 1000.0, 160.0, 0.0, 0.0, 0.0],
    ];
    let boundaries = h["boundaries"].as_array().unwrap();
    let mut request = vec![
        "1".to_owned(),
        format!("{w} {ht} {} {} 0", h["border"], boundaries.len()),
    ];
    request.extend(boundaries.iter().map(|b| join(values(b))));
    request.push(join(values(&h["bytes"])));
    request.push(join(values(&o.tiles["cliff_state"])));
    request.push(points.len().to_string());
    request.extend(points.iter().map(join));
    request.push(rays.len().to_string());
    request.extend(rays.iter().map(join));
    let expected = oracle_json("gameplay_terrain", &(request.join("\n") + "\n"))[0].take();
    let terrain = rsage_scenario::terrain::load(vfs, MAP, 0).unwrap();
    let points32: Vec<[f32; 2]> = points.iter().map(|p| p.map(|v| v as f32)).collect();
    let rays32: Vec<[f32; 6]> = rays.iter().map(|r| r.map(|v| v as f32)).collect();
    let logical = json(rsage_scenario::terrain::inspect(&terrain, &points32, &rays32).unwrap());
    let info = &logical["terrain"];
    let all_bits = |v: &[&Value]| -> Vec<u64> {
        v.iter()
            .flat_map(|v| v.as_array().unwrap().iter().map(|x| bits(x) as u64))
            .collect()
    };
    for (name, key) in [("extent", "extent"), ("maximum_pathfind_extent", "maximum")] {
        assert_eq!(
            all_bits(&[&info[name]["lo"], &info[name]["hi"]]),
            values(&expected[key])
        );
    }
    let border: Vec<&Value> = info["extent_including_border"]
        .as_array()
        .unwrap()
        .iter()
        .collect();
    assert_eq!(all_bits(&border), values(&expected["border"]));
    for (point, wanted) in logical["points"]
        .as_array()
        .unwrap()
        .iter()
        .zip(expected["samples"].as_array().unwrap())
    {
        let s = &point["sample"];
        let mut actual = vec![bits(&s["height"]) as u64];
        actual.extend(
            s["normal"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| bits(v) as u64),
        );
        actual.push(bits(&s["max_cell_height"]) as u64);
        actual.push(s["cliff"].as_bool().unwrap() as u64);
        assert_eq!(actual, values(wanted), "{}", point["position"]);
    }
    let clear: Vec<u64> = logical["rays"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["clear"].as_bool().unwrap() as u64)
        .collect();
    assert_eq!(clear, values(&expected["los"]));
}

#[test]
fn pathfinder_classification_and_water_match_original_routines() {
    let Some(vfs) = vfs() else { return };
    for path in [MAP, ISLAND] {
        let o = original(vfs, path);
        let h = &o.heights;
        let (w, ht) = (h["width"].as_u64().unwrap(), h["height"].as_u64().unwrap());
        let mut polygons: Vec<(i32, Vec<[i32; 3]>)> = vec![];
        if let Some((version, payload)) = o.map.chunk("PolygonTriggers") {
            assert!((2..=4).contains(&version));
            let mut p = 0;
            let integer = |p: &mut usize| {
                let v = i32_at(payload, *p);
                *p += 4;
                v
            };
            let string = |p: &mut usize| *p += 2 + u16_at(payload, *p) as usize;
            for _ in 0..integer(&mut p) {
                string(&mut p);
                if version >= 4 {
                    string(&mut p);
                }
                let id = integer(&mut p);
                let water = payload[p] != 0;
                p += 1;
                if version >= 3 {
                    p += 1;
                    integer(&mut p);
                }
                let points: Vec<[i32; 3]> = (0..integer(&mut p))
                    .map(|_| [integer(&mut p), integer(&mut p), integer(&mut p)])
                    .collect();
                if water && points.len() >= 2 {
                    polygons.push((id, points));
                }
            }
            assert_eq!(p, payload.len());
        }
        let mut points: Vec<[f64; 2]> =
            vec![[0.0, 0.0], [-0.5, -0.5], [950.0, 1350.0], [1061.5, 1350.0]];
        for (_, polygon) in &polygons {
            points.extend(
                polygon
                    .iter()
                    .map(|q| [q[0] as f64 - 0.5, q[1] as f64 + 0.5]),
            );
        }
        for y in (0..ht).step_by((ht / 12).max(1) as usize) {
            for x in (0..w).step_by((w / 12).max(1) as usize) {
                points.push([x as f64 * 10.0 + 2.5, y as f64 * 10.0 + 7.5]);
            }
        }
        let boundaries = h["boundaries"].as_array().unwrap();
        let mut request = vec![
            "1".to_owned(),
            format!("{w} {ht} {} {} 0", h["border"], boundaries.len()),
        ];
        request.extend(boundaries.iter().map(|b| join(values(b))));
        request.push(join(values(&h["bytes"])));
        request.push(join(values(&o.tiles["cliff_state"])));
        request.push(polygons.len().to_string());
        for (id, polygon) in &polygons {
            request.push(format!("{id} {}", polygon.len()));
            request.extend(polygon.iter().map(join));
        }
        request.push(points.len().to_string());
        request.extend(points.iter().map(join));
        let expected = oracle_json("pathfinding", &(request.join("\n") + "\n"))[0].take();
        let grid = rsage_scenario::pathfinding::load(vfs, path, 0).unwrap();
        let points32: Vec<[f32; 2]> = points.iter().map(|p| p.map(|v| v as f32)).collect();
        let actual =
            json(rsage_scenario::pathfinding::inspect(&grid, &points32, true, &[]).unwrap());
        assert_eq!(actual["cells_x_major"], expected["cells"], "{path}");
        for (a, e) in actual["points"]
            .as_array()
            .unwrap()
            .iter()
            .zip(expected["points"].as_array().unwrap())
        {
            let water = &a["water"];
            let value = json!([
                water["polygon"].as_i64().unwrap_or(-2147483647),
                if water["water_height"].is_null() {
                    (-1234.0f32).to_bits()
                } else {
                    bits(&water["water_height"])
                },
                bits(&water["terrain_height"]),
                water["underwater"].as_bool().unwrap() as u32
            ]);
            assert_eq!(&value, e, "{path} {}", a["position"]);
        }
    }
}

/// A loaded model's wire files, read back raw for independent parsing.
fn model_files(vfs: &rsage_assets::vfs::VirtualFileSystem, report: &Value) -> Vec<Vec<u8>> {
    report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|info| {
            let data = vfs.read(info["path"].as_str().unwrap()).unwrap();
            assert_eq!(info["bytes"], data.len());
            assert_eq!(info["sha256"], sha(&data));
            data
        })
        .collect()
}

/// Mesh wire chunks by `CONTAINER.MESH` name; later duplicate IDs win, like a dict.
fn wire(data: &[u8]) -> std::collections::BTreeMap<u32, &[u8]> {
    children(data).into_iter().collect()
}
fn mesh_name(h: &[u8]) -> String {
    format!("{}.{}", fixed(&h[24..40]), fixed(&h[8..24]))
}
fn vertex(wire: &std::collections::BTreeMap<u32, &[u8]>, i: usize, bone: u32) -> [u32; 7] {
    let linked = wire.get(&0xe).map_or(bone, |w| u16_at(w, i * 8) as u32);
    let p = |k: u32, j: usize| u32_at(wire[&k], i * 12 + j * 4);
    [linked, p(2, 0), p(2, 1), p(2, 2), p(3, 0), p(3, 1), p(3, 2)]
}

#[test]
fn ranger_pose_materials_and_textures_match_original_routines() {
    let Some(vfs) = vfs() else { return };
    let report = json(rsage_assets::w3d::load(vfs, MODEL).unwrap());
    let files = model_files(vfs, &report);
    let pivots = files
        .iter()
        .flat_map(|f| children(f))
        .filter(|(k, _)| *k == 0x100)
        .map(|(_, d)| wire(d))
        .find(|n| fixed(&n[&0x101][4..20]) == report["hierarchy"])
        .expect("integration requires a referenced hierarchy")[&0x102];
    let mut meshes = std::collections::BTreeMap::new();
    let mut boxes = vec![];
    let documented = report["files"][0]["document"]["meshes"].as_array().unwrap();
    for (kind, data) in children(&files[0]) {
        if kind == 0 {
            let nested = wire(data);
            let h = nested[&0x1f];
            assert_eq!(h.len(), 116);
            let (version, attributes) = (u32_at(h, 0), u32_at(h, 4));
            let name = mesh_name(h);
            let (nt, nv) = (u32_at(h, 40) as usize, u32_at(h, 44) as usize);
            assert!(nested[&2].len() == nv * 12 && nested[&3].len() == nv * 12);
            assert_eq!(nested[&0x20].len(), nt * 32);
            let mesh = documented.iter().find(|m| m["name"] == name).unwrap();
            assert_eq!(
                (
                    &mesh["vertex_count"],
                    &mesh["triangle_count"],
                    &mesh["attributes"],
                    &mesh["version"]
                ),
                (&json!(nv), &json!(nt), &json!(attributes), &json!(version))
            );
            let hashed: Vec<u8> = [2, 3, 0x20, 0xe]
                .iter()
                .filter_map(|k| nested.get(k))
                .flat_map(|d| d.iter().copied())
                .collect();
            assert_eq!(mesh["geometry_sha256"], sha(&hashed));
            meshes.insert(name, (nested, nv, nt, attributes));
        } else if kind == 0x740 {
            boxes.push(fixed(&data[8..40]));
        }
    }
    let hlod = chunk(&files[0], 0x700);
    let lod = report["lod_index"].as_u64().unwrap() as usize;
    let array = children(hlod)
        .into_iter()
        .filter(|(k, _)| *k == 0x702)
        .nth(lod)
        .unwrap()
        .1;
    let (mut geometry, mut actual, mut omitted) = (vec![], vec![], vec![]);
    for (kind, data) in children(array) {
        if kind != 0x704 {
            continue;
        }
        let (bone, name) = (u32_at(data, 0), fixed(&data[4..36]));
        if boxes.contains(&name) || meshes[&name].3 & 0x1000 != 0 {
            omitted.push(name);
            continue;
        }
        let (nested, nv, nt, _) = &meshes[&name];
        let vertices: Vec<String> = (0..*nv).map(|i| join(vertex(nested, i, bone))).collect();
        let request = format!(
            "1\n{}\n{}\n{nv}\n{}\n",
            pivots.len() / 60,
            join(pivots),
            vertices.join("\n")
        );
        let posed = oracle_json("w3d", &request);
        for v in posed[0]["vertices"].as_array().unwrap() {
            for x in values(v) {
                geometry.extend((x as u32).to_le_bytes());
            }
        }
        for i in 0..*nt {
            geometry.extend(&nested[&0x20][i * 32..i * 32 + 12]);
        }
        actual.push(json!({"name": name, "vertex_count": nv, "triangle_count": nt}));
    }
    let summarized: Vec<Value> = report["meshes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| json!({"name": m["name"], "vertex_count": m["vertex_count"], "triangle_count": m["triangle_count"]}))
        .collect();
    assert_eq!(actual, summarized);
    assert_eq!(report["omitted_subobjects"], json!(omitted));
    assert_eq!(
        report["posed_geometry_sha256"],
        sha(&geometry),
        "original posed geometry differs"
    );

    // Material data decoded independently from the wire, not copied from Rust.
    for posed in report["meshes"].as_array().unwrap() {
        let (nested, nv, nt, _) = &meshes[posed["name"].as_str().unwrap()];
        let mat = &posed["material"];
        let names_len = mat["texture_names"].as_array().unwrap().len() as u32;
        let header = nested[&0x28];
        assert_eq!(
            [
                u32_at(header, 0),
                u32_at(header, 4),
                u32_at(header, 8),
                u32_at(header, 12)
            ],
            [1, 1, 1, names_len]
        );
        assert_eq!(mat["shader"], json!(nested[&0x29]));
        let vm = wire(
            children(nested[&0x2a])
                .into_iter()
                .find(|(k, _)| *k == 0x2b)
                .unwrap()
                .1,
        );
        assert_eq!(mat["name"], fixed(vm[&0x2c]));
        let raw = vm[&0x2d];
        assert_eq!(u32_at(raw, 0), 0);
        for (key, offset) in [
            ("ambient", 4),
            ("diffuse", 8),
            ("specular", 12),
            ("emissive", 16),
        ] {
            assert_eq!(mat[key], json!(&raw[offset..offset + 3]), "{key}");
        }
        for (i, key) in ["shininess", "opacity", "translucency"].iter().enumerate() {
            let value = f32::from_le_bytes(raw[20 + i * 4..24 + i * 4].try_into().unwrap());
            assert_eq!(bits(&mat[key]), value.to_bits(), "{key}");
        }
        let names: Vec<String> = children(nested[&0x30])
            .into_iter()
            .filter(|(k, _)| *k == 0x31)
            .map(|(_, d)| fixed(wire(d)[&0x32]))
            .collect();
        assert_eq!(mat["texture_names"], json!(names));
        let stage = wire(wire(nested[&0x38])[&0x48]);
        let mut ids: Vec<u32> = stage[&0x49]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect();
        if ids.len() == 1 {
            ids = vec![ids[0]; *nt];
        }
        assert_eq!(mat["triangle_texture_ids"], json!(ids));
        let uv: Vec<u32> = stage[&0x4a][..nv * 8]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect();
        let original = oracle_json("materials", &format!("U {nv} {}", join(uv)));
        let packed: Vec<u8> = values(&original)
            .iter()
            .flat_map(|&v| (v as u32).to_le_bytes())
            .collect();
        assert_eq!(mat["uv_sha256"], sha(&packed));
        let wire_bytes: Vec<u8> = [0x28, 0x29, 0x2a, 0x30, 0x38]
            .iter()
            .flat_map(|k| nested[k].iter().copied())
            .collect();
        assert_eq!(mat["wire_sha256"], sha(&wire_bytes));
        for (name, index) in names
            .iter()
            .zip(posed["texture_indices"].as_array().unwrap())
        {
            let requested = &report["textures"][index.as_u64().unwrap() as usize]["requested_name"];
            assert_eq!(
                requested.as_str().unwrap().to_lowercase(),
                name.to_lowercase()
            );
        }
    }
    check_textures_against_original(vfs, &report);
}

fn check_textures_against_original(vfs: &rsage_assets::vfs::VirtualFileSystem, report: &Value) {
    for texture in report["textures"].as_array().unwrap() {
        let path = texture["path"].as_str().unwrap();
        let data = vfs.read(path).unwrap();
        assert_eq!(texture["bytes"], data.len());
        assert_eq!(texture["sha256"], sha(&data));
        let image = &texture["image"];
        let (w, h) = (
            image["width"].as_u64().unwrap() as usize,
            image["height"].as_u64().unwrap() as usize,
        );
        let rgba: Vec<u8> = if path.ends_with(".dds") {
            assert!(&data[..4] == b"DDS " && matches!(&data[84..88], b"DXT1" | b"DXT5"));
            let dxt5 = &data[84..88] == b"DXT5";
            assert_eq!((u32_at(&data, 12), u32_at(&data, 16)), (h as u32, w as u32));
            assert_eq!(image["stored_mip_count"], u32_at(&data, 28));
            let block = &data[128..128 + w * h / if dxt5 { 1 } else { 2 }];
            let mode = if dxt5 { "5" } else { "D" };
            let pixels = oracle_json("materials", &format!("{mode} {w} {h} {}", join(block)));
            values(&pixels)
                .iter()
                .flat_map(|&p| [(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8])
                .collect()
        } else {
            assert!(data[1..3] == [0, 2] && data[16] == 32);
            assert_eq!((u16_at(&data, 12), u16_at(&data, 14)), (w as u16, h as u16));
            // Independent TGA traversal: the loader's XOR then Load_Image origin.
            let start = 18 + data[0] as usize;
            let mut rows: Vec<&[u8]> = (0..h)
                .map(|y| &data[start + y * w * 4..start + (y + 1) * w * 4])
                .collect();
            if (data[17] ^ 0x20) & 0x20 != 0 {
                rows.reverse();
            }
            let mut rgba = vec![];
            for row in rows {
                let mut pixels: Vec<&[u8; 4]> = row.as_chunks::<4>().0.iter().collect();
                if data[17] & 0x10 != 0 {
                    pixels.reverse();
                }
                for p in pixels {
                    rgba.extend([p[2], p[1], p[0], p[3]]);
                }
            }
            rgba
        };
        assert_eq!(image["decoded_mip_count"], 1);
        assert_eq!(
            image["rgba_sha256"],
            sha(&rgba),
            "decoded original texture differs"
        );
    }
}

#[test]
fn dozer_textures_match_original_dxt5_routine() {
    let Some(vfs) = vfs() else { return };
    let report = json(rsage_assets::w3d::load(vfs, "art/w3d/avconstdoz_a.w3d").unwrap());
    assert!(
        report["textures"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["image"]["format"] == "dds_dxt5_original_cpu")
    );
    check_textures_against_original(vfs, &report);
}

#[test]
fn ranger_idle_and_fire_clips_match_original_routines() {
    let Some(vfs) = vfs() else { return };
    let loaded = rsage_assets::w3d::load(vfs, MODEL).unwrap();
    let model = json(&loaded);
    let files = model_files(vfs, &model);
    let hierarchy = files
        .iter()
        .flat_map(|f| children(f))
        .find(|(k, _)| *k == 0x100)
        .unwrap()
        .1;
    let pivots = wire(hierarchy)[&0x102].to_vec();
    let mut meshes = std::collections::BTreeMap::new();
    for (kind, value) in children(&files[0]) {
        if kind == 0 {
            let nested = wire(value);
            meshes.insert(mesh_name(nested[&0x1f]), nested);
        }
    }
    let hlod = chunk(&files[0], 0x700);
    let lod = model["lod_index"].as_u64().unwrap() as usize;
    let lod = children(hlod)
        .into_iter()
        .filter(|(k, _)| *k == 0x702)
        .nth(lod)
        .unwrap()
        .1;
    let attachment: std::collections::BTreeMap<String, u32> = children(lod)
        .into_iter()
        .filter(|(k, _)| *k == 0x704)
        .map(|(_, v)| (fixed(&v[4..36]), u32_at(v, 0)))
        .collect();
    let mut vertices = vec![];
    let mut sizes = vec![];
    for mesh in model["meshes"].as_array().unwrap() {
        let name = mesh["name"].as_str().unwrap();
        let n = mesh["vertex_count"].as_u64().unwrap() as usize;
        sizes.push(n);
        let bone = attachment.get(name).copied().unwrap_or(0);
        vertices.extend((0..n).map(|i| join(vertex(&meshes[name], i, bone))));
    }
    for path in ["art/w3d/airngr_sta.w3d", "art/w3d/airngr_ata.w3d"] {
        let raw = vfs.read(path).unwrap();
        let nested = children(chunk(&raw, 0x200));
        let header = nested.iter().find(|(k, _)| *k == 0x201).unwrap().1;
        let (version, name, tree) = (
            u32_at(header, 0),
            fixed(&header[4..20]),
            fixed(&header[20..36]),
        );
        let (count, fps) = (u32_at(header, 36), u32_at(header, 40));
        let channels: Vec<&[u8]> = nested
            .iter()
            .filter(|(k, _)| *k == 0x202)
            .map(|(_, v)| *v)
            .collect();
        // All original integer frames plus fractional rounding/reset boundaries.
        let mut frames: Vec<f32> = (0..count).map(|f| f as f32).collect();
        let c = count as f64;
        frames.extend([0.499999, 0.5, 0.500001, 1.5, c / 2.0 - 0.5, c - 0.5, c].map(|f| f as f32));
        let clip = rsage_assets::w3d::animation::load(vfs, path, &loaded).unwrap();
        let poses: Vec<_> = frames
            .iter()
            .map(|&f| rsage_assets::w3d::animation::sample(&loaded, &clip.clip, f).unwrap())
            .collect();
        let report = json(rsage_assets::w3d::animation::Inspection {
            animation: &clip,
            poses,
        });
        let loaded_clip = &report["animation"];
        let meta = &loaded_clip["clip"];
        assert_eq!(
            [
                &meta["version"],
                &meta["name"],
                &meta["hierarchy"],
                &meta["frame_count"],
                &meta["frame_rate"]
            ],
            [
                &json!(version),
                &json!(format!("{tree}.{name}")),
                &json!(tree),
                &json!(count),
                &json!(fps)
            ]
        );
        assert_eq!(loaded_clip["sha256"], sha(&raw));
        assert_eq!(loaded_clip["bytes"], raw.len());
        for (channel, m) in channels.iter().zip(meta["channels"].as_array().unwrap()) {
            let f = |i: usize| u16_at(channel, i * 2) as u64;
            let (first, last, n) = (f(0), f(1), f(2));
            assert_eq!(
                [
                    &m["first"],
                    &m["last"],
                    &m["vector_len"],
                    &m["kind"],
                    &m["pivot"]
                ],
                [
                    &json!(first),
                    &json!(last),
                    &json!(n),
                    &json!(f(3)),
                    &json!(f(4))
                ]
            );
            assert_eq!(
                m["ignored_trailing_bytes"],
                channel.len() as u64 - 12 - (last - first + 1) * n * 4
            );
        }
        let mut request = vec![frames.len().to_string()];
        for f in &frames {
            request.extend([
                (pivots.len() / 60).to_string(),
                join(&pivots),
                count.to_string(),
                channels.len().to_string(),
            ]);
            for channel in &channels {
                request.extend([channel.len().to_string(), join(*channel)]);
            }
            request.extend([
                f.to_bits().to_string(),
                "0".into(),
                "0".into(),
                vertices.len().to_string(),
            ]);
            request.extend(vertices.iter().cloned());
        }
        let expected = oracle_json("animation", &(request.join("\n") + "\n"));
        for (pose, value) in report["poses"]
            .as_array()
            .unwrap()
            .iter()
            .zip(expected.as_array().unwrap())
        {
            assert_eq!(pose["sampled_frame"], value["sampled_frame"]);
            let transforms: Vec<u8> = value["transforms"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|m| values(m).into_iter().flat_map(|v| (v as u32).to_le_bytes()))
                .collect();
            assert_eq!(pose["transforms_sha256"], sha(&transforms));
            let posed = value["vertices"].as_array().unwrap();
            let mut geometry = vec![];
            let mut offset = 0;
            for (mesh, n) in model["meshes"].as_array().unwrap().iter().zip(&sizes) {
                for v in &posed[offset..offset + n] {
                    geometry.extend(values(v).iter().flat_map(|&x| (x as u32).to_le_bytes()));
                }
                let triangles = meshes[mesh["name"].as_str().unwrap()][&0x20];
                for i in 0..mesh["triangle_count"].as_u64().unwrap() as usize {
                    geometry.extend(&triangles[i * 32..i * 32 + 12]);
                }
                offset += n;
            }
            assert_eq!(
                pose["geometry_sha256"],
                sha(&geometry),
                "{path} pose differs at {}",
                pose["requested_frame"]
            );
            let positions: Vec<[f32; 3]> = posed
                .iter()
                .map(|v| {
                    let v = values(v);
                    [0, 1, 2].map(|i| f32::from_bits(v[i] as u32))
                })
                .collect();
            for (key, pick) in [
                ("bounds_min", f32::min as fn(f32, f32) -> f32),
                ("bounds_max", f32::max),
            ] {
                for i in 0..3 {
                    let want = positions.iter().map(|p| p[i]).reduce(pick).unwrap();
                    let got = pose[key][i].as_f64().unwrap() as f32;
                    assert!((got - want).abs() < 1e-5, "{key}");
                }
            }
        }
    }
}

/// Tournament Desert's GlobalLighting (version 3): a MORNING map whose first terrain
/// light is warm and low; the two extra terrain lights are zero.
#[test]
fn map_global_lighting_decodes() {
    let Some(vfs) = vfs() else { return };
    let map = rsage_assets::map::load(vfs, MAP).unwrap();
    let lighting = map.terrain.world.lighting.as_ref().unwrap();
    assert_eq!(lighting.time_of_day, 1);
    let (terrain, objects) = lighting.current().unwrap();
    assert_eq!(terrain[0].ambient, [0.5, 0.39, 0.3]);
    assert_eq!(terrain[0].diffuse, [0.9, 0.71, 0.6]);
    assert_eq!(terrain[0].light_pos, [-0.96, 0.05, -0.29]);
    assert_eq!(terrain[1].diffuse, [0.0; 3]);
    assert_eq!(objects[0].diffuse, [0.9, 0.7, 0.6]);
    assert!(lighting.shadow_color.is_some());
}
