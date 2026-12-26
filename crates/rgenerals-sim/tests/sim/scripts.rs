use rgenerals_sim::{
    RULES,
    objects::{AimInputs, Scenario, Setup, ThingTemplate, World},
    players::{Kind, Player, Registry, Team},
    scripts::{Action, Comparison, Condition, Difficulty, Engine, List, Script},
};

fn script(name: &str, conditions: Vec<Condition>, actions: Vec<Action>) -> Script {
    Script {
        name: name.into(),
        active: true,
        one_shot: false,
        easy: true,
        normal: true,
        hard: true,
        subroutine: false,
        delay_seconds: 0,
        conditions: vec![conditions],
        actions,
        false_actions: vec![],
        frame_to_evaluate: 0,
    }
}
fn world() -> World {
    world_on(None)
}
/// The synthetic world, on a flat 120 x 120 cell map when `terrain` is given.
fn world_on(terrain: Option<std::sync::Arc<rgenerals_sim::terrain::Terrain>>) -> World {
    let player = |id, name: &str, default_team| Player {
        id,
        name: name.into(),
        key: name.into(),
        display_name: None,
        faction: String::new(),
        side: String::new(),
        base_side: String::new(),
        beacon: None,
        playable: true,
        kind: Kind::Computer,
        skirmish: false,
        difficulty: Default::default(),
        start_index: Some(0),
        default_team,
    };
    let team = |name: &str, owner| Team {
        name: name.into(),
        owner,
        singleton: true,
        attitude: 0,
    };
    let s = Scenario {
        schema_version: 2,
        rules: RULES.into(),
        seed: 7,
        tick_limit: 10,
        objects: vec![Setup {
            id: Some(1),
            player: 1,
            unit: "Rock".into(),
            position: [0.0; 3],
            angle: 0.0,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        }],
        players: Some(Registry {
            relationships: Default::default(),
            local: None,
            challenge: false,
            single_player: false,
            max_beacons: 0,
            players: vec![player(1000, "", 0), player(1, "player0", 1)],
            teams: vec![team("team", 1000), team("teamplayer0", 1)],
        }),
        terrain: terrain
            .as_ref()
            .map(|_| rgenerals_sim::objects::TerrainSetup {
                map: "synthetic.map".into(),
                active_boundary: 0,
            }),
        ..Default::default()
    };
    let rock = ThingTemplate {
        name: "Rock".into(),
        modules: vec![rgenerals_sim::objects::ModuleSpec {
            data: rgenerals_sim::objects::ModuleData::ActiveBody {
                tag: "body".into(),
                max_health: 100.0,
                initial_health: 100.0,
                hive: vec![],
                swallow: vec![],
                subdual: None,
                life: Default::default(),
            },
            interfaces: rgenerals_sim::objects::MODULEINTERFACE_BODY,
            phase: rgenerals_sim::scheduler::Phase::Normal,
            construct: vec![],
            created: vec![],
            helper: false,
        }],
        ..Default::default()
    };
    World::with_terrain(&s, vec![rock].into(), terrain).unwrap()
}
fn counter(e: &Engine, name: &str) -> i32 {
    e.counters
        .iter()
        .find(|c| c.name == name)
        .map_or(0, |c| c.value)
}
fn flag(e: &Engine, name: &str) -> bool {
    e.flags.iter().any(|f| f.0 == name && f.1)
}

