use rsage_sim::{Command, Definitions, Order, RULES, geometry::RangeDefinition, objects::*};
use std::sync::Arc;

fn setup() -> (Scenario, Arc<[ThingTemplate]>) {
    let definitions = Definitions {
        unit: "unit".into(),
        weapon: "gun".into(),
        armor: "armor".into(),
        max_health: 180.0,
        initial_health: 180.0,
        damage: 5.0,
        small_arms_coefficient: 1.0,
        delay_frames: 3,
        reload_frames: 21,
        clip_size: 3,
        excluded_modules: vec![],
        range: Some(RangeDefinition {
            attack_range: 100.0,
            minimum_range: 0.0,
            bounding_circle_radius: 7.0,
        }),
    };
    let template = ThingTemplate {
        definitions,
        draw: None,
        modules: vec![
            ModuleData::ActiveBody { tag: "body".into() },
            ModuleData::DiagnosticSleep {
                tag: "counter".into(),
                frames: 7,
            },
            ModuleData::AttackUpdate { tag: "ai".into() },
        ],
    };
    let objects = [(91, 1, 0.0), (7, 2, 100.0), (42, 2, 1000.0)]
        .into_iter()
        .map(|(id, player, x)| Setup {
            id,
            player,
            unit: "unit".into(),
            position: [x, 0.0, 0.0],
            module_tags: None,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
        })
        .collect();
    (
        Scenario {
            schema_version: 2,
            rules: RULES.into(),
            content_fingerprint: "synthetic".into(),
            seed: 7,
            tick_limit: 400,
            objects,
            commands: vec![Command {
                tick: 0,
                player: 1,
                actor: 91,
                order: Order::Engage { target: 7 },
            }],
            assertions: vec![],
        },
        vec![template].into(),
    )
}
#[test]
fn modules_own_sleep_and_survive_heap_reordering_health_zero_and_explicit_destruction() {
    let (s, t) = setup();
    let mut w = World::new(&s, t, "synthetic").unwrap();
    assert_eq!(w.module_refs()[0].object, 91);
    assert_eq!(w.module_refs()[0].slot, 1);
    assert_eq!(w.module_refs()[1].object, 91);
    assert_eq!(w.module_refs()[1].slot, 2);
    for _ in 0..2 {
        w.step(|_| {});
    }
    assert_eq!(w.scheduler().modules()[0].next_frame(), 8);
    assert_eq!(w.scheduler().modules()[1].next_frame(), 2);
    let mut reference = w.clone();
    for _ in 2..400 {
        w.step(|_| {});
        reference.step(|_| {});
        assert_eq!(w.checksum(), reference.checksum());
    }
    assert_eq!(w.object(7).unwrap().actor.health, 0.0);
    assert_eq!(w.scheduler().heap().len(), 6); // death is not object/module destruction
    w.destroy(91).unwrap();
    assert_eq!(w.scheduler().heap().len(), 4);
    assert!(w.object(91).is_none());
    assert_eq!(w.object(7).unwrap().actor.id, 7);
    for _ in 0..30 {
        w.step(|_| {});
    }
    assert_eq!(w.object(42).unwrap().actor.shots, 0);
}
#[test]
fn range_state_and_scheduler_compose_and_aim_provider_is_not_forced_aligned() {
    let (mut s, t) = setup();
    let mut inside = World::new(&s, t.clone(), "synthetic").unwrap();
    assert!(inside.query(91, 7).unwrap().within_range);
    assert!(!inside.query(91, 42).unwrap().within_range);
    s.commands[0].order = Order::Engage { target: 42 };
    let mut outside = World::new(&s, t.clone(), "synthetic").unwrap();
    s.commands[0].order = Order::Engage { target: 7 };
    s.objects[0].aim_inputs.relative_angle = 1.0;
    let mut unaligned = World::new(&s, t, "synthetic").unwrap();
    for _ in 0..100 {
        inside.step(|_| {});
        outside.step(|_| {});
        unaligned.step(|_| {});
    }
    assert!(inside.object(91).unwrap().actor.shots > 0);
    assert_eq!(outside.object(91).unwrap().actor.shots, 0);
    assert_eq!(unaligned.object(91).unwrap().actor.shots, 0);
}
#[test]
fn unknown_module_and_bad_selection_are_rejected_before_ticks() {
    let (mut s, t) = setup();
    let mut bad = t.to_vec();
    bad[0].modules.push(ModuleData::Unsupported {
        tag: "x".into(),
        name: "UnportedDeathModule".into(),
    });
    assert!(
        World::new(&s, bad.into(), "synthetic")
            .unwrap_err()
            .contains("UnportedDeathModule")
    );
    s.objects[0].module_tags = Some(vec!["missing".into()]);
    assert!(World::new(&s, t, "synthetic").is_err());
}
#[test]
fn damage_uses_target_armor_and_body_not_shooter_parameters() {
    let (mut s, t) = setup();
    let mut templates = t.to_vec();
    let mut other = templates[0].clone();
    other.definitions.unit = "armored".into();
    other.definitions.small_arms_coefficient = 0.5;
    other.definitions.max_health = 500.0;
    other.definitions.initial_health = 500.0;
    templates.push(other);
    s.objects[1].unit = "armored".into();
    let mut w = World::new(&s, templates.into(), "synthetic").unwrap();
    let mut events = vec![];
    for _ in 0..10 {
        w.step(|e| events.push(e));
    }
    assert!(!events.is_empty());
    assert_eq!(events[0].damage, 2.5);
    assert_eq!(events[0].health, 497.5);
}
#[test]
fn condition_projection_keeps_primary_loop_through_reload() {
    let (s, t) = setup();
    let mut w = World::new(&s, t, "synthetic").unwrap();
    let mut saw_reload = false;
    for _ in 0..100 {
        w.step(|_| {});
        let o = w.object(91).unwrap();
        if o.actor.shots == 3 && o.actor.ready_at > w.tick() + 6 {
            assert!(o.conditions.using_primary);
            saw_reload = true;
        }
        assert!(!w.object(42).unwrap().conditions.using_primary);
    }
    assert!(saw_reload);
}

#[test]
fn duplicate_template_module_tags_fail_and_draw_data_does_not_change_simulation_identity() {
    let (s, t) = setup();
    let mut changed = t.to_vec();
    changed[0].draw = Some(DrawData {
        model: "presentation".into(),
        primary_animation: None,
        primary_mode: None,
    });
    let a = World::new(&s, t, "synthetic").unwrap();
    let b = World::new(&s, changed.clone().into(), "synthetic").unwrap();
    assert_eq!(a.checksum(), b.checksum());
    changed[0]
        .modules
        .push(ModuleData::ActiveBody { tag: "body".into() });
    assert!(
        World::new(&s, changed.into(), "synthetic")
            .unwrap_err()
            .contains("duplicate")
    );
}

#[test]
fn commands_wake_only_attack_modules_and_destroyed_targets_are_safe() {
    let (mut s, t) = setup();
    s.commands.push(Command {
        tick: 3,
        player: 1,
        actor: 91,
        order: Order::Stop,
    });
    let mut w = World::new(&s, t, "synthetic").unwrap();
    w.destroy(7).unwrap();
    for _ in 0..5 {
        w.step(|_| panic!("destroyed target cannot receive shots"));
    }
    assert_eq!(w.scheduler().modules()[0].next_frame(), 8);
    assert!(w.object(91).unwrap().actor.target.is_none());
    assert_eq!(w.scheduler().heap().len(), 4);
}
