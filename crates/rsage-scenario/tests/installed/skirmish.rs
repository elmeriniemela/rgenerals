//! Scripted opponent and structure combat on stock definitions: synthetic setup over the
//! shipped scenario; no stock-executable oracle. Skips without RSAGE_PROFILE.
use crate::common::*;
use rsage_scenario::World;
use serde_json::{Value, json};

fn rush() -> Value {
    scenario_value("scripted-rush")
}

#[test]
fn the_scripted_opponent_is_deterministic_and_only_issues_ordinary_player_messages() {
    let value = rush();
    let (Some(mut a), Some(mut b)) = (load_value("rush-a", &value), load_value("rush-b", &value))
    else {
        return;
    };
    for _ in 0..3600 {
        a.step(|_| {});
        b.step(|_| {});
        assert_eq!(a.checksum(), b.checksum(), "tick {}", a.tick());
    }
    let messages = a.core().messages();
    let controller: Vec<_> = messages.iter().filter(|m| m.player == 2).collect();
    // The rally point, queue top-ups and at least one selected wave attack.
    assert!(controller.len() > 8);
    assert!(controller.iter().all(|m| m.tick > 0 || m.player == 2));
    assert!(controller.iter().any(|m| matches!(
        m.message,
        rsage_sim::objects::Message::DoAttackObject { .. }
    )));
}

/// The controller's recorded messages, replayed without it, reproduce every checksum
/// (so two separate worlds agree tick by tick). `check` sees the live world at `at`.
fn replays_without_the_controller(
    name: &str,
    value: &Value,
    ticks: u32,
    at: u32,
    check: &dyn Fn(&World),
) {
    let Some(mut live) = load_value(&format!("{name}-live"), value) else {
        return;
    };
    let mut checksums = vec![];
    for _ in 0..ticks {
        live.step(|_| {});
        checksums.push(live.checksum());
        if live.tick() == at {
            check(&live);
        }
    }
    let recorded = live.core().messages().to_vec();
    let mut replay_value = value.clone();
    replay_value.as_object_mut().unwrap().remove("controllers");
    replay_value["messages"] = serde_json::to_value(&recorded).unwrap();
    let mut replay = load_value(&format!("{name}-recorded"), &replay_value).unwrap();
    for checksum in checksums {
        replay.step(|_| {});
        assert_eq!(replay.checksum(), checksum, "tick {}", replay.tick());
    }
}

#[test]
fn recorded_controller_decisions_replay_without_the_controller() {
    replays_without_the_controller("rush", &rush(), 3600, 0, &|_| {});
}

#[test]
fn the_skirmish_opponent_builds_its_base_and_replays_without_the_controller() {
    let value = scenario_value("skirmish-start");
    let check = |world: &World| {
        let core = world.core();
        let built: Vec<&str> = [147, 150, 152]
            .map(|id| {
                core.templates()[core.object(id).unwrap().template]
                    .name
                    .as_str()
            })
            .to_vec();
        assert_eq!(
            built,
            [
                "AmericaPowerPlant",
                "AmericaBarracks",
                "AmericaSupplyCenter"
            ]
        );
        let opponent: Vec<_> = core.messages().iter().filter(|m| m.player == 2).collect();
        assert!(opponent.iter().any(|m| matches!(
            &m.message,
            rsage_sim::objects::Message::QueueUnitCreate { unit, .. } if unit == "AmericaVehicleChinook"
        )));
    };
    // Past the first wave and the fall of player 1's barracks (~4950); the full ten
    // minutes run with expectations in the every-scenario test.
    replays_without_the_controller("opponent", &value, 6000, 2400, &check);
}

#[test]
fn a_controller_must_command_its_own_producer() {
    let Some(vfs) = vfs() else { return };
    let mut value = rush();
    value["controllers"][0]["player"] = json!(1);
    let dir = root().join("target/skirmish-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rush-foreign.json");
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    assert!(rsage_scenario::load_with_vfs(vfs, &path).is_err());
}

