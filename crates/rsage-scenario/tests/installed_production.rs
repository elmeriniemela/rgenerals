//! Unit production on stock definitions: synthetic orders over the shipped scenario;
//! no stock-executable oracle. Skips without RSAGE_PROFILE.
mod common;
use common::*;
use rsage_scenario::World;
use serde_json::{Value, json};

fn load_variant(name: &str, edit: impl FnOnce(&mut Value)) -> Option<World> {
    load_from("supply-production", name, edit)
}
fn load_from(scenario: &str, name: &str, edit: impl FnOnce(&mut Value)) -> Option<World> {
    let vfs = vfs()?;
    let source = root().join(format!("scenarios/{scenario}.json"));
    let mut value: Value = serde_json::from_slice(&std::fs::read(source).unwrap()).unwrap();
    value["expect"] = json!([]);
    edit(&mut value);
    let dir = root().join("target/production-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.json"));
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    Some(rsage_scenario::load_with_vfs(vfs, &path).unwrap().initial)
}
fn money(world: &World) -> u32 {
    world.core().unwrap().construction_report().unwrap().players[&1].money
}
fn queue(world: &World, producer: u32) -> Vec<(u32, f32)> {
    world.core().unwrap().production_report().unwrap().queues[&producer]
        .entries
        .iter()
        .map(|e| (e.id, e.percent))
        .collect()
}
fn queue_message(tick: u32, unit: &str, id: u32) -> Value {
    json!({"tick": tick, "player": 1,
        "message": {"type": "queue_unit_create", "unit": unit, "production_id": id}})
}
fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.step(|_| {});
    }
}

#[test]
fn queueing_withdraws_the_cost_and_the_chinook_exits_after_the_calculated_duration() {
    let Some(mut world) = load_variant("basic", |_| {}) else {
        return;
    };
    let mut clone = world.clone();
    run(&mut world, 10);
    assert_eq!(money(&world), 2000);
    assert!(queue(&world, 1).is_empty());
    run(&mut world, 1);
    // $1200 withdrawn at queue time; the first update already counts a frame.
    assert_eq!(money(&world), 800);
    let progress = queue(&world, 1);
    assert_eq!(progress.len(), 1);
    assert_eq!(progress[0].0, 1);
    assert!((progress[0].1 - 100.0 / 300.0).abs() < 1e-4);
    // 300 frames at full power (a power plant stands): the entry leaves on frame 300.
    while world.core().unwrap().object(4).is_none() {
        run(&mut world, 1);
        assert!(world.tick() < 400);
    }
    assert_eq!(world.tick(), 310);
    assert!(queue(&world, 1).is_empty());
    let core = world.core().unwrap();
    let chinook = core.object(4).unwrap();
    assert_eq!(chinook.actor.player, 1);
    // UnitCreatePoint is the center origin, placed on the ground and out to the rally.
    assert!(
        (chinook.position[0] - 450.0).abs() < 1e-3 && (chinook.position[1] - 500.0).abs() < 1e-3
    );
    assert_eq!(
        chinook.ai().unwrap().state(),
        Some(rsage_sim::ai::AI_FOLLOW_EXITPRODUCTION_PATH)
    );
    // The force-wanting truck starts gathering by itself and delivers real money.
    run(&mut world, 1500);
    assert_eq!(
        world
            .core()
            .unwrap()
            .object(4)
            .unwrap()
            .ai()
            .unwrap()
            .state(),
        Some(rsage_sim::ai::AI_DOCK)
    );
    assert!(money(&world) >= 800 + 8 * 75, "{}", money(&world));
    for _ in 0..1810 {
        clone.step(|_| {});
    }
    assert_eq!(world.checksum(), clone.checksum());
}

#[test]
fn cancelling_refunds_the_whole_cost_and_nothing_is_produced() {
    let Some(mut world) = load_variant("cancel", |v| {
        v["messages"].as_array_mut().unwrap().push(json!({
            "tick": 100, "player": 1,
            "message": {"type": "cancel_unit_create", "production_id": 1}
        }));
    }) else {
        return;
    };
    run(&mut world, 99);
    assert_eq!(money(&world), 800);
    assert_eq!(queue(&world, 1).len(), 1);
    run(&mut world, 2);
    assert_eq!(money(&world), 2000);
    assert!(queue(&world, 1).is_empty());
    run(&mut world, 1000);
    assert!(world.core().unwrap().object(4).is_none());
    assert_eq!(money(&world), 2000);
}

