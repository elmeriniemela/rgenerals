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
            hive: vec![],
            swallow: vec![],
            subdual: None,
            life: Default::default(),
        },
        interfaces: MODULEINTERFACE_BODY,
        phase: Phase::Normal,
        construct: vec![],
        created: vec![],
        helper: false,
    };
    let template = |name: &str, kind: &str| ThingTemplate {
        name: name.into(),
        armor_sets: vec![crate::armor::SetSpec {
            armor: Some(Default::default()),
            ..Default::default()
        }],
        kind_of: vec![kind.into()],
        modules: vec![body()],
        ..Default::default()
    };
    let registry = crate::players::Registry {
        relationships: Default::default(),
        local: None,
        challenge: false,
        single_player: false,
        max_beacons: 0,
        players: vec![crate::players::Player {
            id: 1,
            name: "ai".into(),
            key: "ai".into(),
            display_name: None,
            faction: String::new(),
            side: String::new(),
            base_side: String::new(),
            beacon: None,
            playable: true,
            kind: crate::players::Kind::Computer,
            skirmish: true,
            difficulty: Default::default(),
            start_index: Some(0),
            default_team: 0,
        }],
        teams: vec![crate::players::Team {
            name: "teamai".into(),
            owner: 1,
            singleton: true,
            attitude: 0,
        }],
    };
    let scenario = Scenario {
        schema_version: 2,
        rules: RULES.into(),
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
    )
    .unwrap();
    let geometry = crate::partition::Geometry {
        shape: crate::partition::Shape::Sphere,
        small: true,
        major: 1.0,
        minor: 1.0,
    };
    let spec = c::Spec {
        sciences: vec![],
        geometry,
        height: 2.0,
        cost: 100,
        seconds: 1.0,
        energy: 0,
        energy_bonus: 0,
        allowed: vec!["builder".into()],
        prerequisites: vec![],
        buildable: 0,
        maximum: 0,
        link: None,
        exit_width: 0.0,
        bib_width: 0.0,
        refund: 0,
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
                    radar_disabled: false,
                    sabotaged_until: 0,
                    cash_bounty: 0.0,
                },
            )]
            .into(),
            sites: BTreeMap::new(),
            tasks: BTreeMap::new(),
            pending: Default::default(),
        },
    });
    w.terrain = Some(Arc::new(
        crate::terrain::Terrain::new(16, 16, 0, vec![0; 256], vec![0; 32], vec![[15, 15]], 0)
            .unwrap(),
    ));
    let movement = MoveSpec {
        locomotor: crate::locomotor::Definition {
            climber: false,
            wheels: None,
            treads: false,
            tread_pivot: None,
            speed: 1.0,
            damaged_speed: 1.0,
            turn_rate: 1.0,
            damaged_turn_rate: 1.0,
            acceleration: 1.0,
            damaged_acceleration: 1.0,
            braking: 1.0,
            wander_width: 0.0,
            wander_length: 0.0,
            wander_about_point_radius: 0.0,
            downhill_only: false,
            allow_airborne_motive: false,
            stick_to_ground: true,
            airborne_friction: false,
            extra_2d_friction: 0.0,
            air: None,
            thrust: None,
            ground_hover: None,
            sway: Default::default(),
            works_when_dead: false,
            slide_into_place: 0.0,
            airborne_targeting_height: crate::locomotor::never_airborne(),
        },
        close_enough: 1.0,
        close_enough_3d: false,
        crusher: false,
        crusher_level: 0,
        group_priority: 0,
        surfaces: 1,
        alternates: Vec::new(),
        bounding_radius: 1.0,
        infantry: false,
        line_of_sight: false,
        taxi: None,
        upgraded: None,
        panic: None,
        freefall: None,
        wander: None,
        supersonic: None,
        sluggish: None,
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
                grant_stealth: 0,
                spawn_rally: false,
                exit_only: false,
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
        name: String::new(),
        health: 100,
        unsellable: false,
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
            base_defense_extra_distance: 0.0,
        },
        players: vec![Player {
            player: 1,
            build_list: vec![entry(10), entry(20)],
            structure_timer: 2,
            build_delay: 0,
            ready: false,
            team_delay: 0,
            team_seconds: None,
            supply_attack_check: 0,
            team_timer: 2,
            team_ready: false,
            build_queue: vec![],
            ready_queue: vec![],
            base_center: [50.0; 2],
            base_radius: 0.0,
            enemy: None,
            frame_to_check_enemy: 0,
            warehouse: None,
            frame_last_building_built: 0,
            gatherers: 1,
            base_defense: None,
            defenses: Default::default(),
            repair: Default::default(),
            mission: false,
        }],
        angles: vec![0.0; 2].into(),
    }));
    w.set_can_build(1, Some(false), None);
    w
}

