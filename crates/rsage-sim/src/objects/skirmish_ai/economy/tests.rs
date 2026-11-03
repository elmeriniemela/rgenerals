use super::*;
use crate::objects::Setup as ObjectSetup;
use crate::{construction as c, production as p};

// Synthetic queue fixture. Movement and exits are exercised by stock-data
// scenarios; these tests isolate rejection, callback and recovery semantics.
fn world() -> World {
    let body = || ModuleSpec {
        data: ModuleData::ActiveBody {
            tag: "body".into(),
            max_health: 100.0,
            initial_health: 100.0,
        },
        interfaces: MODULEINTERFACE_BODY,
        phase: Phase::Normal,
        construct: vec![],
        created: vec![],
        helper: false,
    };
    let template = |name: &str, kind: &str| ThingTemplate {
        name: name.into(),
        default_armor: Some(Default::default()),
        kind_of: vec![kind.into()],
        modules: vec![body()],
        ..Default::default()
    };
    let registry = crate::players::Registry {
        players: vec![crate::players::Player {
            id: 1,
            name: "ai".into(),
            key: "ai".into(),
            faction: String::new(),
            side: String::new(),
            kind: crate::players::Kind::Computer,
            skirmish: true,
            start_index: Some(0),
            default_team: 0,
        }],
        teams: vec![crate::players::Team {
            name: "teamai".into(),
            owner: 1,
            singleton: true,
        }],
    };
    let scenario = Scenario {
        schema_version: 2,
        rules: RULES.into(),
        content_fingerprint: "synthetic".into(),
        seed: 7,
        tick_limit: 600,
        players: Some(registry),
        objects: [10, 20]
            .into_iter()
            .map(|id| ObjectSetup {
                id: Some(id),
                player: 1,
                unit: "factory".into(),
                position: [50.0, 50.0, 0.0],
                angle: 0.0,
                aim_inputs: AimInputs {
                    relative_angle: 0.0,
                    aim_delta: 0.0,
                    preventing_aim: false,
                },
                module_tags: None,
                team: None,
            })
            .collect(),
        ..Default::default()
    };
    let mut w = World::new(
        &scenario,
        vec![
            template("factory", "STRUCTURE"),
            template("builder", "DOZER"),
        ]
        .into(),
        "synthetic",
    )
    .unwrap();
    let geometry = crate::partition::Geometry {
        shape: crate::partition::Shape::Sphere,
        small: true,
        major: 1.0,
        minor: 1.0,
    };
    let spec = c::Spec {
        geometry,
        height: 2.0,
        cost: 100,
        seconds: 1.0,
        energy: 0,
        allowed: vec!["builder".into()],
        prerequisites: vec![],
        buildable: true,
        maximum: 0,
        exit_width: 0.0,
        bib_width: 0.0,
    };
    w.construction = Some(c::System {
        specs: vec![spec.clone(), spec].into(),
        rules: c::Rules::default(),
        restricted: vec![false; 2].into(),
        map_width: 16,
        map_border: 0,
        report: c::Report {
            players: [(
                1,
                c::Player {
                    money: 1000,
                    production: 0,
                    consumption: 0,
                    built: 0,
                    spent: 0,
                    earned: 0,
                },
            )]
            .into(),
            sites: BTreeMap::new(),
            tasks: BTreeMap::new(),
        },
    });
    w.terrain = Some(Arc::new(
        crate::terrain::Terrain::new(16, 16, 0, vec![0; 256], vec![0; 32], vec![[15, 15]], 0)
            .unwrap(),
    ));
    let movement = MoveSpec {
        locomotor: crate::locomotor::Definition {
            wheels: None,
            treads: false,
            speed: 1.0,
            damaged_speed: 1.0,
            turn_rate: 1.0,
            damaged_turn_rate: 1.0,
            acceleration: 1.0,
            damaged_acceleration: 1.0,
            braking: 1.0,
            wander_width: 0.0,
            wander_length: 0.0,
            downhill_only: false,
            allow_airborne_motive: false,
            stick_to_ground: true,
            airborne_friction: false,
            air: None,
            thrust: None,
            works_when_dead: false,
            slide_into_place: 0.0,
        },
        close_enough: 1.0,
        crusher: false,
        group_priority: 0,
        surfaces: 1,
        bounding_radius: 1.0,
        infantry: false,
        line_of_sight: false,
        taxi: None,
    };
    w.retained.move_specs = vec![None, Some(movement)].into();
    w.production = Some(p::System {
        specs: vec![
            Some(p::Spec {
                exit: p::Exit::Default,
                doors: None,
                max_queue: 9,
                quantity: vec![],
                complete_frames: 0,
                create_point: [0.0; 3],
                natural_rally: [0.0; 3],
                upgrades: vec![],
            }),
            None,
        ]
        .into(),
        queues: [(10, p::Queue::default()), (20, p::Queue::default())].into(),
        parking: BTreeMap::new(),
        rally_surfaces: 1,
    });
    let entry = |id| Entry {
        template: "factory".into(),
        location: [50.0, 50.0, 0.0],
        angle: 0.0,
        rebuilds: 0,
        initially_built: true,
        automatic: false,
        priority: false,
        object: Some(id),
        timestamp: 0,
        under_construction: false,
        gatherers: None,
        current_gatherers: 0,
    };
    w.skirmish = Some(Box::new(System {
        rules: Rules {
            structure_seconds: 1.0,
            resources_poor: 0,
            resources_wealthy: 10000,
            structures_poor_mod: 1.0,
            structures_wealthy_mod: 1.0,
            rebuild_delay_seconds: 10,
            supply_center_safe_radius: 250.0,
            rotate_skirmish_bases: false,
        },
        players: vec![Player {
            player: 1,
            build_list: vec![entry(10), entry(20)],
            structure_timer: 2,
            build_delay: 0,
            ready: false,
            can_build_base: false,
            can_build_units: true,
            team_delay: 0,
            build_queue: vec![],
            ready_queue: vec![],
            base_center: [50.0; 2],
            base_radius: 0.0,
            enemy: None,
            frame_to_check_enemy: 0,
            warehouse: None,
            frame_last_building_built: 0,
            gatherers: 1,
        }],
        angles: vec![0.0; 2].into(),
    }));
    w
}

