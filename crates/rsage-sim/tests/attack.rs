use rsage_sim::{
    attack::{Attack, Inputs, WeaponStatus},
    state_machine::DONE,
    *,
};
use serde_json::{Value, json};

#[test]
fn selected_original_attack_branches_match_every_tick_state_flags_and_weapon_cadence() {
    let vectors: Value =
        serde_json::from_str(include_str!("../../../tools/reference/attack_vectors.json")).unwrap();
    for c in vectors["cases"].as_array().unwrap() {
        let mut attack = Attack::default();
        let input = Inputs {
            victim_alive: true,
            relative_angle: c["angle"].as_f64().unwrap() as f32,
            aim_delta: c["aim_delta"].as_f64().unwrap() as f32,
            preventing_aim: c["preventing"].as_bool().unwrap(),
            orientation: None,
            weapon_status: WeaponStatus::Ready,
        };
        attack.start(0, input);
        let mut ammo = 3;
        let mut ready = 0;
        let mut actual = vec![];
        for tick in 0..c["ticks"].as_u64().unwrap() as u32 {
            let shot = attack.update(
                tick,
                Inputs {
                    orientation: None,
                    weapon_status: if tick >= ready {
                        WeaponStatus::Ready
                    } else {
                        WeaponStatus::NotReady
                    },
                    ..input
                },
            );
            if shot {
                ammo -= 1;
                if ammo == 0 {
                    ammo = 3;
                    ready = tick + c["reload"].as_u64().unwrap() as u32;
                } else {
                    ready = tick + c["delay"].as_u64().unwrap() as u32;
                }
            }
            let s = attack.snapshot();
            actual.push(json!([
                tick,
                s.machine.current.unwrap_or(DONE),
                u32::from(s.aiming) + 2 * u32::from(s.firing),
                u32::from(shot),
                ammo,
                ready
            ]));
        }
        assert_eq!(json!(actual), c["expected"], "{c}");
    }
}

fn setup() -> (Scenario, Definitions) {
    let mut s: Scenario =
        serde_json::from_str(include_str!("../../../scenarios/ranger-attack-states.json")).unwrap();
    s.content_fingerprint = "synthetic".into();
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
        range: None,
    };
    (s, d)
}
#[test]
fn attack_scenario_reproduces_reference_firing_ticks_and_keeps_old_probe_independent() {
    let (s, d) = setup();
    let mut traced = World::new(&s, d.clone(), "synthetic").unwrap();
    let mut silent = traced.clone();
    let mut ticks = vec![];
    for _ in 0..s.tick_limit {
        traced.step(|e| ticks.push(e.tick));
        silent.step(|_| {});
        assert_eq!(traced.checksum(), silent.checksum());
    }
    let vectors: Value =
        serde_json::from_str(include_str!("../../../tools/reference/attack_vectors.json")).unwrap();
    let expected: Vec<_> = vectors["cases"][0]["expected"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r[3] == 1)
        .take(36)
        .map(|r| r[0].as_u64().unwrap() as u32)
        .collect();
    assert_eq!(ticks, expected);
    assert!(s.assertions.iter().all(|a| traced.check_assertion(a)));
    assert!(traced.attack_states().unwrap()[0].machine.current.is_none());
    let mut old = s;
    old.scope = SCOPE.into();
    old.assertions.clear();
    let mut old = World::new(&old, d, "synthetic").unwrap();
    let mut first_shot = None;
    old.step(|e| first_shot = Some(e.tick));
    assert_eq!(first_shot, Some(0));
}
#[test]
fn stop_dead_target_and_reengage_clear_attack_flags_without_firing_early() {
    let mut a = Attack::default();
    let input = Inputs {
        victim_alive: true,
        relative_angle: 0.0,
        aim_delta: 0.0,
        preventing_aim: false,
        orientation: None,
        weapon_status: WeaponStatus::Ready,
    };
    a.start(0, input);
    assert!(!a.update(0, input));
    assert!(a.snapshot().firing);
    a.stop(1, input);
    assert!(!a.snapshot().firing);
    assert!(!a.snapshot().aiming);
    assert!(!a.update(1, input));
    a.start(2, input);
    assert!(!a.update(2, input));
    assert!(a.update(3, input));
    assert!(!a.update(
        4,
        Inputs {
            victim_alive: false,
            ..input
        }
    ));
    assert!(!a.snapshot().aiming);
    a.start(
        5,
        Inputs {
            victim_alive: false,
            ..input
        },
    );
    assert!(a.snapshot().machine.current.is_none());
}

