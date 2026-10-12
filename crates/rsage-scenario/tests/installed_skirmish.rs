//! Scripted opponent and structure combat on stock definitions: synthetic setup over the
//! shipped scenario; no stock-executable oracle. Skips without RSAGE_PROFILE.
mod common;
use common::*;
use rsage_scenario::World;
use serde_json::{Value, json};

fn load_value(name: &str, value: &Value) -> Option<World> {
    let vfs = vfs()?;
    let dir = root().join("target/skirmish-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.json"));
    std::fs::write(&path, serde_json::to_vec(value).unwrap()).unwrap();
    Some(rsage_scenario::load_with_vfs(vfs, &path).unwrap().initial)
}
fn rush() -> Value {
    let source = root().join("scenarios/scripted-rush.json");
    let mut value: Value = serde_json::from_slice(&std::fs::read(source).unwrap()).unwrap();
    value["expect"] = json!([]);
    value
}
fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.step(|_| {});
    }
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
    let messages = a.core().unwrap().messages();
    let controller: Vec<_> = messages.iter().filter(|m| m.player == 2).collect();
    // The rally point, queue top-ups and at least one selected wave attack.
    assert!(controller.len() > 8);
    assert!(controller.iter().all(|m| m.tick > 0 || m.player == 2));
    assert!(controller.iter().any(|m| matches!(
        m.message,
        rsage_sim::objects::Message::DoAttackObject { .. }
    )));
}

#[test]
fn recorded_controller_decisions_replay_without_the_controller() {
    let value = rush();
    let Some(mut live) = load_value("replay-live", &value) else {
        return;
    };
    run(&mut live, 3600);
    let recorded = live.core().unwrap().messages().to_vec();
    let mut replay_value = value.clone();
    replay_value.as_object_mut().unwrap().remove("controllers");
    replay_value["messages"] = serde_json::to_value(&recorded).unwrap();
    let Some(mut replay) = load_value("replay-recorded", &replay_value) else {
        return;
    };
    let mut live = load_value("replay-live2", &value).unwrap();
    for _ in 0..3600 {
        live.step(|_| {});
        replay.step(|_| {});
        assert_eq!(live.checksum(), replay.checksum(), "tick {}", live.tick());
    }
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
        let finder = world.core().unwrap().pathfinder().unwrap();
        finder
            .cell_kind(110, 50)
            .is_some_and(|(kind, _)| kind == rsage_sim::pathfinding::CELL_OBSTACLE)
    };
    assert!(blocked(&world), "a standing barracks is an obstacle");
    run(&mut world, 1500);
    let core = world.core().unwrap();
    assert!(core.object(3).is_none(), "the barracks is destroyed");
    assert!(core.object(5).unwrap().actor.shots > 0);
    assert!(
        !blocked(&world),
        "its footprint is removed from the pathfinder"
    );
}
