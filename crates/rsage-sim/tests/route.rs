use rsage_sim::{pathfinding::*, route::*, terrain::Terrain};
use serde_json::Value;
use std::sync::Arc;

fn f(v: &Value) -> f32 {
    v.as_f64().unwrap() as f32
}
fn point(v: &Value) -> [f32; 3] {
    [f(&v[0]), f(&v[1]), f(&v[2])]
}

#[test]
fn original_zones_hierarchical_pass_and_find_path() {
    let vectors: Value =
        serde_json::from_str(include_str!("../../../tools/reference/route_vectors.json")).unwrap();
    for (index, case) in vectors["cases"].as_array().unwrap().iter().enumerate() {
        let m = &case["inputs"]["map"];
        let terrain = Arc::new(
            Terrain::new(
                m["width"].as_u64().unwrap() as u32,
                m["height"].as_u64().unwrap() as u32,
                m["border"].as_u64().unwrap() as u32,
                serde_json::from_value(m["heights"].clone()).unwrap(),
                serde_json::from_value(m["cliff"].clone()).unwrap(),
                serde_json::from_value(m["boundaries"].clone()).unwrap(),
                m["active_boundary"].as_u64().unwrap() as usize,
            )
            .unwrap(),
        );
        let water = Water::new(serde_json::from_value(m["polygons"].clone()).unwrap()).unwrap();
        let grid = GroundGrid::new(terrain, water).unwrap();
        let mut finder = Pathfinder::new(&grid).unwrap();
        let e = &case["expected"];
        let zones = finder.zone_report();
        assert_eq!(
            zones.max_zone as u64,
            e["max_zone"].as_u64().unwrap(),
            "map {index} max zone"
        );
        for (i, (c, z)) in e["cells"]
            .as_array()
            .unwrap()
            .iter()
            .zip(&zones.cell_zones)
            .enumerate()
        {
            assert_eq!(
                c[0].as_u64().unwrap() as u8,
                grid.cells()[i],
                "map {index} cell {i} type"
            );
            assert_eq!(
                c[1].as_u64().unwrap() as u16,
                *z,
                "map {index} cell {i} zone"
            );
        }
        let expected_zones: Vec<[u16; 6]> = serde_json::from_value(e["zones"].clone()).unwrap();
        assert_eq!(
            zones.zones, expected_zones,
            "map {index} zone equivalencies"
        );
        for (b, (expected, actual)) in e["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .zip(&zones.blocks)
            .enumerate()
        {
            let expected = expected.as_array().unwrap();
            assert_eq!(
                expected[0].as_u64().unwrap() as u16,
                actual.0,
                "map {index} block {b} first"
            );
            assert_eq!(
                expected[1].as_u64().unwrap() as u16,
                actual.1,
                "map {index} block {b} count"
            );
            let tables: Vec<[u16; 4]> = expected[2..]
                .iter()
                .map(|v| serde_json::from_value(v.clone()).unwrap())
                .collect();
            assert_eq!(tables, actual.2, "map {index} block {b} tables");
        }
        assert_eq!(zones.blocks.len(), e["blocks"].as_array().unwrap().len());
        for (q, (input, expected)) in case["inputs"]["queries"]
            .as_array()
            .unwrap()
            .iter()
            .zip(e["queries"].as_array().unwrap())
            .enumerate()
        {
            let o = &input["object"];
            let mover = Mover {
                bounding_radius: f(&o["radius"]),
                crusher: o["crusher"].as_i64().unwrap() > 0,
                human: o["human"].as_bool().unwrap(),
                surfaces: input["surfaces"].as_u64().unwrap() as u32,
                downhill_only: input["downhill"].as_bool().unwrap(),
            };
            let (from, to) = (point(&input["from"]), point(&input["to"]));
            let label = format!("map {index} query {q} {mover:?} {from:?}->{to:?}");
            assert_eq!(
                finder.quick_does_path_exist(mover.surfaces, from, to),
                expected["exists"].as_u64().unwrap() != 0,
                "{label} exists"
            );
            let path = finder.find_path(&mover, from, to);
            let passable: Vec<bool> = expected["passable"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64() == Some(1))
                .collect();
            assert_eq!(
                finder.passable_blocks(),
                passable,
                "{label} passable blocks"
            );
            assert_eq!(
                finder.free_cell_infos() as u64,
                expected["free"].as_u64().unwrap(),
                "{label} free infos"
            );
            assert_eq!(
                finder.cumulative_cells() as i64,
                expected["cumulative"].as_i64().unwrap(),
                "{label} cells"
            );
            let ep = &expected["path"];
            let Some(path) = path else {
                assert!(ep.is_null(), "{label}: expected a path");
                continue;
            };
            assert!(!ep.is_null(), "{label}: unexpected path {path:?}");
            assert_eq!(
                path.optimized,
                ep["optimized"].as_u64() == Some(1),
                "{label} optimized"
            );
            assert_eq!(
                path.blocked_by_ally,
                ep["blocked"].as_u64() == Some(1),
                "{label} blocked"
            );
            let nodes = ep["nodes"].as_array().unwrap();
            assert_eq!(path.nodes.len(), nodes.len(), "{label} node count {path:?}");
            for (n, (actual, e)) in path.nodes.iter().zip(nodes).enumerate() {
                let bits = |i: usize| e[i].as_u64().unwrap() as u32;
                let next = e[5].as_i64().unwrap();
                assert_eq!(
                    [
                        actual.pos[0].to_bits(),
                        actual.pos[1].to_bits(),
                        actual.pos[2].to_bits()
                    ],
                    [bits(0), bits(1), bits(2)],
                    "{label} node {n} position {path:?}"
                );
                assert_eq!(
                    actual.layer as u64,
                    e[3].as_u64().unwrap(),
                    "{label} node {n} layer"
                );
                assert_eq!(
                    actual.can_optimize as u64,
                    e[4].as_u64().unwrap(),
                    "{label} node {n} can optimize"
                );
                assert_eq!(
                    actual.next_optimized.map_or(-1, |v| v as i64),
                    next,
                    "{label} node {n} next optimized {path:?}"
                );
                assert_eq!(
                    [
                        actual.next_optimized_dist.to_bits(),
                        actual.next_optimized_dir[0].to_bits(),
                        actual.next_optimized_dir[1].to_bits()
                    ],
                    [bits(6), bits(7), bits(8)],
                    "{label} node {n} optimized segment"
                );
            }
        }
    }
}
