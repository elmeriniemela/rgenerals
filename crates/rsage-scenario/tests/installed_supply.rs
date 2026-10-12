//! Supply gathering on stock definitions, models and map terrain: synthetic orders and
//! setup over the shipped scenario; no stock-executable oracle. Skips without
//! RSAGE_PROFILE.
mod common;
use common::*;
use rsage_scenario::World;
use serde_json::{Value, json};

const BOX_VALUE: u32 = 75;

fn load_variant(name: &str, edit: impl FnOnce(&mut Value)) -> Option<World> {
    let vfs = vfs()?;
    let source = root().join("scenarios/supply-gather.json");
    let mut value: Value = serde_json::from_slice(&std::fs::read(source).unwrap()).unwrap();
    value["expect"] = json!([]);
    edit(&mut value);
    let dir = root().join("target/supply-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.json"));
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    Some(rsage_scenario::load_with_vfs(vfs, &path).unwrap().initial)
}
fn money(world: &World) -> u32 {
    world.core().unwrap().construction_report().unwrap().players[&1].money
}

#[test]
fn stock_dock_models_have_the_bones_the_specs_assume() {
    let Some(vfs) = vfs() else { return };
    let bones = |model: &str| {
        rsage_assets::w3d::pristine_bones(vfs, &format!("art/w3d/{model}.w3d")).unwrap()
    };
    // The supply center's nine waiting spots and its enter/dock/exit bones.
    let center = bones("absupplyct");
    for name in ["dockstart", "dockaction", "dockend"] {
        assert!(center.iter().any(|(n, _)| n == name), "{name}");
    }
    assert_eq!(
        (1..=9)
            .filter(|i| center
                .iter()
                .any(|(n, _)| *n == format!("dockwaiting{i:02}")))
            .count(),
        9
    );
    // Boneless piles and docks: the host passes no bones for them.
    for model in ["zbsmalpile", "zbsupplydk", "zbsupplydk_b", "zbsupplywh_b"] {
        assert!(
            bones(model).iter().all(|(n, _)| !n.starts_with("dock")),
            "{model}"
        );
    }
}

#[test]
fn every_deposit_pays_the_box_value_for_what_was_carried_and_the_pile_empties() {
    let Some(mut world) = load_variant("full", |_| {}) else {
        return;
    };
    let mut clone = world.clone();
    let mut delivered = 0;
    let mut boxes_before = 0;
    let mut previous = money(&world);
    for _ in 0..6000 {
        world.step(|_| {});
        clone.step(|_| {});
        assert_eq!(world.checksum(), clone.checksum());
        let m = money(&world);
        if m != previous {
            assert_eq!(m - previous, boxes_before * BOX_VALUE);
            assert_eq!(world.core().unwrap().truck_boxes(3), Some(0));
            delivered += boxes_before;
        }
        previous = m;
        boxes_before = world.core().unwrap().truck_boxes(3).unwrap() as u32;
    }
    assert_eq!(delivered, 50);
    assert_eq!(money(&world), 1000 + 50 * BOX_VALUE);
    let core = world.core().unwrap();
    assert!(core.object(2).is_none(), "DeleteWhenEmpty removes the pile");
    assert_eq!(core.object(3).unwrap().ai().unwrap().state(), Some(0));
}

#[test]
fn two_chinooks_share_a_boneless_dock_and_finish_the_pile() {
    let Some(mut world) = load_variant("pair", |v| {
        v["objects"].as_array_mut().unwrap().push(json!({
            "player": 1, "unit": "AmericaVehicleChinook", "position": [520.0, 380.0, 0.0],
            "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false},
            "module_tags": null
        }));
        v["messages"][0]["message"]["objects"] = json!([3, 4]);
        v["tick_limit"] = json!(7000);
    }) else {
        return;
    };
    let mut clone = world.clone();
    for _ in 0..7000 {
        world.step(|_| {});
        clone.step(|_| {});
        assert_eq!(world.checksum(), clone.checksum());
    }
    let core = world.core().unwrap();
    assert!(core.object(2).is_none());
    assert_eq!(money(&world), 1000 + 50 * BOX_VALUE);
    // Neither Chinook holds anything back.
    assert_eq!(core.truck_boxes(3), Some(0));
    assert_eq!(core.truck_boxes(4), Some(0));
}