#[test]
fn scheduled_attack_registration_delays_first_update_and_matches_composed_source_vectors() {
    let (mut s, d) = setup();
    s.scope = SCHEDULED_SCOPE.into();
    for assertion in &mut s.assertions {
        if let Assertion::DeathTick { tick, .. } = assertion {
            *tick = 340;
        }
    }
    let mut world = World::new(&s, d, "synthetic").unwrap();
    let mut clone = world.clone();
    let mut ticks = vec![];
    for _ in 0..s.tick_limit {
        world.step(|e| ticks.push(e.tick));
        clone.step(|_| {});
        assert_eq!(world.checksum(), clone.checksum());
    }
    let vectors: Value =
        serde_json::from_str(include_str!("../../../tools/reference/attack_vectors.json")).unwrap();
    let expected: Vec<_> = vectors["cases"][0]["expected"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r[3] == 1)
        .take(36)
        .map(|r| r[0].as_u64().unwrap() as u32 + 1)
        .collect();
    // Composition check: original registration wakes at frame one, then our
    // fixture binding returns one-frame sleeps. Not a full AI oracle.
    assert_eq!(ticks, expected);
    assert!(s.assertions.iter().all(|a| world.check_assertion(a)));
    assert!(world.scheduler().unwrap().current().is_none());
}

#[test]
fn scheduled_mutual_kill_uses_heap_structure_and_declared_registration_order() {
    let (mut s, mut d) = setup();
    s.scope = SCHEDULED_SCOPE.into();
    s.assertions.clear();
    s.commands.push(Command {
        tick: 0,
        player: 2,
        actor: 2,
        order: Order::Engage { target: 1 },
    });
    d.initial_health = 5.0;
    let mut world = World::new(&s, d.clone(), "synthetic").unwrap();
    s.actors.reverse();
    let mut reversed = World::new(&s, d, "synthetic").unwrap();
    assert_ne!(world.checksum(), reversed.checksum());
    for _ in 0..3 {
        world.step(|_| {});
        reversed.step(|_| {});
    }
    // Two equal-priority resident modules alternate which one updates first.
    // Frame one only aims; frame two fires, in reverse registration order.
    assert_eq!(world.actors()[0].death_tick, Some(2));
    assert_eq!(world.actors()[1].health, 5.0);
    assert_eq!(reversed.actors()[1].death_tick, Some(2));
    assert_eq!(reversed.actors()[0].health, 5.0);
    assert_eq!(world.actors()[0].shots, 0);
    assert_eq!(world.actors()[1].shots, 1);
}

#[test]
fn scheduled_commands_apply_before_due_updates_and_reengage_without_early_fire() {
    let (mut s, d) = setup();
    s.scope = SCHEDULED_SCOPE.into();
    s.commands.extend([
        Command {
            tick: 2,
            player: 1,
            actor: 1,
            order: Order::Stop,
        },
        Command {
            tick: 3,
            player: 1,
            actor: 1,
            order: Order::Engage { target: 2 },
        },
    ]);
    s.assertions.clear();
    let mut world = World::new(&s, d, "synthetic").unwrap();
    let mut shots = vec![];
    for _ in 0..5 {
        world.step(|event| shots.push(event.tick));
    }
    assert_eq!(shots, [4]); // Stop cancels frame 2's due Fire update.
    assert_eq!(world.actors()[1].health, 175.0);
}