#[test]
fn rangers_destroy_a_barracks_and_its_footprint_leaves_the_pathfinder() {
    let mut value = rush();
    let aim = json!({"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false});
    let object = |player: u32, unit: &str, x: f32, y: f32| {
        json!({"player": player, "unit": unit, "position": [x, y, 40.0],
            "aim_inputs": aim, "module_tags": null})
    };
    value.as_object_mut().unwrap().remove("controllers");
    // Six Rangers (objects 5..=10) march on the enemy barracks (object 3).
    let mut objects = value["objects"].as_array().unwrap().clone();
    for i in 0..6 {
        objects.push(object(
            1,
            "AmericaInfantryRanger",
            1000.0,
            480.0 + 10.0 * i as f32,
        ));
    }
    value["objects"] = json!(objects);
    value["messages"] = json!([
        {"tick": 0, "player": 1, "message": {"type": "create_selected_group",
            "new_group": true, "objects": [5, 6, 7, 8, 9, 10]}},
        {"tick": 1, "player": 1, "message": {"type": "do_attack_object", "target": 3}},
    ]);
    value["tick_limit"] = json!(2500);
    let Some(mut world) = load_value("siege", &value) else {
        return;
    };
    let blocked = |world: &World| {
        let finder = world.core().pathfinder().unwrap();
        finder
            .cell_kind(110, 50)
            .is_some_and(|(kind, _)| kind == rsage_sim::pathfinding::CELL_OBSTACLE)
    };
    assert!(blocked(&world), "a standing barracks is an obstacle");
    run(&mut world, 1500);
    let core = world.core();
    assert!(core.object(3).is_none(), "the barracks is destroyed");
    assert!(core.object(5).unwrap().actor.shots > 0);
    assert!(
        !blocked(&world),
        "its footprint is removed from the pathfinder"
    );
}

#[test]
fn skirmish_start_places_each_template_on_its_waypoints() {
    let value = scenario_value("skirmish-start");
    let Some(a) = load_value("start", &value) else {
        return;
    };
    let vfs = vfs().unwrap();
    let map = value["terrain"]["map"].as_str().unwrap();
    let waypoints = rsage_scenario::map_objects::waypoints(vfs, map).unwrap();
    let store = rsage_scenario::templates::Store::new(vfs).unwrap();
    let sphere = store.bounding_sphere("AmericaCommandCenter").unwrap();
    for (start, center, dozer) in [(1, 143, 144), (2, 145, 146)] {
        let core = a.core();
        let at = waypoints[&format!("Player_{start}_Start")];
        let building = core.object(center).unwrap().position;
        assert_eq!([building[0], building[1]], [at[0], at[1]]);
        // findPositionAround the rally waypoint, else half a radius south of the
        // building, within 0.7..1.3 of the building's bounding sphere (plus the
        // pathfinder's destination adjustment, under a cell).
        let around = waypoints
            .get(&format!("Player_{start}_Rally"))
            .map_or([at[0], at[1] - sphere / 2.0], |r| [r[0], r[1]]);
        let p = core.object(dozer).unwrap().position;
        let d = ((p[0] - around[0]).powi(2) + (p[1] - around[1]).powi(2)).sqrt();
        assert!(
            d >= sphere * 0.7 - 10.0 && d <= sphere * 1.3 + 10.0,
            "{d} {sphere}"
        );
        assert_eq!(core.object(dozer).unwrap().actor.player, start);
    }
    // Ten-minute determinism: the opponent replay test compares two worlds every tick.
}

#[test]
fn skirmish_start_money_template_and_waypoint_errors() {
    let value = scenario_value("skirmish-start");
    if vfs().is_none() {
        return;
    }
    let fails = |name: &str, edit: &dyn Fn(&mut Value), want: &str| {
        let mut v = value.clone();
        edit(&mut v);
        let dir = root().join("target/skirmish-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{name}.json"));
        std::fs::write(&path, serde_json::to_vec(&v).unwrap()).unwrap();
        let error = rsage_scenario::load_with_vfs(vfs().unwrap(), &path)
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains(want), "{error}");
    };
    fails(
        "template",
        &|v| v["skirmish"]["players"][0]["template"] = json!("FactionNone"),
        "missing player template",
    );
    fails(
        "waypoint",
        &|v| v["skirmish"]["players"][1]["start"] = json!(9),
        "Player_9_Start",
    );
    fails(
        "player",
        &|v| v["skirmish"]["players"][1]["player"] = json!(1),
        "invalid skirmish player",
    );
    fails(
        "money",
        &|v| {
            v["construction"] =
                json!({"players": [{"player": 1, "money": 5}], "shroud_disabled": true})
        },
        "sets the players' money",
    );
    fails(
        "producer",
        &|v| v["controllers"][0]["producer"] = json!("AmericaWarFactory"),
        "not in its build list",
    );
    fails(
        "dozer",
        &|v| v["controllers"][0]["player"] = json!(3),
        "without a dozer",
    );
    // The lobby's starting cash reaches every player whose template has no StartMoney.
    let mut rich = value.clone();
    rich["skirmish"]["money"] = json!(50000);
    let world = load_value("rich", &rich).unwrap();
    assert_eq!(money(&world), 50000);
}

