use rsage_sim::{Definitions, RANGE_SCOPE, Scenario, World, geometry};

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
fn setup(distance: f32) -> (Scenario, Definitions) {
    let mut s: Scenario =
        serde_json::from_str(include_str!("../../../scenarios/ranger-weapon-body.json")).unwrap();
    s.content_fingerprint = "synthetic".into();
    s.scope = RANGE_SCOPE.into();
    s.assertions.clear();
    // Reverse placement order to exercise binding by actor ID.
    s.positions = Some(vec![
        geometry::Placement {
            actor: 2,
            position: [distance, 0.0, 900.0],
        },
        geometry::Placement {
            actor: 1,
            position: [0.0, 0.0, -800.0],
        },
    ]);
    let d = Definitions {
        unit: "AmericaInfantryRanger".into(),
        weapon: "synthetic".into(),
        armor: "synthetic".into(),
        max_health: 180.0,
        initial_health: 180.0,
        damage: 5.0,
        damage_type: rsage_sim::damage_types::DamageType::SmallArms,
        armor_table: rsage_sim::armor::ArmorTable::default(),
        delay_frames: 3,
        reload_frames: 21,
        clip_size: 3,
        pre_attack_delay: 0,
        pre_attack_per_clip: false,
        request_assist_range: 0.0,
        death_type: "NORMAL".into(),
        weapon_slots: None,
        projectile: None,
        bonus: None,
        anti: rsage_sim::weapon_set::ANTI_GROUND,
        excluded_modules: vec![],
        auto_reload_when_idle: 0,
        aim_delta: 0.0,
        return_to_base: false,
        extra_weapons: [None, None],
        range: Some(geometry::RangeDefinition {
            attack_range: 100.0,
            minimum_range: 0.0,
            bounding_circle_radius: 3.0,
        }),
    };
    (s, d)
}
#[test]
fn positioned_probe_gates_attempts_hashes_positions_and_preserves_rng() {
    for (distance, shots) in [(103.49999, 36), (103.5, 36), (103.50001, 0)] {
        let (s, d) = setup(distance);
        let mut w = World::new(&s, d, "synthetic").unwrap();
        let initial_rng = serde_json::to_string(w.random()).unwrap();
        assert_eq!(w.positions().unwrap()[1][0], distance);
        for _ in 0..s.tick_limit {
            w.step(|_| {});
        }
        assert_eq!(w.actors()[0].shots, shots);
        assert_eq!(w.actors()[1].health, if shots == 0 { 180.0 } else { 0.0 });
        assert_eq!(serde_json::to_string(w.random()).unwrap(), initial_rng);
    }
    let (s, d) = setup(20.0);
    let initial = World::new(&s, d.clone(), "synthetic").unwrap();
    let mut shifted = s.clone();
    shifted.positions.as_mut().unwrap()[0].position[2] += 1.0;
    assert_ne!(
        World::new(&shifted, d, "synthetic").unwrap().checksum(),
        initial.checksum()
    );
}
#[test]
fn unsupported_or_ambiguous_geometry_is_rejected() {
    let (s, d) = setup(20.0);
    for positions in [
        None,
        Some(vec![]),
        Some(vec![
            geometry::Placement {
                actor: 1,
                position: [0.0; 3]
            };
            2
        ]),
        Some(vec![
            geometry::Placement {
                actor: 1,
                position: [f32::NAN, 0.0, 0.0],
            },
            geometry::Placement {
                actor: 2,
                position: [0.0; 3],
            },
        ]),
    ] {
        let mut bad = s.clone();
        bad.positions = positions;
        assert!(World::new(&bad, d.clone(), "synthetic").is_err());
    }
    let mut legacy = s.clone();
    legacy.scope = rsage_sim::SCOPE.into();
    assert!(World::new(&legacy, d.clone(), "synthetic").is_err());
    let mut bad = d;
    bad.range.as_mut().unwrap().bounding_circle_radius = -1.0;
    assert!(World::new(&s, bad, "synthetic").is_err());
}