#[test]
fn a_player_stop_frees_the_dock_and_ends_autopilot() {
    let Some(mut world) = load_variant("stop", |v| {
        v["messages"].as_array_mut().unwrap().push(json!({
            "tick": 150, "player": 1, "message": {"type": "do_stop"}
        }));
        v["tick_limit"] = json!(2000);
    }) else {
        return;
    };
    for _ in 0..140 {
        world.step(|_| {});
    }
    assert_eq!(
        world
            .core()
            .unwrap()
            .object(3)
            .unwrap()
            .ai()
            .unwrap()
            .state(),
        Some(rsage_sim::ai::AI_DOCK)
    );
    for _ in 140..2000 {
        world.step(|_| {});
    }
    let core = world.core().unwrap();
    // Stopped by the player: idle, nothing loaded, the pile untouched, no autopilot.
    assert_eq!(core.object(3).unwrap().ai().unwrap().state(), Some(0));
    assert_eq!(core.truck_boxes(3), Some(0));
    assert_eq!(core.warehouse_boxes(2), Some(50));
    assert_eq!(money(&world), 1000);
}

fn state_of(world: &World, id: u32) -> Option<u32> {
    world.core()?.object(id)?.ai()?.state()
}
fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.step(|_| {});
    }
}

#[test]
fn invalid_dock_targets_do_nothing() {
    let Some(mut world) = load_variant("invalid", |v| {
        v["messages"][1]["message"]["target"] = json!(3); // a Chinook has no dock
        v["messages"].as_array_mut().unwrap().push(json!({
            "tick": 60, "player": 1, "message": {"type": "dock", "target": 999}
        }));
    }) else {
        return;
    };
    run(&mut world, 200);
    // The dock command on a non-dock fails at once; the unknown target is dropped.
    assert_eq!(state_of(&world, 3), Some(0));
    assert_eq!(world.core().unwrap().truck_boxes(3), Some(0));
    assert_eq!(world.core().unwrap().warehouse_boxes(2), Some(50));
}

#[test]
fn a_destroyed_pile_ends_the_trip_and_the_truck_regroups_at_the_center() {
    let Some(mut world) = load_variant("source-gone", |_| {}) else {
        return;
    };
    run(&mut world, 100);
    assert_eq!(state_of(&world, 3), Some(rsage_sim::ai::AI_DOCK));
    world.core_mut().unwrap().destroy(2).unwrap();
    run(&mut world, 1200);
    let core = world.core().unwrap();
    assert_eq!(state_of(&world, 3), Some(0));
    assert_eq!(core.truck_boxes(3), Some(0));
    assert_eq!(money(&world), 1000);
    // Regrouped over the supply center.
    let (chinook, center) = (
        core.object(3).unwrap().position,
        core.object(1).unwrap().position,
    );
    assert!((chinook[0] - center[0]).hypot(chinook[1] - center[1]) < 100.0);
}

#[test]
fn a_destroyed_collector_releases_the_dock_for_the_next_one() {
    let Some(mut world) = load_variant("collector-gone", |v| {
        v["objects"].as_array_mut().unwrap().push(json!({
            "player": 1, "unit": "AmericaVehicleChinook", "position": [520.0, 380.0, 0.0],
            "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false},
            "module_tags": null
        }));
        v["messages"][0]["message"]["objects"] = json!([3]);
        v["messages"].as_array_mut().unwrap().push(json!({
            "tick": 200, "player": 1,
            "message": {"type": "create_selected_group", "new_group": true, "objects": [4]}
        }));
        v["messages"].as_array_mut().unwrap().push(json!({
            "tick": 201, "player": 1, "message": {"type": "dock", "target": 2}
        }));
    }) else {
        return;
    };
    // The first Chinook is loading when it is destroyed mid-dock.
    run(&mut world, 220);
    assert!(world.core().unwrap().truck_boxes(3).unwrap() > 0);
    world.core_mut().unwrap().destroy(3).unwrap();
    run(&mut world, 1100);
    let core = world.core().unwrap();
    assert!(core.truck_boxes(3).is_none());
    // The second Chinook was not blocked by the dead one and delivered a trip.
    assert!(money(&world) > 1000, "{}", money(&world));
}

#[test]
fn reissuing_a_dock_order_restarts_the_approach() {
    let Some(mut world) = load_variant("reissue", |v| {
        v["messages"].as_array_mut().unwrap().push(json!({
            "tick": 90, "player": 1, "message": {"type": "dock", "target": 2}
        }));
    }) else {
        return;
    };
    let mut plain = load_variant("reissue-plain", |_| {}).unwrap();
    run(&mut world, 1000);
    run(&mut plain, 1000);
    // The same deliveries happen, a little later than without the reissue.
    assert!(money(&world) >= 1600 && money(&plain) >= 1600);
    assert_ne!(world.checksum(), plain.checksum());
}