/// Source-derived ScriptActions target lookup and integer millisecond conversion;
/// synthetic local integration keeps request order, tick and waypoint topology on save.
#[test]
fn camera_requests_resolve_targets_keep_order_and_survive_save() {
    use rgenerals_sim::{scripts::CameraRequest, triggers::Waypoint};
    let mut w = world();
    w.name_object(1, "target");
    let waypoint = |name: &str, position, links| Waypoint {
        name: name.into(),
        position,
        links,
        labels: Default::default(),
    };
    w.enable_waypoints(vec![
        waypoint("start", [100.0, 200.0], vec![1]),
        waypoint("end", [300.0, 400.0], vec![]),
        waypoint("start", [900.0, 900.0], vec![]),
    ]);
    let mut s = script(
        "camera",
        vec![Condition::True],
        vec![
            Action::SetupCamera {
                waypoint: "start".into(),
                look_toward: "missing".into(),
                zoom: 1.0,
                pitch: 1.0,
            },
            Action::MoveCameraAlongPath {
                waypoint: "missing".into(),
                seconds: 1.0,
                stutter: 0.0,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            Action::MoveCameraAlongPath {
                waypoint: "start".into(),
                seconds: 0.1009,
                stutter: 0.0669,
                ease_in: 0.02,
                ease_out: 0.03,
            },
            Action::SetupCamera {
                waypoint: "start".into(),
                look_toward: "end".into(),
                zoom: 0.5,
                pitch: 0.7,
            },
            Action::CameraLookTowardObject {
                unit: "missing".into(),
                seconds: 1.0,
                hold: 0.0,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            Action::CameraLookTowardObject {
                unit: "target".into(),
                seconds: 0.1009,
                hold: 0.0669,
                ease_in: 0.02,
                ease_out: 0.03,
            },
            Action::Camera {
                request: CameraRequest::FreezeAngle,
            },
            Action::CameraLock {
                unit: "missing".into(),
                snap: true,
                tether: None,
            },
            Action::CameraLock {
                unit: "target".into(),
                snap: false,
                tether: None,
            },
            Action::Camera {
                request: CameraRequest::Unlock,
            },
            Action::CameraLock {
                unit: "target".into(),
                snap: true,
                tether: Some(2.5),
            },
            Action::CameraShakerAt {
                waypoint: "missing".into(),
                amplitude: 1.0,
                seconds: 1.0,
                radius: 1.0,
            },
            Action::CameraShakerAt {
                waypoint: "end".into(),
                amplitude: 2.0,
                seconds: 3.0,
                radius: 400.0,
            },
            Action::CameraMotionBlurJump {
                waypoint: "missing".into(),
                saturate: false,
            },
            Action::CameraMotionBlurJump {
                waypoint: "end".into(),
                saturate: true,
            },
        ],
    );
    s.one_shot = true;
    w.enable_scripts(vec![List {
        player: 1,
        difficulty: Difficulty::Normal,
        scripts: vec![s],
        groups: vec![],
    }])
    .unwrap();
    w.step(|_| {});
    assert_eq!(
        w.script_engine().unwrap().camera,
        vec![
            (
                0,
                CameraRequest::MoveAlongPath {
                    first: 0,
                    milliseconds: 100.0,
                    shutter: 66.0,
                    ease_in: 20.0,
                    ease_out: 30.0
                }
            ),
            (
                0,
                CameraRequest::Setup {
                    destination: [100.0, 200.0, 0.0],
                    look_toward: [300.0, 400.0, 0.0],
                    zoom: 0.5,
                    pitch: 0.7
                }
            ),
            (
                0,
                CameraRequest::RotateTowardObject {
                    object: 1,
                    milliseconds: 100.0,
                    hold: 66.0,
                    ease_in: 20.0,
                    ease_out: 30.0
                }
            ),
            (0, CameraRequest::FreezeAngle),
            (
                0,
                CameraRequest::Lock {
                    object: 1,
                    snap: false,
                    tether: None
                }
            ),
            (0, CameraRequest::Unlock),
            (
                0,
                CameraRequest::Lock {
                    object: 1,
                    snap: true,
                    tether: Some(2.5)
                }
            ),
            (
                0,
                CameraRequest::Shaker {
                    at: [300.0, 400.0, 0.0],
                    radius: 400.0,
                    seconds: 3.0,
                    degrees: 2.0
                }
            ),
            (
                0,
                CameraRequest::MotionBlur {
                    zoom_in: true,
                    saturate: true,
                    jump: Some([300.0, 400.0, 0.0])
                }
            ),
        ]
    );
    let mut restored = w.restore(&w.save()).unwrap();
    let waypoints = |world: &World| {
        world
            .waypoints()
            .iter()
            .map(|w| {
                (
                    w.name.clone(),
                    w.position,
                    w.labels.clone(),
                    w.links.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(waypoints(&restored), waypoints(&w));
    assert_eq!(
        restored.script_engine().unwrap().camera,
        w.script_engine().unwrap().camera
    );
    for _ in 0..3 {
        w.step(|_| {});
        restored.step(|_| {});
        assert_eq!(w.checksum(), restored.checksum());
    }
    assert_eq!(restored.script_engine().unwrap().camera.len(), 9);
}

#[test]
fn script_engine_runs_timers_counters_flags_subroutines_and_reports_unported() {
    let name = |s: &str| s.to_string();
    let mut timer = script(
        "timer",
        vec![Condition::True],
        vec![Action::SetTimer {
            counter: name("t"),
            frames: 3,
        }],
    );
    timer.one_shot = true;
    let expire = script(
        "expire",
        vec![Condition::TimerExpired { counter: name("t") }],
        vec![Action::AddCounter {
            counter: name("c"),
            value: 1,
        }],
    );
    let mut disabler = script(
        "disabler",
        vec![Condition::Counter {
            counter: name("c"),
            comparison: Comparison::GreaterEqual,
            value: 1,
        }],
        vec![Action::Disable {
            name: name("expire"),
        }],
    );
    disabler.one_shot = true;
    let mut flagger = script(
        "flagger",
        vec![Condition::Flag {
            flag: name("f"),
            value: false,
        }],
        vec![Action::SetFlag {
            flag: name("f"),
            value: true,
        }],
    );
    flagger.false_actions = vec![Action::Call { name: name("sub") }];
    let mut sub = script(
        "sub",
        vec![Condition::True],
        vec![Action::AddCounter {
            counter: name("s"),
            value: 1,
        }],
    );
    sub.subroutine = true;
    let unported = script(
        "unported",
        vec![Condition::Unported {
            name: name("NAMED_INSIDE_AREA"),
        }],
        vec![Action::SetFlag {
            flag: name("u"),
            value: true,
        }],
    );
    let mut hard = script(
        "hard",
        vec![Condition::True],
        vec![Action::SetFlag {
            flag: name("h"),
            value: true,
        }],
    );
    hard.normal = false;
    let mut delayed = script(
        "delayed",
        vec![Condition::True],
        vec![Action::AddCounter {
            counter: name("d"),
            value: 1,
        }],
    );
    delayed.delay_seconds = 1;

    let mut w = world();
    w.enable_scripts(vec![List {
        player: 1,
        difficulty: Difficulty::Normal,
        scripts: vec![
            timer, expire, disabler, flagger, sub, unported, hard, delayed,
        ],
        groups: vec![],
    }])
    .unwrap();
    let first = w.script_engine().unwrap().lists[0].scripts[7].frame_to_evaluate;
    assert!(first <= 60);
    for _ in 0..6 {
        w.step(|_| {});
    }
    let e = w.script_engine().unwrap();
    // The timer counts down 3, 2, 1, 0 and expires on frame 3; the disabler then
    // stops the counting script after its one increment.
    assert_eq!(counter(e, "t"), -1);
    assert_eq!(counter(e, "c"), 1);
    assert!(!e.lists[0].scripts[0].active && !e.lists[0].scripts[1].active);
    // Frame 0 sets the flag; frames 1..=5 run the false branch's subroutine.
    assert!(flag(e, "f"));
    assert_eq!(counter(e, "s"), 5);
    assert!(!flag(e, "u") && !flag(e, "h"));
    assert_eq!(
        e.unported,
        vec![("condition NAMED_INSIDE_AREA".to_string(), 0)]
    );
    assert_eq!(counter(e, "d"), i32::from(first <= 5));
}

#[test]
fn named_damage_kill_delete_distinguish_destroyed_and_never_existing_names() {
    for action in [
        Action::NamedDamage {
            unit: "rock".into(),
            amount: 100,
        },
        Action::NamedKill {
            unit: "rock".into(),
        },
        Action::NamedDelete {
            unit: "rock".into(),
        },
    ] {
        let mut w = world();
        w.name_object(1, "rock");
        let mut act = script("act", vec![Condition::True], vec![action]);
        act.one_shot = true;
        let destroyed = |name: &str| {
            script(
                name,
                vec![Condition::NamedDestroyed { unit: name.into() }],
                vec![Action::SetFlag {
                    flag: name.into(),
                    value: true,
                }],
            )
        };
        let alive = script(
            "alive",
            vec![Condition::NamedNotDestroyed {
                unit: "rock".into(),
            }],
            vec![Action::SetFlag {
                flag: "alive".into(),
                value: true,
            }],
        );
        w.enable_scripts(vec![List {
            player: 1,
            difficulty: Difficulty::Normal,
            scripts: vec![alive, act, destroyed("rock"), destroyed("missing")],
            groups: vec![],
        }])
        .unwrap();
        w.step(|_| {});
        let mut restored = w.restore(&w.save()).unwrap();
        for _ in 0..3 {
            w.step(|_| {});
            restored.step(|_| {});
            assert_eq!(w.checksum(), restored.checksum());
        }
        let engine = w.script_engine().unwrap();
        assert!(flag(engine, "alive"));
        assert!(flag(engine, "rock"));
        assert!(!flag(engine, "missing"));
        assert!(engine.unported.is_empty());
    }
}

/// ScriptEngine::setFade/updateFades: CAMERA_FADE_ADD from 0 to 1 over two frames,
/// held one, then down over two (by thirds: the decrease divides by its frames plus
/// one); FADE_NONE after.
#[test]
fn camera_fade_rises_holds_and_falls() {
    use rgenerals_sim::scripts::{Fade, FadeKind};
    let mut fade = Fade::new(FadeKind::Add, 0.0, 1.0, [2, 1, 2]).unwrap();
    assert_eq!(fade.value, 0.0);
    let mut values = vec![];
    while fade.update() {
        values.push(fade.value);
    }
    assert_eq!(values, [0.5, 1.0, 1.0, 1.0 - 1.0 / 3.0, 1.0 - 2.0 / 3.0]);
    // Without increase frames the first update runs at once.
    let fade = Fade::new(FadeKind::Multiply, 0.2, 0.8, [0, 3, 0]).unwrap();
    assert_eq!(fade.value, 0.8);
    assert!(Fade::new(FadeKind::Multiply, 0.2, 0.8, [0, 0, 0]).is_none());
}

/// Source-derived ScriptActions infantry override, with local save integration:
/// the setting survives a restore, resets to the time-of-day default, and a new
/// engine starts without an override. It never needs a renderer.
#[test]
fn infantry_lighting_override_survives_save_and_resets() {
    use rgenerals_sim::scripts::Setting;
    let mut set = script(
        "set",
        vec![Condition::True],
        vec![
            Action::SetPresentation {
                setting: Setting::InfantryLighting { scale: Some(2.5) },
            },
            Action::SetTimer {
                counter: "reset".into(),
                frames: 2,
            },
        ],
    );
    set.one_shot = true;
    let mut reset = script(
        "reset",
        vec![Condition::TimerExpired {
            counter: "reset".into(),
        }],
        vec![Action::SetPresentation {
            setting: Setting::InfantryLighting { scale: None },
        }],
    );
    reset.one_shot = true;
    let mut w = world();
    w.enable_scripts(vec![List {
        player: 1,
        difficulty: Difficulty::Normal,
        scripts: vec![set, reset],
        groups: vec![],
    }])
    .unwrap();
    assert_eq!(w.script_engine().unwrap().presentation.infantry_light, None);
    w.step(|_| {});
    assert_eq!(
        w.script_engine().unwrap().presentation.infantry_light,
        Some(2.5)
    );
    let mut restored = w.restore(&w.save()).unwrap();
    assert_eq!(
        restored
            .script_engine()
            .unwrap()
            .presentation
            .infantry_light,
        Some(2.5)
    );
    for _ in 0..4 {
        w.step(|_| {});
        restored.step(|_| {});
        assert_eq!(
            w.script_engine().unwrap().presentation,
            restored.script_engine().unwrap().presentation
        );
    }
    assert_eq!(w.script_engine().unwrap().presentation.infantry_light, None);
    assert!(w.script_engine().unwrap().unported.is_empty());
    assert_eq!(Engine::default().presentation.infantry_light, None);
}

/// Source-derived doMilitaryCaption, doDisplayCountdownTimer/doDisplayCounter,
/// doHideCountdownTimer and doDisableCountdownTimerDisplay: the caption becomes a
/// client request on its frame, the named timers stay in counter-name order (a
/// std::map) with a re-display replacing its entry, and the display switch is kept.
#[test]
fn ui_actions_queue_captions_and_keep_named_timers() {
    use rgenerals_sim::scripts::{NamedTimer, UiRequest};
    let show = |counter: &str, text: &str, countdown| Action::ShowNamedTimer {
        counter: counter.into(),
        text: text.into(),
        countdown,
    };
    let mut act = script(
        "act",
        vec![Condition::True],
        vec![
            Action::Ui {
                request: UiRequest::Caption {
                    label: "SCRIPT:Caption".into(),
                    milliseconds: 5000,
                },
            },
            show("zulu", "SCRIPT:Zulu", true),
            show("alpha", "SCRIPT:Alpha", false),
            show("mike", "SCRIPT:Mike", true),
            show("alpha", "SCRIPT:Again", true),
            Action::HideNamedTimer {
                counter: "mike".into(),
            },
            Action::NamedTimerDisplay { on: false },
        ],
    );
    act.one_shot = true;
    let mut w = world();
    w.enable_scripts(vec![List {
        player: 1,
        difficulty: Difficulty::Normal,
        scripts: vec![act],
        groups: vec![],
    }])
    .unwrap();
    w.step(|_| {});
    w.step(|_| {});
    let engine = w.script_engine().unwrap();
    assert!(engine.unported.is_empty());
    assert_eq!(engine.ui.len(), 1);
    assert!(matches!(
        &engine.ui[0].1,
        UiRequest::Caption { label, milliseconds: 5000 } if label == "SCRIPT:Caption"
    ));
    let timer = |counter: &str, text: &str| NamedTimer {
        counter: counter.into(),
        text: text.into(),
        countdown: true,
    };
    assert_eq!(
        engine.named_timers,
        [timer("alpha", "SCRIPT:Again"), timer("zulu", "SCRIPT:Zulu")]
    );
    assert!(engine.named_timers_hidden);
}

/// Source-derived GameLogic::update: FREEZE_TIME returns after the scripts, so timers
/// and scripts keep running while the logic frame holds; world steps keep counting
/// for the client's camera.
#[test]
fn script_freeze_holds_the_logic_frame_until_unfrozen() {
    let mut w = world();
    let mut freeze = script(
        "freeze",
        vec![Condition::True],
        vec![
            Action::FreezeTime { frozen: true },
            Action::SetTimer {
                counter: "thaw".into(),
                frames: 3,
            },
        ],
    );
    freeze.one_shot = true;
    let mut thaw = script(
        "thaw",
        vec![Condition::TimerExpired {
            counter: "thaw".into(),
        }],
        vec![Action::FreezeTime { frozen: false }],
    );
    thaw.one_shot = true;
    w.enable_scripts(vec![List {
        player: 1,
        difficulty: Difficulty::Normal,
        scripts: vec![freeze, thaw],
        groups: vec![],
    }])
    .unwrap();
    let mut ticks = vec![];
    for _ in 0..7 {
        w.step(|_| {});
        ticks.push((w.tick(), w.steps()));
    }
    // Frozen from the first update; the timer runs out on the fourth update.
    assert_eq!(
        ticks,
        [(0, 1), (0, 2), (0, 3), (1, 4), (2, 5), (3, 6), (4, 7)]
    );
    let restored = w.restore(&w.save()).unwrap();
    assert_eq!((restored.tick(), restored.steps()), (4, 7));
}

/// Source-derived W3DView::isCameraMovementFinished with cameraModFreezeTime: the
/// frame holds while a scripted move runs and resumes once it ends; a later zoom
/// alone does not freeze, and CAMERA_MOVEMENT_FINISHED follows the movement.
#[test]
fn camera_freeze_holds_time_during_a_scripted_move() {
    use rgenerals_sim::{scripts::CameraRequest, triggers::Waypoint};
    let mut w = world();
    w.enable_waypoints(vec![Waypoint {
        name: "there".into(),
        position: [300.0, 400.0],
        links: vec![],
        labels: Default::default(),
    }]);
    let mut start = script(
        "start",
        vec![Condition::True],
        vec![
            Action::MoveCameraTo {
                waypoint: "there".into(),
                seconds: 0.1,
                stutter: 0.0,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            Action::CameraFreezeTime,
        ],
    );
    start.one_shot = true;
    let finished = script(
        "finished",
        vec![Condition::CameraMovementFinished],
        vec![Action::SetFlag {
            flag: "done".into(),
            value: true,
        }],
    );
    w.enable_scripts(vec![List {
        player: 1,
        difficulty: Difficulty::Normal,
        scripts: vec![start, finished],
        groups: vec![],
    }])
    .unwrap();
    let mut ticks = vec![];
    for _ in 0..6 {
        w.step(|_| {});
        let done = (w.script_engine().unwrap().flags.iter()).any(|(f, v)| f == "done" && *v);
        ticks.push((w.tick(), done));
    }
    // The fourth 33 ms update passes 100 ms; the next frame's scripts see it.
    assert_eq!(
        ticks,
        [
            (0, false),
            (0, false),
            (0, false),
            (0, false),
            (1, true),
            (2, true)
        ]
    );
    let engine = w.script_engine().unwrap();
    assert!(engine.motion.finished() && !engine.motion.freeze);
    assert!(matches!(engine.camera[0].1, CameraRequest::MoveTo { .. }));
}

/// Source-derived ScriptActions map vision calls over PartitionManager's shroud: a
/// waypoint reveal is a quick look that leaves fog, a named permanent reveal keeps
/// its looker until its undo (redefining the name only looks again), a waypoint
/// shroud pulse shrouds unlooked cells, and MAP_REVEAL_ALL fogs every shrouded
/// cell. Synthetic local integration keeps the named reveal on save.
#[test]
fn map_vision_actions_reveal_and_shroud_cells() {
    use rgenerals_sim::{
        scripts::{MapChange, NamedReveal},
        shroud::Status,
        triggers::Waypoint,
    };
    let terrain = std::sync::Arc::new(
        rgenerals_sim::terrain::Terrain::new(
            122,
            122,
            1,
            vec![0; 122 * 122],
            vec![0u8; 16 * 122],
            vec![[120, 120]],
            0,
        )
        .unwrap(),
    );
    let mut w = world_on(Some(terrain));
    let unit = rgenerals_sim::partition::Geometry {
        shape: rgenerals_sim::partition::Shape::Cylinder,
        small: true,
        major: 7.0,
        minor: 7.0,
    };
    w.enable_partition(40.0, &[unit]).unwrap();
    w.enable_shroud(vec![(0.0, 0.0)], 30, &[]).unwrap();
    let waypoint = |name: &str, position| Waypoint {
        name: name.into(),
        position,
        links: vec![],
        labels: Default::default(),
    };
    w.enable_waypoints(vec![
        waypoint("look", [600.0, 600.0]),
        waypoint("far", [1000.0, 1000.0]),
    ]);
    let player = || "player0".to_string();
    let mut first = script(
        "first",
        vec![Condition::True],
        vec![
            Action::MapAtWaypoint {
                waypoint: "look".into(),
                radius: 100.0,
                player: player(),
                shroud: false,
            },
            Action::MapRevealNamed {
                waypoint: "far".into(),
                radius: 100.0,
                player: player(),
                name: "base".into(),
            },
            Action::MapRevealNamed {
                waypoint: "look".into(),
                radius: 100.0,
                player: player(),
                name: "base".into(),
            },
            Action::SetTimer {
                counter: "next".into(),
                frames: 1,
            },
        ],
    );
    first.one_shot = true;
    let mut second = script(
        "second",
        vec![Condition::TimerExpired {
            counter: "next".into(),
        }],
        vec![
            Action::MapAtWaypoint {
                waypoint: "far".into(),
                radius: 100.0,
                player: player(),
                shroud: true,
            },
            Action::MapAtWaypoint {
                waypoint: "look".into(),
                radius: 100.0,
                player: player(),
                shroud: true,
            },
            Action::MapUndoRevealNamed {
                name: "base".into(),
            },
            Action::SetTimer {
                counter: "last".into(),
                frames: 1,
            },
        ],
    );
    second.one_shot = true;
    let mut last = script(
        "last",
        vec![Condition::TimerExpired {
            counter: "last".into(),
        }],
        vec![Action::MapEntire {
            player: player(),
            change: MapChange::Reveal,
        }],
    );
    last.one_shot = true;
    w.enable_scripts(vec![List {
        player: 1,
        difficulty: Difficulty::Normal,
        scripts: vec![first, second, last],
        groups: vec![],
    }])
    .unwrap();
    let status = |w: &World, at| w.shroud_status(1, at).unwrap();
    w.step(|_| {});
    assert_eq!(status(&w, [600.0, 600.0]), Status::Fogged);
    assert_eq!(status(&w, [1000.0, 1000.0]), Status::Clear);
    assert_eq!(status(&w, [200.0, 1000.0]), Status::Shrouded);
    assert_eq!(
        w.script_engine().unwrap().named_reveals,
        [NamedReveal {
            name: "base".into(),
            waypoint: "far".into(),
            radius: 100.0,
            player: player(),
        }]
    );
    let mut w = w.restore(&w.save()).unwrap();
    assert_eq!(w.script_engine().unwrap().named_reveals.len(), 1);
    while status(&w, [600.0, 600.0]) != Status::Shrouded {
        assert!(w.tick() < 5);
        w.step(|_| {});
    }
    // The ignored redefinition still looked again (doNamedMapReveal), so the one
    // undo leaves a looker and the pulse cannot shroud the looked-at cells.
    assert_eq!(status(&w, [1000.0, 1000.0]), Status::Clear);
    assert!(w.script_engine().unwrap().named_reveals.is_empty());
    while status(&w, [200.0, 1000.0]) == Status::Shrouded {
        assert!(w.tick() < 8);
        w.step(|_| {});
    }
    assert_eq!(status(&w, [600.0, 600.0]), Status::Fogged);
}

/// Source-derived ScriptActions: PLAYER_GRANT_SCIENCE adds only an IsGrantable
/// science (Player::grantScience), PLAYER_SCIENCE_AVAILABILITY moves a science between
/// the disabled and hidden lists case-insensitively, and PLAYER_RELATES_PLAYER sets
/// one direction of the relationship. Synthetic local integration keeps them on save.
#[test]
fn science_and_relationship_actions_change_the_player() {
    use rgenerals_sim::{players::Relationship, science};
    let mut w = world();
    let science = |grantable| science::Science {
        prerequisites: vec![],
        cost: 1,
        roots: vec![],
        grantable,
    };
    let rules = science::Rules {
        sciences: [
            ("Granted".to_owned(), science(true)),
            ("Locked".to_owned(), science(false)),
        ]
        .into(),
        ranks: vec![science::Rank {
            needed: 0,
            sciences: vec![],
            points: 0,
        }],
    };
    w.enable_sciences(rules, vec![(1, vec![], 0)]).unwrap();
    let player = || "player0".to_string();
    let availability = |science: &str, availability: &str| Action::ScienceAvailability {
        player: player(),
        science: science.into(),
        availability: availability.into(),
    };
    w.enable_scripts(vec![List {
        player: 1,
        difficulty: Difficulty::Normal,
        scripts: vec![script(
            "promote",
            vec![Condition::True],
            vec![
                Action::GrantScience {
                    player: player(),
                    science: "Granted".into(),
                },
                Action::GrantScience {
                    player: player(),
                    science: "Locked".into(),
                },
                availability("Granted", "Hidden"),
                availability("Granted", "DISABLED"),
                availability("Locked", "Hidden"),
                availability("Missing", "Hidden"),
                availability("Locked", "Unknown"),
                Action::PlayerRelatesPlayer {
                    player: player(),
                    other: String::new(),
                    relation: Relationship::Allies,
                },
            ],
        )],
        groups: vec![],
    }])
    .unwrap();
    w.step(|_| {});
    let w = w.restore(&w.save()).unwrap();
    let rank = w.rank_of(1).unwrap();
    assert!(rank.has("Granted") && !rank.has("Locked"));
    assert_eq!(rank.disabled.iter().collect::<Vec<_>>(), ["Granted"]);
    assert_eq!(rank.hidden.iter().collect::<Vec<_>>(), ["Locked"]);
    let registry = w.players().unwrap();
    assert_eq!(registry.relationship(1, 1000), Some(Relationship::Allies));
    assert_eq!(registry.relationship(1000, 1), None);
}
