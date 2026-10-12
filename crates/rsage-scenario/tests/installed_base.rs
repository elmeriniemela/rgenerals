//! USA base expansion on stock definitions: dozer-built barracks, supply center and
//! war factory feeding production and supply; synthetic orders over the shipped
//! scenario, no stock-executable oracle. Skips without RSAGE_PROFILE.
mod common;
use common::*;
use rsage_scenario::World;
use serde_json::{Value, json};

fn load_variant(name: &str, edit: impl FnOnce(&mut Value)) -> Option<World> {
    let vfs = vfs()?;
    let source = root().join("scenarios/base-expansion.json");
    let mut value: Value = serde_json::from_slice(&std::fs::read(source).unwrap()).unwrap();
    value["expect"] = json!([]);
    edit(&mut value);
    let dir = root().join("target/base-tests");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.json"));
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    Some(rsage_scenario::load_with_vfs(vfs, &path).unwrap().initial)
}
fn money(world: &World) -> u32 {
    world.core().unwrap().construction_report().unwrap().players[&1].money
}
fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.step(|_| {});
    }
}
fn noted(world: &World, note: &str) -> bool {
    world
        .core()
        .unwrap()
        .boundaries()
        .iter()
        .any(|b| b.note == note)
}
fn message(tick: u32, body: Value) -> Value {
    json!({"tick": tick, "player": 1, "message": body})
}

#[test]
fn a_supply_center_beside_a_supply_source_is_refused_without_charge() {
    let Some(mut world) = load_variant("near", |v| {
        // Only the barracks and the refused supply center.
        v["messages"].as_array_mut().unwrap().truncate(3);
        v["tick_limit"] = json!(800);
    }) else {
        return;
    };
    run(&mut world, 700);
    assert!(noted(&world, "construction: too close to supplies"));
    assert_eq!(money(&world), 9000 - 600);
    assert!(world.core().unwrap().object(5).is_none());
}

#[test]
fn a_cancelled_center_blocks_the_war_factory_and_refunds_in_full() {
    let Some(mut world) = load_variant("cancel", |v| {
        let messages = v["messages"].as_array_mut().unwrap();
        messages.retain(|m| m["tick"].as_u64().unwrap() < 700);
        messages.push(message(
            700,
            json!({"type": "create_selected_group", "new_group": true, "objects": [5]}),
        ));
        messages.push(message(701, json!({"type": "dozer_cancel_construct"})));
        messages.push(message(
            720,
            json!({"type": "create_selected_group", "new_group": true, "objects": [1]}),
        ));
        messages.push(message(
            721,
            json!({"type": "dozer_construct", "unit": "AmericaWarFactory",
                "position": [900.0, 800.0, 0.0], "angle": 0}),
        ));
        v["tick_limit"] = json!(1000);
    }) else {
        return;
    };
    run(&mut world, 710);
    // The $2000 site is refunded and the site is gone with its dock.
    assert_eq!(money(&world), 9000 - 600 - 225);
    run(&mut world, 280);
    assert!(noted(&world, "construction: prerequisite missing"));
    assert_eq!(money(&world), 9000 - 600 - 225);
}

#[test]
fn the_full_base_replays_identically_and_every_building_pays_off() {
    let (Some(mut a), Some(mut b)) = (
        load_variant("full-a", |_| {}),
        load_variant("full-b", |_| {}),
    ) else {
        return;
    };
    for _ in 0..3300 {
        a.step(|_| {});
        b.step(|_| {});
        assert_eq!(a.checksum(), b.checksum(), "tick {}", a.tick());
    }
    let core = a.core().unwrap();
    let sites = &core.construction_report().unwrap().sites;
    assert!(
        [4, 5, 7]
            .iter()
            .all(|id| sites[id].percent == -1.0 && !sites[id].under_construction)
    );
    // Ranger (6), Chinook (8) and Humvee (9) were produced by the new buildings; the
    // Chinook delivered at least one load into the account.
    for id in [6, 8, 9] {
        assert!(core.object(id).is_some(), "object {id}");
    }
    assert!(money(&a) >= 9000 - 600 - 2000 - 2000 - 225 - 1200 - 700 + 600);
}