#[test]
fn queues_run_in_order_and_cancelling_the_middle_entry_refunds_only_it() {
    let Some(mut world) = load_variant("order", |v| {
        v["construction"]["players"][0]["money"] = json!(5000);
        let messages = v["messages"].as_array_mut().unwrap();
        messages.push(queue_message(11, "AmericaVehicleChinook", 2));
        messages.push(queue_message(12, "AmericaVehicleChinook", 3));
        messages.push(json!({"tick": 20, "player": 1,
            "message": {"type": "cancel_unit_create", "production_id": 2}}));
    }) else {
        return;
    };
    run(&mut world, 21);
    assert_eq!(money(&world), 5000 - 2 * 1200);
    let ids: Vec<u32> = queue(&world, 1).iter().map(|e| e.0).collect();
    assert_eq!(ids, [1, 3]);
    // Only the head accumulates progress.
    assert!(queue(&world, 1)[1].1 == 0.0);
    run(&mut world, 295);
    assert!(world.core().unwrap().object(4).is_some());
    assert_eq!(
        queue(&world, 1).iter().map(|e| e.0).collect::<Vec<_>>(),
        [3]
    );
    run(&mut world, 300);
    assert!(world.core().unwrap().object(5).is_some());
    assert!(queue(&world, 1).is_empty());
}

#[test]
fn invalid_orders_change_nothing() {
    let Some(mut world) = load_variant("invalid", |v| {
        v["construction"]["players"][0]["money"] = json!(1000);
        let messages = v["messages"].as_array_mut().unwrap();
        messages.clear();
        for m in [
            // Selection is the producer; $1000 cannot pay for a $1200 Chinook.
            json!({"tick": 0, "player": 1, "message": {"type": "create_selected_group",
                "new_group": true, "objects": [1]}}),
            queue_message(5, "AmericaVehicleChinook", 1),
            // A unit that is not in the supply center's command set.
            queue_message(6, "AmericaInfantryRanger", 2),
            // Cancelling an unknown ID.
            json!({"tick": 7, "player": 1, "message": {"type": "cancel_unit_create",
                "production_id": 99}}),
        ] {
            messages.push(m);
        }
    }) else {
        return;
    };
    run(&mut world, 50);
    assert_eq!(money(&world), 1000);
    assert!(queue(&world, 1).is_empty());
}

#[test]
fn a_full_queue_rejects_further_entries() {
    let Some(mut world) = load_variant("full", |v| {
        v["construction"]["players"][0]["money"] = json!(20000);
        let messages = v["messages"].as_array_mut().unwrap();
        for id in 2..=11 {
            messages.push(queue_message(10 + id, "AmericaVehicleChinook", id));
        }
    }) else {
        return;
    };
    run(&mut world, 40);
    // MaxQueueEntries 9: the tenth order neither queues nor charges.
    assert_eq!(queue(&world, 1).len(), 9);
    assert_eq!(money(&world), 20000 - 9 * 1200);
}

#[test]
fn two_centers_produce_simultaneously_and_replay_identically() {
    let build = |name: &str| {
        load_variant(name, |v| {
            v["construction"]["players"][0]["money"] = json!(3000);
            v["objects"].as_array_mut().unwrap().push(json!({
                "player": 1, "unit": "AmericaSupplyCenter", "position": [450.0, 900.0, 0.0],
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false},
                "module_tags": null
            }));
            let messages = v["messages"].as_array_mut().unwrap();
            messages.push(json!({"tick": 12, "player": 1, "message": {
                "type": "create_selected_group", "new_group": true, "objects": [4]}}));
            messages.push(queue_message(14, "AmericaVehicleChinook", 7));
            v["tick_limit"] = json!(1500);
        })
    };
    let (Some(mut a), Some(mut b)) = (build("pair-a"), build("pair-b")) else {
        return;
    };
    run(&mut a, 20);
    run(&mut b, 20);
    assert_eq!(queue(&a, 1).len(), 1);
    assert_eq!(queue(&a, 4).len(), 1);
    assert_eq!(money(&a), 3000 - 2400);
    for _ in 20..1500 {
        a.step(|_| {});
        b.step(|_| {});
        assert_eq!(a.checksum(), b.checksum(), "tick {}", a.tick());
    }
    let core = a.core().unwrap();
    assert!(core.object(5).is_some() && core.object(6).is_some());
}