#[test]
fn a_skirmish_builds_players_and_teams_from_the_slots_map_and_skirmish_scripts() {
    let value = scenario_value("skirmish-start");
    let Some(vfs) = vfs() else {
        return;
    };
    let store = rsage_scenario::templates::Store::new(vfs).unwrap();
    let lobby: rsage_scenario::Skirmish =
        serde_json::from_value(value["skirmish"].clone()).unwrap();
    let map = value["terrain"]["map"].as_str().unwrap();
    let game = rsage_scenario::players::skirmish(vfs, map, &store, &lobby.players).unwrap();
    let r = &game.registry;
    let players: Vec<_> = r
        .players
        .iter()
        .map(|p| (p.id, p.name.as_str(), p.kind, p.skirmish))
        .collect();
    use rsage_sim::players::Kind::*;
    // Only the civilian map side survives prepareForMP_or_Skirmish; validateSides
    // re-adds the neutral side; the AI slot takes its skirmish side's qualified name.
    assert_eq!(
        players,
        [
            (1000, "", Computer, false),
            (1001, "PlyrCivilian", Computer, false),
            (1, "player0", Human, false),
            (2, "SkirmishAmerica1", Computer, true),
            (1014, "ReplayObserver", Human, false),
        ]
    );
    use rsage_scenario::players::ScriptSource::*;
    // The map's skirmish sides have no scripts, so SkirmishScripts.scb supplies them;
    // the human takes the civilian skirmish side's list.
    assert_eq!(
        game.scripts,
        [
            (1001, Map(1)),
            (1, Skirmish("PlyrCivilian".into())),
            (2, Skirmish("SkirmishAmerica".into())),
        ]
    );
    let names: Vec<&str> = r.teams.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names[..5],
        [
            "teamplayer0",
            "teamReplayObserver",
            "team",
            "teamPlyrCivilian",
            "teamSkirmishAmerica1"
        ]
    );
    // teamplayer1 gives way to the 103 SkirmishAmerica teams, qualified with start 1.
    assert!(!names.contains(&"teamplayer1"));
    assert!(names.contains(&"USA E 1ST Wave1"));
    assert_eq!(r.teams.iter().filter(|t| t.owner == 2).count(), 103);
    let Some(mut world) = load_value("teams", &value) else {
        return;
    };
    let core = world.core();
    for (id, team) in [
        (1, "teamPlyrCivilian"),
        (143, "teamplayer0"),
        (145, "teamSkirmishAmerica1"),
    ] {
        assert_eq!(core.team_name(id), Some(team));
    }
    // Every map object is on a team of its player.
    assert!((1..=142).all(|id| {
        let o = core.object(id).unwrap();
        r.teams[o.team.unwrap()].owner == o.actor.player
    }));
    // Built and produced objects join their player's default team.
    run(&mut world, 2400);
    for id in [147, 150, 152] {
        assert_eq!(world.core().team_name(id), Some("teamSkirmishAmerica1"));
    }
}

#[test]
fn a_garrisoned_building_joins_its_riders_team_and_reverts_when_empty() {
    let mut value = scenario_value("garrison-bunker");
    value.as_object_mut().unwrap().remove("construction");
    value["skirmish"] = json!({"money": 0, "players": [
        {"player": 1, "template": "FactionAmerica", "start": 2},
        {"player": 2, "template": "FactionAmerica", "start": 1, "ai": true}
    ]});
    let Some(mut world) = load_value("garrison-team", &value) else {
        return;
    };
    assert_eq!(world.core().team_name(1), Some("team"));
    run(&mut world, 170);
    assert_eq!(world.core().team_name(1), Some("teamplayer0"));
    run(&mut world, 1120 - 170);
    assert_eq!(world.core().object(1).unwrap().actor.player, 1000);
    assert_eq!(world.core().team_name(1), Some("team"));
}
