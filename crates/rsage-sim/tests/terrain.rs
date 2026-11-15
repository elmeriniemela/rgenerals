use rsage_sim::terrain::Terrain;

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