#[test]
fn factory_choice_rejection_duplicate_suppression_and_cancellation_accounting() {
    let mut w = world();
    w.ai_queue_dozer(0);
    assert_eq!(w.ai_ref(0).build_queue.len(), 1);
    assert_eq!(w.ai_ref(0).build_queue[0].factory, Some(10));
    assert_eq!(w.money(1), 900);
    assert_eq!(w.ai_find_factory(0, 1, false), Some(20));
    w.ai_queue_dozer(0);
    assert_eq!(w.money(1), 900);
    w.queue_unit(20, "builder", 1);
    assert_eq!(w.ai_find_factory(0, 1, false), None);
    assert_eq!(w.ai_find_factory(0, 1, true), Some(20));
    w.cancel_unit(2, 10, 1); // wrong owner changes nothing
    assert_eq!(w.money(1), 800);
    w.cancel_unit(1, 10, 1);
    assert_eq!(w.money(1), 900);
    w.ai_update_economy(0);
    assert!(
        w.production.as_ref().unwrap().queues[&10]
            .entries
            .is_empty()
    );
    // Original validateFactory only tests existence/owner: cancellation does not
    // clear the outstanding work order or silently buy a replacement.
    assert_eq!(w.ai_ref(0).build_queue[0].factory, Some(10));
    let mut poor = world();
    poor.construction
        .as_mut()
        .unwrap()
        .report
        .players
        .get_mut(&1)
        .unwrap()
        .money = 0;
    poor.ai_queue_dozer(0);
    assert_eq!(poor.ai_ref(0).build_queue[0].factory, None);
    assert!(
        poor.production.as_ref().unwrap().queues[&10]
            .entries
            .is_empty()
    );
    poor.objects[0].as_mut().unwrap().sold = true;
    poor.objects[1].as_mut().unwrap().conditions.constructing = true;
    assert_eq!(poor.ai_find_factory(0, 1, true), None);
}

#[test]
fn factory_loss_retries_once_units_enable_and_callback_completes_in_lockstep() {
    let mut w = world();
    w.ai_set_can_build(1, None, Some(false));
    w.ai_queue_dozer(0); // temporary economy override buys the first builder
    w.kill_object(10);
    w.destroy(10).unwrap();
    assert_eq!(w.money(1), 1000); // producer removal refunded it
    w.ai_update_economy(0);
    assert_eq!(w.ai_ref(0).build_queue[0].factory, Some(10));
    w.ai_set_can_build(1, None, Some(true));
    w.ai_update_economy(0); // validateFactory clears missing factory
    assert_eq!(w.ai_ref(0).build_queue[0].factory, None);
    w.ai(0).team_delay = 0;
    let mut replay = w.clone();
    for world in [&mut w, &mut replay] {
        world.ai_update_economy(0);
        assert_eq!(world.ai_ref(0).build_queue[0].factory, Some(20));
        let mut setup = setup_builder();
        setup.id = None;
        let id = world.new_object(&setup).unwrap();
        world.ai_unit_produced(999, id); // unrelated factory cannot complete it
        assert!(!world.ai_ref(0).build_queue[0].completed);
        world.ai_unit_produced(20, id);
        assert!(world.ai_ref(0).build_queue[0].completed);
        assert_eq!(world.object(id).unwrap().team, Some(0));
        world.ai_update_economy(0);
        assert!(world.ai_ref(0).build_queue.is_empty());
        assert_eq!(world.money(1), 900);
    }
    assert_eq!(w.checksum(), replay.checksum());
    replay.ai(0).team_delay += 1;
    assert_ne!(
        w.checksum(),
        replay.checksum(),
        "queue timers enter authoritative checksum"
    );
}

fn setup_builder() -> ObjectSetup {
    ObjectSetup {
        id: None,
        player: 1,
        unit: "builder".into(),
        position: [50.0, 50.0, 0.0],
        angle: 0.0,
        aim_inputs: AimInputs {
            relative_angle: 0.0,
            aim_delta: 0.0,
            preventing_aim: false,
        },
        module_tags: None,
        team: None,
    }
}