#[test]
fn enemy_acquisition_skips_allied_players() {
    use crate::players::{Kind, Relationship, Team};
    let mut w = world();
    let registry = Arc::make_mut(w.players.as_mut().unwrap());
    for id in [2, 3] {
        let mut player = registry.players[0].clone();
        player.id = id;
        player.name = format!("p{id}");
        player.key = player.name.clone();
        player.kind = Kind::Human;
        player.default_team = registry.teams.len();
        registry.teams.push(Team {
            name: format!("team{}", player.name),
            owner: id,
            singleton: true,
            attitude: 0,
        });
        registry.players.push(player);
    }
    registry.relationships.insert(
        1,
        [(2, Relationship::Allies), (3, Relationship::Enemies)].into(),
    );
    registry.validate().unwrap();
    for (player, position) in [(2, [60.0, 50.0, 0.0]), (3, [100.0, 100.0, 0.0])] {
        w.new_object(&ObjectSetup {
            id: None,
            player,
            unit: "factory".into(),
            position,
            angle: 0.0,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        })
        .unwrap();
    }
    w.ai_acquire_enemy(0);
    assert_eq!(w.ai_ref(0).enemy, Some(3));
    // Player relationships are directed: the enemy's opinion does not decide
    // which player this AI may attack. Unlisted players are neutral.
    Arc::make_mut(w.players.as_mut().unwrap())
        .relationships
        .get_mut(&1)
        .unwrap()
        .remove(&3);
    w.ai(0).enemy = None;
    w.ai_acquire_enemy(0);
    assert_eq!(w.ai_ref(0).enemy, None);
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
    w.set_can_build(1, None, Some(false));
    w.ai_queue_dozer(0); // temporary economy override buys the first builder
    w.kill_object(10);
    w.destroy(10).unwrap();
    assert_eq!(w.money(1), 1000); // producer removal refunded it
    w.ai_update_economy(0);
    assert_eq!(w.ai_ref(0).build_queue[0].factory, Some(10));
    w.set_can_build(1, None, Some(true));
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

fn authored_world(min: i32, max: i32, timeout: i32) -> World {
    let mut w = world();
    Arc::make_mut(w.players.as_mut().unwrap())
        .teams
        .push(crate::players::Team {
            name: "authored".into(),
            owner: 1,
            singleton: false,
            attitude: 0,
        });
    let specs = vec![
        crate::teams::Spec {
            prototype: 0,
            ..Default::default()
        },
        crate::teams::Spec {
            prototype: 1,
            units: vec![crate::teams::Unit {
                name: "builder".into(),
                min,
                max,
            }],
            priority: 100,
            max_instances: 1,
            idle_frames: timeout,
            condition: "allow".into(),
            on_create: "created".into(),
            ..Default::default()
        },
    ];
    w.enable_team_production(
        specs,
        crate::teams::Rules {
            seconds: 10.0,
            poor_rate: 1.0,
            wealthy_rate: 1.0,
            resources_to_build: 1.0,
            max_recruit_distance: 10.0,
            attack_priority_distance: 100.0,
        },
    )
    .unwrap();
    let script = |name: &str, actions: Vec<crate::scripts::Action>| crate::scripts::Script {
        name: name.into(),
        active: true,
        one_shot: false,
        easy: false,
        normal: true,
        hard: false,
        subroutine: true,
        delay_seconds: 0,
        conditions: vec![vec![crate::scripts::Condition::True]],
        actions,
        false_actions: vec![],
        frame_to_evaluate: 0,
    };
    w.enable_scripts(vec![crate::scripts::List {
        player: 1,
        difficulty: crate::scripts::Difficulty::Normal,
        scripts: vec![
            script("allow", vec![]),
            script(
                "created",
                vec![crate::scripts::Action::SetFlag {
                    flag: "created".into(),
                    value: true,
                }],
            ),
        ],
        groups: vec![],
    }])
    .unwrap();
    w
}
fn finish_builder(w: &mut World, factory: u32) -> u32 {
    w.production
        .as_mut()
        .unwrap()
        .queues
        .get_mut(&factory)
        .unwrap()
        .entries
        .remove(0);
    let id = w.new_object(&setup_builder()).unwrap();
    w.ai_unit_produced(factory, id);
    id
}
#[test]
fn authored_team_counts_optional_work_activation_and_callback_phase() {
    let mut w = authored_world(2, 3, 10);
    w.build_authored_team(1, false, None);
    let instance = w.ai_ref(0).build_queue[0].instance.unwrap();
    assert_eq!(
        w.ai_ref(0)
            .build_queue
            .iter()
            .map(|o| (o.required, o.needed))
            .collect::<Vec<_>>(),
        [(true, 2), (false, 1)]
    );
    w.pump_team_orders(0);
    assert_eq!(w.money(1), 800); // two independent work orders use two factories
    let first = finish_builder(&mut w, 10);
    assert_eq!(w.object(first).unwrap().team, Some(1));
    assert_eq!(w.team_active(first), Some(false));
    w.pump_team_orders(0);
    w.tick = 11;
    // The required order's second unit is now in flight, so minimum counts it.
    w.check_authored_teams(0);
    assert!(w.ai_ref(0).ready_queue.is_empty());
    finish_builder(&mut w, 10);
    finish_builder(&mut w, 20);
    w.check_authored_teams(0);
    assert!(w.ai_ref(0).build_queue.is_empty());
    assert_eq!(w.team_active(first), Some(false));
    w.check_authored_teams(0);
    assert_eq!(w.team_active(first), Some(true));
    assert!(!*w.scripts.as_mut().unwrap().flag("created"));
    w.update_scripts();
    assert!(*w.scripts.as_mut().unwrap().flag("created"));
    assert!(!w.teams.as_ref().unwrap().instances[instance as usize].created);
}
#[test]
fn authored_timeout_disbands_to_default_without_cancelling_inflight_production() {
    let mut w = authored_world(3, 3, 10);
    w.build_authored_team(1, false, None);
    w.pump_team_orders(0);
    let first = finish_builder(&mut w, 10);
    w.tick = 11;
    w.pump_team_orders(0); // second required unit in flight, still short of three
    let money = w.money(1);
    w.check_authored_teams(0);
    assert!(w.ai_ref(0).build_queue.is_empty());
    assert_eq!(w.object(first).unwrap().team, Some(0));
    assert_eq!(
        w.money(1),
        money,
        "disband does not refund a factory's queue"
    );
    let orphan = finish_builder(&mut w, 10);
    assert_eq!(w.object(orphan).unwrap().team, Some(0));
    assert_eq!(w.team_active(orphan), Some(true));
}
#[test]
fn production_conditions_use_the_owners_difficulty_and_cache_rejection() {
    use crate::scripts::Difficulty::{Easy, Hard, Normal};
    for difficulty in [Easy, Normal, Hard] {
        for allowed in [Easy, Normal, Hard] {
            let mut w = authored_world(1, 1, 100);
            Arc::make_mut(w.players.as_mut().unwrap()).players[0].difficulty = difficulty;
            let script = &mut w.scripts.as_mut().unwrap().lists[0].scripts[0];
            script.active = false;
            script.easy = allowed == Easy;
            script.normal = allowed == Normal;
            script.hard = allowed == Hard;
            assert_eq!(w.evaluate_team_production(1, 1), difficulty == allowed);
            // Rejected conditions stay disabled even if the ordinary script changes.
            let script = &mut w.scripts.as_mut().unwrap().lists[0].scripts[0];
            script.easy = true;
            script.normal = true;
            script.hard = true;
            assert_eq!(w.evaluate_team_production(1, 1), difficulty == allowed);
        }
    }
}

#[test]
fn authored_selection_limits_condition_copy_and_empty_instance_cleanup() {
    let mut w = authored_world(1, 1, 100);
    w.scripts.as_mut().unwrap().lists[0].scripts[0].active = false;
    w.scripts.as_mut().unwrap().lists[0].scripts[0].delay_seconds = 2;
    assert!(
        w.select_authored_team(0),
        "production conditions ignore ordinary active state"
    );
    assert!(
        !w.select_authored_team(0),
        "instance limit and existing build suppress selection"
    );
    let copy = &w.teams.as_ref().unwrap().conditions[1]
        .script
        .as_ref()
        .unwrap();
    assert_eq!(copy.frame_to_evaluate, 60);
    w.pump_team_orders(0);
    let id = finish_builder(&mut w, 10);
    w.check_authored_teams(0);
    w.check_authored_teams(0);
    w.update_scripts();
    w.destroy(id).unwrap();
    w.update_scripts();
    assert!(w.teams.as_ref().unwrap().instances.last().unwrap().removed);
    w.tick = 61;
    assert!(w.select_authored_team(0));
    let mut cloned = w.clone();
    assert_eq!(w.checksum(), cloned.checksum());
    cloned
        .teams
        .as_mut()
        .unwrap()
        .instances
        .last_mut()
        .unwrap()
        .active = true;
    assert_ne!(w.checksum(), cloned.checksum());
}

#[test]
fn scripted_teams_reject_disabled_missing_factories_but_can_wait_for_money() {
    let mut w = authored_world(1, 1, 100);
    let p = w.ai_ref(0).player;
    w.set_can_build(p, None, Some(false));
    w.build_authored_team(1, true, None);
    w.build_authored_team(999, true, None);
    assert!(w.ai_ref(0).build_queue.is_empty());
    w.set_can_build(p, None, Some(true));
    w.construction
        .as_mut()
        .unwrap()
        .report
        .players
        .get_mut(&1)
        .unwrap()
        .money = 0;
    assert!(!w.select_authored_team(0));
    w.build_authored_team(1, true, None);
    assert_eq!(
        w.ai_ref(0).build_queue.len(),
        1,
        "explicit script requests wait for cash"
    );
    w.pump_team_orders(0);
    assert!(w.ai_ref(0).build_queue[0].factory.is_none());
    assert_eq!(w.money(1), 0);
    let mut missing = authored_world(1, 1, 100);
    Arc::make_mut(&mut missing.construction.as_mut().unwrap().specs)[0]
        .allowed
        .clear();
    missing.build_authored_team(1, true, None);
    assert!(missing.ai_ref(0).build_queue.is_empty());
}
#[test]
fn recruitment_preserves_default_team_distance_override_and_held_exclusion() {
    let mut w = authored_world(1, 1, 100);
    let mut setup = setup_builder();
    setup.position = [1000.0, 1000.0, 0.0];
    let existing = w.new_object(&setup).unwrap();
    let index = w.index(existing).unwrap();
    w.objects[index].as_mut().unwrap().held = true;
    w.build_authored_team(1, false, None);
    w.recruit_for_order(0, 0);
    assert!(!w.ai_ref(0).build_queue[0].completed);
    w.objects[index].as_mut().unwrap().held = false;
    w.recruit_for_order(0, 0);
    assert!(w.ai_ref(0).build_queue[0].completed);
    assert_eq!(w.object(existing).unwrap().team, Some(1));
    assert_eq!(
        w.money(1),
        1000,
        "recruiting spends nothing despite distance beyond MaxRecruitRadius"
    );
}
#[test]
fn construction_status_blocks_free_spawn_before_any_exit_side_effect() {
    let mut w = world();
    w.objects[0]
        .as_mut()
        .unwrap()
        .modules
        .push(ModuleData::OneShotSpawn {
            tag: "spawn".into(),
            unit: "builder".into(),
        });
    w.construction.as_mut().unwrap().report.sites.insert(
        10,
        c::Site {
            producer: 20,
            builder: 20,
            percent: 0.0,
            under_construction: true,
            awaiting: true,
            active: false,
            partial: false,
            complete_frame: None,
        },
    );
    w.tick = 1;
    let before = w.boundaries.len();
    w.update_one_shot_spawn(0, 1);
    assert_eq!(w.boundaries.len(), before);
    w.construction
        .as_mut()
        .unwrap()
        .report
        .sites
        .get_mut(&10)
        .unwrap()
        .under_construction = false;
    w.tick = 16;
    w.update_one_shot_spawn(0, 1);
    assert_eq!(
        w.boundaries.last().unwrap().note,
        "spawn: only the supply center exit is ported"
    );
}

#[test]
fn production_actions_run_twice_with_player_context_only_on_instance_call() {
    let mut w = authored_world(1, 1, 100);
    w.teams.as_mut().unwrap().specs[1].execute_actions = true;
    w.scripts.as_mut().unwrap().lists[0].scripts[0].actions = vec![
        crate::scripts::Action::AddCounter {
            counter: "calls".into(),
            value: 1,
        },
        crate::scripts::Action::GiveMoney {
            player: "<This Player>".into(),
            amount: 50,
        },
    ];
    w.build_authored_team(1, false, None);
    assert_eq!(w.scripts.as_mut().unwrap().counter("calls").value, 2);
    assert_eq!(w.money(1), 1050);
    assert_eq!(w.scripts.as_ref().unwrap().calling_team, None);
}

#[test]
fn highest_priority_is_selected_before_lower_priority_and_caps_block_duplicates() {
    let mut w = authored_world(1, 1, 100);
    Arc::make_mut(w.players.as_mut().unwrap())
        .teams
        .push(crate::players::Team {
            name: "higher".into(),
            owner: 1,
            singleton: false,
            attitude: 0,
        });
    let mut spec = w.teams.as_ref().unwrap().specs[1].clone();
    spec.prototype = 2;
    spec.priority = 200;
    let system = w.teams.as_mut().unwrap();
    system.specs.push(spec);
    system.conditions.push(Default::default());
    system.instances.push(crate::teams::Instance {
        prototype: 2,
        active: false,
        created: false,
        removed: true,
        generic: [true; 16],
        waypoint: None,
        common_target: None,
        hooks: Default::default(),
        entered_or_exited: false,
        recruitable: None,
        relations: Default::default(),
        player_relations: Default::default(),
        state: String::new(),
    });
    assert!(w.select_authored_team(0));
    let id = w.ai_ref(0).build_queue[0].instance.unwrap();
    assert_eq!(
        w.teams.as_ref().unwrap().instances[id as usize].prototype,
        2
    );
    assert!(w.select_authored_team(0));
    let id = w.ai_ref(0).build_queue[1].instance.unwrap();
    assert_eq!(
        w.teams.as_ref().unwrap().instances[id as usize].prototype,
        1
    );
    assert!(!w.select_authored_team(0));
}
#[test]
fn unsupported_product_cannot_silently_drop_out_of_the_required_composition() {
    let mut w = authored_world(1, 1, 100);
    w.teams.as_mut().unwrap().specs[1]
        .unavailable_products
        .push(("unported".into(), "unsupported locomotor".into()));
    assert!(!w.select_authored_team(0));
    w.build_authored_team(1, true, None);
    assert!(w.ai_ref(0).build_queue.is_empty());
    assert_eq!(w.money(1), 1000);
    assert!(
        w.boundaries
            .iter()
            .any(|b| b.note.contains("unsupported movement"))
    );
}

#[test]
fn timeout_keeps_the_required_minimum_when_optional_units_cannot_be_afforded() {
    let mut w = authored_world(1, 2, 10);
    w.construction
        .as_mut()
        .unwrap()
        .report
        .players
        .get_mut(&1)
        .unwrap()
        .money = 100;
    w.build_authored_team(1, true, None);
    w.pump_team_orders(0);
    assert_eq!(w.money(1), 0);
    let id = finish_builder(&mut w, 10);
    assert!(!w.ai_ref(0).build_queue[1].completed);
    assert!(w.ai_ref(0).build_queue[1].factory.is_none());
    w.tick = 11;
    w.check_authored_teams(0);
    assert!(w.ai_ref(0).build_queue.is_empty());
    w.check_authored_teams(0);
    assert_eq!(w.team_active(id), Some(true));
    assert_eq!(w.object(id).unwrap().team, Some(1));
    assert_eq!(w.money(1), 0);
}
#[test]
fn auto_reinforce_trains_one_unit_that_joins_the_active_team() {
    let mut w = authored_world(1, 2, 100);
    w.teams.as_mut().unwrap().specs[1].reinforce = true;
    w.build_authored_team(1, false, None);
    let instance = w.ai_ref(0).build_queue[0].instance.unwrap();
    w.pump_team_orders(0);
    let first = finish_builder(&mut w, 10);
    let lost = finish_builder(&mut w, 20);
    w.check_authored_teams(0);
    w.check_authored_teams(0);
    assert_eq!(w.team_active(first), Some(true));
    w.destroy(lost).unwrap();
    assert!(
        w.select_authored_team(0),
        "a short team outranks no candidates"
    );
    let order = &w.ai_ref(0).build_queue[0];
    assert!(order.reinforcement && order.factory.is_some() && order.needed == 1);
    assert!(
        !w.select_authored_team(0),
        "a queued reinforcement keeps the prototype busy"
    );
    let factory = w.ai_ref(0).build_queue[0].factory.unwrap();
    let new = finish_builder(&mut w, factory);
    assert_eq!(w.object(new).unwrap().team_instance, Some(instance));
    w.check_authored_teams(0);
    assert!(w.ai_ref(0).ready_queue[0].reinforcement_id == Some(new));
    w.check_authored_teams(0);
    assert!(w.ai_ref(0).ready_queue.is_empty());
    assert_eq!(w.team_active(new), Some(true));
}

/// Source-derived AIPlayer::repairStructure (damaged structures only, once each, at
/// most two), updateBridgeRepair's once-a-second dozer request and onUnitProduced
/// handing the trained dozer to the repair instead of base building.
#[test]
fn repair_queue_takes_damaged_structures_and_the_next_dozer() {
    let mut w = world();
    let damage = |w: &mut World, id| {
        let i = w.index(id).unwrap();
        w.objects[i].as_mut().unwrap().actor.health = 40.0;
    };
    w.ai_repair_structure(1, 10);
    assert!(w.ai_ref(0).repair.queue.is_empty(), "pristine");
    damage(&mut w, 10);
    damage(&mut w, 20);
    w.ai_repair_structure(1, 10);
    w.ai_repair_structure(1, 10);
    w.ai_repair_structure(1, 20);
    assert_eq!(w.ai_ref(0).repair.queue, vec![10, 20]);
    // No dozer: one is requested, and the next update waits for it.
    w.ai_update_repair(0);
    assert!(w.ai_ref(0).repair.queued);
    let dozer = w
        .new_object(&ObjectSetup {
            id: None,
            player: 1,
            unit: "builder".into(),
            position: [60.0, 60.0, 0.0],
            angle: 0.0,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        })
        .unwrap();
    w.ai(0).structure_timer = 9;
    w.ai_unit_produced(10, dozer);
    let repair = &w.ai_ref(0).repair;
    assert_eq!((repair.dozer, repair.queued), (Some(dozer), false));
    assert_eq!(w.ai_ref(0).structure_timer, 9);
    // A deleted structure leaves the queue on the next second's check.
    w.destroy(10).unwrap();
    for _ in 0..LOGICFRAMES_PER_SECOND {
        w.ai_update_repair(0);
    }
    assert_eq!(w.ai_ref(0).repair.queue, vec![20]);
}

/// Source-derived AIPlayer (mission computer player) paths: newMap prepends the
/// player's producers as unrebuildable entries and only gives the map's own entries
/// their extra rebuild; doBaseBuilding has no three second cap; doTeamBuilding waits
/// five seconds; buildSpecificAIBuilding and getAiEnemy do nothing; and
/// processBaseBuilding hands the first buildable missing entry to a dozer.
#[test]
fn mission_ai_prepends_factories_and_skips_the_skirmish_hooks() {
    let mut w = world();
    let map_entry = |at: f32| Entry {
        template: "factory".into(),
        location: [at, at, 0.0],
        angle: 0.0,
        rebuilds: 1,
        initially_built: false,
        automatic: false,
        priority: false,
        object: None,
        timestamp: 0,
        under_construction: false,
        gatherers: None,
        current_gatherers: 0,
        name: String::new(),
        health: 100,
        unsellable: false,
    };
    w.ai(0).mission = true;
    w.ai(0).build_list = vec![map_entry(90.0), map_entry(120.0)];
    w.ai_mission_new_map(0, &[true, false]).unwrap();
    let list = &w.ai_ref(0).build_list;
    let summary: Vec<_> = list.iter().map(|e| (e.object, e.rebuilds)).collect();
    assert_eq!(
        summary,
        vec![(Some(10), 0), (Some(20), 0), (None, 2), (None, 2)]
    );

    let p = w.ai_ref(0).player;
    w.set_can_build(p, Some(true), None);
    w.ai(0).structure_timer = 500;
    w.ai(0).build_delay = 5;
    w.ai_do_base_building(0);
    assert_eq!(w.ai_ref(0).structure_timer, 499, "no 3 second cap");

    w.ai_build_specific(1, "factory");
    assert!(w.ai_ref(0).build_list.iter().all(|e| !e.priority));
    w.ai(0).enemy = Some(2);
    assert_eq!(w.ai_get_enemy(0), None);

    w.ai(0).team_delay = 0;
    w.ai_update_economy(0);
    assert_eq!(w.ai_ref(0).team_delay, 150);

    // A destroyed entry waits out RebuildDelayTimeSeconds; without a dozer nothing
    // starts, and the pass moves on to the next entry.
    w.ai(0).build_list[2].object = Some(999);
    w.tick = 40;
    w.ai_mission_process_base_building(0);
    let list = &w.ai_ref(0).build_list;
    assert_eq!(
        (list[2].object, list[2].timestamp, list[2].rebuilds),
        (None, 41, 2)
    );
    assert_eq!((list[3].object, list[3].timestamp), (None, 0));
}
