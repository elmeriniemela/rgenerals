use rsage_sim::geometry;

#[test]
fn whole_original_routines_match_float_bits_and_range_boundaries() {
    let vectors: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tools/reference/geometry_vectors.json"
    ))
    .unwrap();
    for c in vectors["cases"].as_array().unwrap() {
        let x: Vec<f32> = c["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_f64().unwrap() as f32)
            .collect();
        let (d, v) =
            geometry::boundary_distance([x[0], x[1], x[2]], [x[3], x[4], x[5]], x[6], x[7]);
        let bits = [d.to_bits(), v[0].to_bits(), v[1].to_bits(), v[2].to_bits()];
        assert_eq!(
            bits.to_vec(),
            c["bits"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap() as u32)
                .collect::<Vec<_>>(),
            "{x:?}"
        );
        assert_eq!(
            geometry::within_range(d, x[8], x[9]),
            c["within"].as_bool().unwrap(),
            "{x:?}"
        );
    }
}