fn position(world: &World, id: u32) -> Option<[f32; 3]> {
    world.core().unwrap().object(id).map(|o| o.position)
}

#[test]
fn barracks_rangers_walk_to_the_rally_point_and_take_orders() {
    let Some(mut world) = load_from("barracks-production", "barracks", |_| {}) else {
        return;
    };
    let mut clone = world.clone();
    run(&mut world, 155);
    let first = position(&world, 4).unwrap();
    assert!((first[0] - 450.0).abs() < 1e-3 && (first[1] - 500.0).abs() < 1e-3);
    run(&mut world, 446);
    // The first Ranger reaches the rally point exactly; the second is spaced beside it.
    let first = position(&world, 4).unwrap();
    assert!(
        (first[0] - 620.0).abs() < 1.0 && (first[1] - 500.0).abs() < 1.0,
        "{first:?}"
    );
    assert_eq!(
        world
            .core()
            .unwrap()
            .object(4)
            .unwrap()
            .ai()
            .unwrap()
            .state(),
        Some(rsage_sim::ai::AI_IDLE)
    );
    run(&mut world, 1000);
    // Ordered to attack, the produced Rangers killed the enemy Ranger (object 1).
    assert!(world.core().unwrap().object(1).is_none());
    assert!(world.core().unwrap().object(5).unwrap().actor.shots > 0);
    for _ in 0..1601 {
        clone.step(|_| {});
    }
    assert_eq!(world.checksum(), clone.checksum());
}

#[test]
fn an_unreachable_rally_point_is_ignored() {
    let Some(mut world) = load_from("barracks-production", "rally-bad", |v| {
        for m in v["messages"].as_array_mut().unwrap() {
            if m["message"]["type"] == "set_rally_point" {
                m["message"]["position"] = json!([50000.0, 50000.0, 0.0]);
            }
        }
    }) else {
        return;
    };
    run(&mut world, 700);
    // Only the natural rally point (55 + two cells east of the barracks) is visited.
    let at = position(&world, 4).unwrap();
    assert!(
        (at[0] - 525.0).abs() < 2.0 && (at[1] - 500.0).abs() < 2.0,
        "{at:?}"
    );
    assert!(
        world.core().unwrap().production_report().unwrap().queues[&2]
            .rally
            .is_none()
    );
}

#[test]
fn the_war_factory_door_gates_creation_until_it_is_open() {
    let Some(mut world) = load_from("war-factory-production", "factory", |_| {}) else {
        return;
    };
    let mut clone = world.clone();
    while world.core().unwrap().object(3).is_none() {
        run(&mut world, 1);
        assert!(world.tick() < 600);
    }
    // 300 frames of build, then the DoorOpeningTime (3250 ms = 98 frames) elapses.
    assert_eq!(world.tick(), 404);
    let q = &world.core().unwrap().production_report().unwrap().queues[&1];
    assert!(q.entries.is_empty());
    assert_ne!(q.door[1], 0, "the door is waiting open");
    // The unit parks at the rally point and the factory's door closes again.
    run(&mut world, 500);
    assert_eq!(
        world
            .core()
            .unwrap()
            .object(3)
            .unwrap()
            .ai()
            .unwrap()
            .state(),
        Some(rsage_sim::ai::AI_IDLE)
    );
    assert_eq!(
        world.core().unwrap().production_report().unwrap().queues[&1].door,
        [0, 0, 0]
    );
    for _ in 0..904 {
        clone.step(|_| {});
    }
    assert_eq!(world.checksum(), clone.checksum());
}
