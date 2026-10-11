use rsage_sim::{pathfinding::*, terrain::Terrain};
use serde_json::Value;
use std::sync::Arc;

#[test]
fn whole_original_polygon_water_and_ground_classification() {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../tools/reference/pathfinding_vectors.json"
    ))
    .unwrap();
    for (index, case) in vectors["cases"].as_array().unwrap().iter().enumerate() {
        let i = &case["inputs"];
        let t = Arc::new(
            Terrain::new(
                i["width"].as_u64().unwrap() as u32,
                i["height"].as_u64().unwrap() as u32,
                i["border"].as_u64().unwrap() as u32,
                serde_json::from_value(i["heights"].clone()).unwrap(),
                serde_json::from_value(i["cliff"].clone()).unwrap(),
                serde_json::from_value(i["boundaries"].clone()).unwrap(),
                i["active_boundary"].as_u64().unwrap() as usize,
            )
            .unwrap(),
        );
        let water = Water::new(serde_json::from_value(i["polygons"].clone()).unwrap()).unwrap();
        let grid = GroundGrid::new(t, water).unwrap();
        let expected: Vec<u8> = serde_json::from_value(case["expected"]["cells"].clone()).unwrap();
        assert_eq!(grid.cells(), expected, "map {index} classification");
        for (p, e) in i["points"]
            .as_array()
            .unwrap()
            .iter()
            .zip(case["expected"]["points"].as_array().unwrap())
        {
            let sample = grid
                .water_sample(p[0].as_f64().unwrap() as f32, p[1].as_f64().unwrap() as f32)
                .unwrap();
            assert_eq!(
                sample.polygon.unwrap_or(-2147483647) as i64,
                e[0].as_i64().unwrap(),
                "map {index} point {p}"
            );
            assert_eq!(
                sample.water_height.unwrap_or(-1234.0).to_bits() as u64,
                e[1].as_u64().unwrap(),
                "water {index} {p}"
            );
            assert_eq!(
                sample.terrain_height.to_bits() as u64,
                e[2].as_u64().unwrap(),
                "ground {index} {p}"
            );
            assert_eq!(
                sample.underwater as u64,
                e[3].as_u64().unwrap(),
                "underwater {index} {p}"
            );
        }
        assert_eq!(grid.cell(-1, 0), None);
        assert_eq!(grid.cell(grid.summary().width as i32, 0), None);
        assert!(grid.cell_at(f32::NAN, 0.0).is_err());
    }
    let mut n = 0;
    for ty in -1..7 {
        for mask in 0..32 {
            for flags in 0..4 {
                let c = (ty >= 0).then_some(ty as u8 | PINCHED);
                let e = &vectors["predicates"][n];
                n += 1;
                assert_eq!(surfaces(ty.max(0) as u8) as u64, e[0].as_u64().unwrap());
                assert_eq!(valid_terrain(c, mask) as u64, e[1].as_u64().unwrap());
                assert_eq!(
                    valid_position(c, mask, flags & 1 != 0, flags & 2 != 0) as u64,
                    e[2].as_u64().unwrap()
                );
            }
        }
    }
}
