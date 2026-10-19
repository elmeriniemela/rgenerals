use rsage_sim::{
    ActorSetup, Assertion, Command, Definitions, Order, RULES, SCOPE, Scenario, World,
};

fn scenario() -> Scenario {
    Scenario {
        schema_version: 1,
        scope: SCOPE.into(),
        rules: RULES.into(),
        content_fingerprint: "synthetic".into(),
        seed: 5,
        tick_limit: 400,
        actors: vec![
            ActorSetup {
                id: 2,
                player: 2,
                unit: "probe".into(),
            },
            ActorSetup {
                id: 1,
                player: 1,
                unit: "probe".into(),
            },
        ],
        commands: vec![Command {
            tick: 0,
            actor: 1,
            player: 1,
            order: Order::Engage { target: 2 },
        }],
        assertions: vec![],
        positions: None,
    }
}
fn definitions() -> Definitions {
    Definitions {
        unit: "probe".into(),
        weapon: "probe".into(),
        armor: "probe".into(),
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
        range: None,
    }
}
#[test]
fn original_cpp_fragments_match_cadence_armor_clipping_and_reload() {
    let vectors: serde_json::Value =
        serde_json::from_str(include_str!("../../../tools/reference/combat_vectors.json")).unwrap();
    for c in vectors["cases"].as_array().unwrap() {
        let mut s = scenario();
        s.tick_limit = c["ticks"].as_u64().unwrap() as u32;
        let mut d = definitions();
        d.max_health = c["health"].as_f64().unwrap() as f32;
        d.initial_health = d.max_health;
        d.damage = c["damage"].as_f64().unwrap() as f32;
        d.armor_table.0[rsage_sim::damage_types::DamageType::SmallArms as usize] =
            c["coefficient"].as_f64().unwrap() as f32;
        d.clip_size = c["clip"].as_u64().unwrap() as u32;
        d.delay_frames = c["delay"].as_u64().unwrap() as u32;
        d.reload_frames = c["reload"].as_u64().unwrap() as u32;
        let mut w = World::new(&s, d, "synthetic").unwrap();
        let mut events = vec![];
        for _ in 0..s.tick_limit {
            w.step(|e| events.push(e));
        }
        let expected = c["events"].as_array().unwrap();
        assert_eq!(events.len(), expected.len());
        for (event, expected) in events.iter().zip(expected) {
            assert_eq!(event.tick, expected[0].as_u64().unwrap() as u32);
            for (actual, index) in [
                (event.damage, 1),
                (event.clipped_damage, 2),
                (event.health, 3),
            ] {
                assert_eq!(
                    actual.to_bits(),
                    (expected[index].as_f64().unwrap() as f32).to_bits()
                );
            }
        }
        assert_eq!(w.actors()[0].ammo, c["ammo"].as_u64().unwrap() as u32);
        assert_eq!(
            w.actors()[0].ready_at,
            c["ready_at"].as_u64().unwrap() as u32
        );
    }
}
#[test]
fn trace_collection_cloning_and_actor_input_order_do_not_change_state() {
    let s = scenario();
    let initial = World::new(&s, definitions(), "synthetic").unwrap();
    let random = initial.random().clone();
    let mut a = initial.clone();
    let mut b = initial;
    let mut count = 0;
    for _ in 0..400 {
        a.step(|_| count += 1);
        b.step(|_| {});
        assert_eq!(a.checksum(), b.checksum());
    }
    assert_eq!(count, 36);
    assert_eq!(a.random(), &random); // fixed timing consumes no RNG, even on reload
    assert!(a.check_assertion(&Assertion::DeathTick {
        actor: 2,
        tick: 303
    }));
    let mut reversed = s.clone();
    reversed.actors.reverse();
    assert_eq!(
        World::new(&s, definitions(), "synthetic")
            .unwrap()
            .checksum(),
        World::new(&reversed, definitions(), "synthetic")
            .unwrap()
            .checksum()
    );
}
#[test]
fn invalid_inputs_reject_before_tick_zero_and_configuration_is_in_checksum() {
    let s = scenario();
    let original = World::new(&s, definitions(), "synthetic")
        .unwrap()
        .checksum();
    let mut other = s.clone();
    other.commands.push(Command {
        tick: 10,
        actor: 1,
        player: 1,
        order: Order::Stop,
    });
    assert_ne!(
        original,
        World::new(&other, definitions(), "synthetic")
            .unwrap()
            .checksum()
    );
    other.commands[1].tick = 400;
    assert!(World::new(&other, definitions(), "synthetic").is_err());
    assert!(World::new(&s, definitions(), "changed").is_err());
    other = s.clone();
    other.commands[0].player = 2;
    assert!(World::new(&other, definitions(), "synthetic").is_err());
    other = s.clone();
    other.actors[0].unit = "unknown".into();
    assert!(World::new(&other, definitions(), "synthetic").is_err());
    other = s.clone();
    other.scope = "full_unit_simulation".into();
    assert!(World::new(&other, definitions(), "synthetic").is_err());
    let mut d = definitions();
    d.damage = f32::MAX;
    d.armor_table.0[rsage_sim::damage_types::DamageType::SmallArms as usize] = 2.0;
    assert!(World::new(&s, d, "synthetic").is_err());
}
#[test]
fn stop_reengage_and_mutual_fire_follow_declared_probe_order() {
    let mut s = scenario();
    s.commands.extend([
        Command {
            tick: 3,
            actor: 1,
            player: 1,
            order: Order::Stop,
        },
        Command {
            tick: 4,
            actor: 1,
            player: 1,
            order: Order::Engage { target: 2 },
        },
    ]);
    let mut w = World::new(&s, definitions(), "synthetic").unwrap();
    let mut shots = vec![];
    for _ in 0..8 {
        w.step(|e| shots.push(e.tick));
    }
    assert_eq!(shots, [0, 4, 7]);
    s = scenario();
    s.commands.push(Command {
        tick: 0,
        actor: 2,
        player: 2,
        order: Order::Engage { target: 1 },
    });
    let mut d = definitions();
    d.initial_health = 5.0;
    let mut w = World::new(&s, d, "synthetic").unwrap();
    w.step(|_| {});
    assert_eq!(w.actors()[0].health, 5.0);
    assert_eq!(w.actors()[1].health, 0.0);
    assert_eq!(w.actors()[1].shots, 0);
}
