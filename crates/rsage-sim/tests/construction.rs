use rsage_sim::{
    construction::{self, Player, Rules},
    partition::{Geometry, Shape},
    terrain::Terrain,
};
use serde_json::Value;

#[test]
fn original_duration_and_binary32_progress_match_extracted_source() {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../tools/reference/geometry_vectors.json"
    ))
    .unwrap();
    for case in vectors["construction"]["cases"].as_array().unwrap() {
        let i = &case["inputs"];
        let real = |n: usize| i[n].as_f64().unwrap() as f32;
        let p = Player {
            money: 0,
            production: real(1) as i32,
            consumption: real(2) as i32,
            built: 0,
            spent: 0,
            earned: 0,
        };
        let r = Rules {
            height_variation: 0.0,
            edge_distance: 0.0,
            supply_border: 0.0,
            low_energy_penalty: real(3),
            min_low_energy_speed: real(4),
            max_low_energy_speed: real(5),
        };
        let frames = construction::frames(real(0), &p, &r);
        assert_eq!(frames as i64, case["expected"][0].as_i64().unwrap(), "{i}");
        let mut progress = 0.0f32;
        let mut steps = 0;
        while progress < 100.0 {
            progress += 100.0 / frames as f32;
            steps += 1;
        }
        assert_eq!(steps, case["expected"][1].as_u64().unwrap(), "{i}");
        assert_eq!(
            u64::from(progress.to_bits()),
            case["expected"][2].as_u64().unwrap(),
            "{i}"
        );
    }
}
fn rect(major: f32, minor: f32) -> Geometry {
    Geometry {
        shape: Shape::Box,
        small: false,
        major,
        minor,
    }
}
#[test]
fn footprint_snaps_edges_and_preserves_original_corner_only_overlap() {
    assert_eq!(
        construction::footprint([100.0, 200.0, 0.0], 0.0, rect(15.0, 10.0), 30.0),
        vec![[85.0, 190.0], [115.0, 190.0], [85.0, 210.0], [115.0, 210.0]]
    );
    // The original corner test misses crossing skinny rectangles at a displaced center.
    assert!(!construction::collides(
        [0.0; 3],
        rect(10.0, 1.0),
        5.0,
        0.0,
        [3.0, 0.0, 0.0],
        rect(1.0, 10.0),
        5.0,
        0.0
    ));
    assert!(construction::collides(
        [0.0; 3],
        rect(10.0, 1.0),
        5.0,
        0.0,
        [0.0; 3],
        rect(1.0, 10.0),
        5.0,
        0.0
    ));
    assert!(!construction::collides(
        [0.0; 3],
        rect(10.0, 10.0),
        5.0,
        0.0,
        [0.0, 0.0, 6.0],
        rect(10.0, 10.0),
        5.0,
        0.0
    ));
}
#[test]
fn box_flattening_caps_at_center_only_lowers_and_is_clone_local() {
    let mut heights = vec![20; 49];
    heights[3 * 7 + 3] = 8;
    heights[2 * 7 + 2] = 4;
    let original = Terrain::new(7, 7, 0, heights, vec![0; 7], vec![[6, 6]], 0).unwrap();
    let mut flat = original.clone();
    flat.flatten_box([30.0, 30.0, 0.0], 0.0, rect(10.0, 10.0))
        .unwrap();
    assert_ne!(original.identity(), flat.identity());
    assert_eq!(flat.sample(10.0, 10.0).unwrap().height, 5.0);
    assert_eq!(flat.sample(20.0, 20.0).unwrap().height, 2.5);
    assert_eq!(flat.sample(0.0, 0.0).unwrap().height, 12.5);
    assert_eq!(original.sample(10.0, 10.0).unwrap().height, 12.5);
    let id = flat.identity();
    flat.flatten_box(
        [30.0, 30.0, 0.0],
        0.0,
        Geometry {
            small: true,
            ..rect(10.0, 10.0)
        },
    )
    .unwrap();
    assert_eq!(id, flat.identity());
}
