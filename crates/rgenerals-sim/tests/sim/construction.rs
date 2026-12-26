use rgenerals_sim::{
    construction,
    partition::{Geometry, Shape},
    terrain::Terrain,
};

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
    flat.flatten([30.0, 30.0, 0.0], 0.0, rect(10.0, 10.0))
        .unwrap();
    assert_ne!(original.identity(), flat.identity());
    assert_eq!(flat.sample(10.0, 10.0).unwrap().height, 5.0);
    assert_eq!(flat.sample(20.0, 20.0).unwrap().height, 2.5);
    assert_eq!(flat.sample(0.0, 0.0).unwrap().height, 12.5);
    assert_eq!(original.sample(10.0, 10.0).unwrap().height, 12.5);
    let id = flat.identity();
    flat.flatten(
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
#[test]
fn cylinder_flattening_averages_inside_the_radius_without_a_center_cap() {
    let mut heights = vec![20; 49];
    heights[3 * 7 + 3] = 8;
    let mut flat = Terrain::new(7, 7, 0, heights, vec![0; 7], vec![[6, 6]], 0).unwrap();
    let cylinder = Geometry {
        shape: Shape::Cylinder,
        minor: 0.0,
        ..rect(15.0, 0.0)
    };
    // Nine grid points lie strictly inside: (8 + 8 * 20) / 9 rounds to 19.
    flat.flatten([30.0, 30.0, 0.0], 0.0, cylinder).unwrap();
    assert_eq!(flat.sample(30.0, 30.0).unwrap().height, 5.0);
    assert_eq!(flat.sample(20.0, 20.0).unwrap().height, 19.0 * 0.625);
    assert_eq!(flat.sample(10.0, 10.0).unwrap().height, 19.0 * 0.625);
    assert_eq!(flat.sample(0.0, 0.0).unwrap().height, 12.5);
}
