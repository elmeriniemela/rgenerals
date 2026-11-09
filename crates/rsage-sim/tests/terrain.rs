use rsage_sim::terrain::Terrain;
use serde_json::Value;

fn bits(v: f32) -> u64 {
    u64::from(v.to_bits())
}
fn numbers(v: &Value) -> Vec<u64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_u64().unwrap())
        .collect()
}
#[test]
fn whole_original_terrain_queries_match_height_normal_cliff_extent_and_los_bits() {
    let vectors: Value =
        serde_json::from_str(include_str!("../../../tools/gameplay_terrain_vectors.json")).unwrap();
    for (index, case) in vectors["cases"].as_array().unwrap().iter().enumerate() {
        let i = &case["inputs"];
        let e = &case["expected"];
        let t = Terrain::new(
            i["width"].as_u64().unwrap() as u32,
            i["height"].as_u64().unwrap() as u32,
            i["border"].as_u64().unwrap() as u32,
            serde_json::from_value(i["heights"].clone()).unwrap(),
            serde_json::from_value(i["cliff"].clone()).unwrap(),
            serde_json::from_value(i["boundaries"].clone()).unwrap(),
            i["active_boundary"].as_u64().unwrap() as usize,
        )
        .unwrap();
        let info = t.info();
        for (actual, expected) in [
            (info.extent, &e["extent"]),
            (info.maximum_pathfind_extent, &e["maximum"]),
        ] {
            let v: Vec<_> = actual.lo.into_iter().chain(actual.hi).map(bits).collect();
            assert_eq!(v, numbers(expected), "map {index} extent");
        }
        assert_eq!(
            info.extent_including_border
                .into_iter()
                .flatten()
                .map(bits)
                .collect::<Vec<_>>(),
            numbers(&e["border"])
        );
        for (p, expected) in i["points"]
            .as_array()
            .unwrap()
            .iter()
            .zip(e["samples"].as_array().unwrap())
        {
            let x = p[0].as_f64().unwrap() as f32;
            let y = p[1].as_f64().unwrap() as f32;
            let sample = t.sample(x, y).unwrap();
            let actual = [
                bits(sample.height),
                bits(sample.normal[0]),
                bits(sample.normal[1]),
                bits(sample.normal[2]),
                bits(sample.max_cell_height),
                u64::from(sample.cliff),
            ];
            assert_eq!(actual.to_vec(), numbers(expected), "map {index}, point {p}");
        }
        for (r, expected) in i["rays"]
            .as_array()
            .unwrap()
            .iter()
            .zip(e["los"].as_array().unwrap())
        {
            let r: Vec<_> = r
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(
                u64::from(
                    t.clear_line_of_sight([r[0], r[1], r[2]], [r[3], r[4], r[5]])
                        .unwrap()
                ),
                expected.as_u64().unwrap(),
                "map {index}, ray {r:?}"
            );
        }
    }
}
#[test]
fn malformed_terrain_and_nonfinite_queries_are_rejected() {
    assert!(Terrain::new(0, 2, 0, vec![], vec![], vec![], 0).is_err());
    assert!(Terrain::new(2, 2, 0, vec![0; 4], vec![0; 2], vec![[2, 2]], 1).is_err());
    assert!(Terrain::new(2, 2, 0, vec![0; 4], vec![0; 2], vec![[3, 2]], 0).is_err());
    let t = Terrain::new(2, 2, 0, vec![0; 4], vec![0; 2], vec![], 0).unwrap();
    assert_eq!(t.info().extent.hi, [0.0; 3]);
    for x in [f32::NAN, f32::INFINITY] {
        assert!(t.sample(x, 0.0).is_err());
        assert!(t.clear_line_of_sight([x, 0.0, 0.0], [0.0; 3]).is_err());
    }
}

/// Source-derived: BaseHeightMap clips off-map ground queries to edge samples.
#[test]
fn off_map_ground_queries_keep_the_edge_height() {
    let t = Terrain::new(2, 2, 0, vec![16, 32, 48, 64], vec![0; 2], vec![], 0).unwrap();
    for x in [100001.0, f32::MAX] {
        assert_eq!(t.sample(x, 0.0).unwrap().height, 20.0);
        assert_eq!(t.sample(-x, 0.0).unwrap().height, 10.0);
    }
}
