use rgenerals_sim::terrain::Terrain;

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

/// Source-derived: unused negative WorldHeightMap boundaries do not affect the
/// active extent or enlarge the maximum pathfinder extent.
#[test]
fn unused_negative_boundary_preserves_active_extent() {
    let build =
        |boundaries, active| Terrain::new(16, 16, 0, vec![0; 256], vec![0; 32], boundaries, active);
    let valid = build(vec![[12, 12]], 0).unwrap();
    let unused = build(vec![[12, 12], [-1, -1]], 0).unwrap();
    assert_eq!(valid.info().extent, unused.info().extent);
    assert_eq!(
        valid.info().maximum_pathfind_extent,
        unused.info().maximum_pathfind_extent
    );
    assert!(build(vec![[12, 12], [-1, -1]], 1).is_err());
}

/// Source-derived: classifyWallCells pinches the clear deck edge to CLIFF and
/// TerrainLogic selects the absolute WallHeight only over clear wall cells.
#[test]
fn wall_layer_pinches_edges_and_uses_absolute_height() {
    use rgenerals_sim::{
        pathfinding::{CELL_CLEAR, CELL_CLIFF},
        route::{LAYER_GROUND, LAYER_WALL},
        terrain::WallPiece,
    };
    let mut t = Terrain::new(32, 32, 0, vec![64; 1024], vec![0; 128], vec![[32, 32]], 0).unwrap();
    let piece = |x: f32| WallPiece {
        position: [x, 150.0],
        angle: 0.0,
        major: 70.0,
        minor: 70.0,
        boxed: true,
    };
    t.set_walls(&[piece(150.0), piece(290.0)], 100.0);
    let wall = t.wall().unwrap();
    assert!(wall.cells.contains(&CELL_CLIFF));
    assert!(wall.cells.contains(&CELL_CLEAR));
    assert!(t.point_on_wall(150.0, 150.0));
    assert!(!t.point_on_wall(82.0, 150.0));
    assert_eq!(t.wall_height(), 100.0);
    assert_eq!(t.layer_for_destination([150.0, 150.0, 100.0]), LAYER_WALL);
    assert_eq!(t.layer_for_destination([150.0, 150.0, 40.0]), LAYER_GROUND);
    assert_eq!(
        t.highest_layer_for_destination([150.0, 150.0, 99.0]),
        LAYER_GROUND
    );
    assert_eq!(
        t.highest_layer_for_destination([150.0, 150.0, 101.0]),
        LAYER_WALL
    );
    // A removed piece leaves the wall: its cells are reclassified within the same
    // allocated layer, while the other piece stays.
    let size = t.wall().unwrap().size;
    assert_eq!(t.remove_wall_piece([140.0, 150.0]), None);
    assert_eq!(t.remove_wall_piece([150.0, 150.0]), Some(piece(150.0)));
    assert_eq!(t.wall().unwrap().size, size);
    assert!(!t.point_on_wall(150.0, 150.0));
    assert!(t.point_on_wall(290.0, 150.0));
    assert_eq!(t.layer_for_destination([150.0, 150.0, 100.0]), LAYER_GROUND);
}
