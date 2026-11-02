//! Shipped scenarios on installed content: every assertion and tick-anchored
//! expectation, the frozen probes against source-derived vectors, and structure a
//! viewer cannot show. Skips without RSAGE_PROFILE.
mod common;
use common::*;
use rsage_scenario::{World, expect::Checker};
use serde_json::{Value, json};
use std::collections::BTreeMap;

struct Run {
    world: World,
    events: Vec<rsage_sim::Event>,
    assertions: bool,
    checker: Checker,
}

/// Step a shipped scenario to its tick limit, calling `each` after every tick.
fn play(name: &str, mut each: impl FnMut(&World)) -> Option<Run> {
    let vfs = vfs()?;
    let path = root().join("scenarios").join(name);
    let prepared = rsage_scenario::load_with_vfs(vfs, &path).unwrap();
    let mut world = prepared.initial;
    let mut checker = Checker::new(&prepared.expect);
    let mut events = vec![];
    for _ in 0..prepared.scenario.tick_limit {
        world.step(|e| events.push(e));
        checker.observe(&world);
        each(&world);
    }
    let assertions = prepared
        .scenario
        .assertions
        .iter()
        .all(|a| world.check_assertion(a));
    Some(Run {
        world,
        events,
        assertions,
        checker,
    })
}

fn vectors(name: &str) -> Value {
    let path = root().join("tools/reference").join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// Python truthiness for oracle rows and report flags.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn numbers(v: &Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

fn hits(events: &[rsage_sim::Event]) -> Vec<Vec<f64>> {
    events
        .iter()
        .map(|e| {
            vec![
                e.tick as f64,
                e.damage as f64,
                e.clipped_damage as f64,
                e.health as f64,
            ]
        })
        .collect()
}

#[test]
fn every_scenario_meets_its_assertions_and_expectations() {
    let mut names: Vec<String> = std::fs::read_dir(root().join("scenarios"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".json"))
        .collect();
    names.sort();
    let mut failures = vec![];
    for name in names {
        let Some(run) = play(&name, |_| {}) else {
            return;
        };
        let failed: Vec<_> = run
            .checker
            .outcomes
            .iter()
            .filter(|o| o.passed != Some(true))
            .map(|o| {
                format!(
                    "T{} #{} {}: {}",
                    o.expectation.tick, o.expectation.object, o.expectation.see, o.observed
                )
            })
            .collect();
        if !run.assertions || !failed.is_empty() {
            failures.push(format!("{name}: {failed:#?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn frozen_probes_match_source_derived_vectors_on_stock_data() {
    // Weapon/body: stock definitions and damage trace against the extracted source.
    let Some(body) = play("ranger-weapon-body.json", |_| {}) else {
        return;
    };
    let reference = &vectors("combat_vectors.json")["cases"][0];
    let mut d = json(body.world.definitions().unwrap());
    d["coefficient"] =
        d["armor_table"][rsage_sim::damage_types::DamageType::SmallArms as usize].clone();
    let fields = [
        "initial_health",
        "damage",
        "coefficient",
        "clip_size",
        "delay_frames",
        "reload_frames",
    ];
    let keys = ["health", "damage", "coefficient", "clip", "delay", "reload"];
    for (field, key) in fields.iter().zip(keys) {
        assert_eq!(d[field].as_f64(), reference[key].as_f64(), "{field}");
    }
    let wanted: Vec<Vec<f64>> = reference["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(numbers)
        .collect();
    assert_eq!(
        hits(&body.events),
        wanted,
        "stock-data projection differs from source-derived trace"
    );

    // Attack states: original aim/fire branches per tick.
    let mut states = vec![];
    let attack = play("ranger-attack-states.json", |w| {
        states.push((w.tick() - 1, json(w.attack_states().unwrap())))
    })
    .unwrap();
    let reference = vectors("attack_vectors.json")["cases"][0]["expected"].clone();
    let rows = reference.as_array().unwrap();
    let expected_ticks: Vec<u64> = rows
        .iter()
        .filter(|r| truthy(&r[3]))
        .map(|r| r[0].as_u64().unwrap())
        .take(36)
        .collect();
    assert_eq!(
        attack
            .events
            .iter()
            .map(|e| e.tick as u64)
            .collect::<Vec<_>>(),
        expected_ticks
    );
    for ((tick, frame), row) in states.iter().take(340).zip(rows) {
        let s = &frame[0];
        let flags =
            s["aiming"].as_bool().unwrap() as u64 + 2 * s["firing"].as_bool().unwrap() as u64;
        assert_eq!(
            json!([tick, s["machine"]["current"], flags]),
            json!(&row.as_array().unwrap()[..3])
        );
    }
    assert!(attack.assertions && attack.events.len() == 36);
    assert_eq!(attack.world.actors()[1].death_tick, Some(339));
    assert!(json(attack.world.attack_states().unwrap())[0]["machine"]["current"].is_null());

    // Scheduled attack: original registration adds the initial frame; heap order.
    let mut heaps = vec![];
    let scheduled = play("ranger-scheduled-attack.json", |w| {
        heaps.push(json(w.scheduler().unwrap())["heap"].clone())
    })
    .unwrap();
    assert!(scheduled.assertions);
    assert_eq!(scheduled.world.actors()[1].death_tick, Some(340));
    let shifted: Vec<u64> = expected_ticks.iter().map(|t| t + 1).collect();
    assert_eq!(
        scheduled
            .events
            .iter()
            .map(|e| e.tick as u64)
            .collect::<Vec<_>>(),
        shifted
    );
    assert_eq!((&heaps[0], &heaps[1]), (&json!([0, 1]), &json!([1, 0])));

    let duel = play("ranger-scheduled-duel.json", |_| {}).unwrap();
    assert!(duel.assertions);
    let actors = duel.world.actors();
    assert_eq!(actors[0].death_tick, Some(340));
    assert_eq!(
        (actors[0].shots, actors[1].shots, actors[1].health),
        (35, 36, 5.0)
    );

    // Range probes: the original 2D predicate gates the same damage trace.
    for (name, shots) in [("inside", 36), ("boundary", 36), ("outside", 0)] {
        let run = play(&format!("ranger-range-{name}.json"), |_| {}).unwrap();
        assert!(run.assertions && run.events.len() == shots, "{name}");
        let range = json(run.world.definitions().unwrap())["range"].clone();
        assert_eq!(
            range,
            json!({"attack_range": 100.0, "minimum_range": 0.0, "bounding_circle_radius": 7.0})
        );
        assert_eq!(
            run.world.range_queries().unwrap()[0].within_range,
            shots > 0
        );
        if shots > 0 {
            assert_eq!(hits(&run.events), hits(&body.events), "{name}");
        } else {
            assert_eq!(run.world.actors()[1].health, 180.0);
        }
    }
}

#[test]
fn terrain_worlds_own_stock_geometry_partition_and_physics() {
    let mut first_terrain = None;
    let Some(run) = play("ranger-gameplay-terrain.json", |w| {
        if w.tick() == 1 {
            first_terrain = Some(json(w.terrain_report().unwrap()));
        }
    }) else {
        return;
    };
    let terrain = json(run.world.terrain_report().unwrap());
    assert_eq!(terrain["terrain"]["active_boundary"], 0);
    assert_eq!(terrain["points"].as_array().unwrap().len(), 2);
    assert!(run.world.core().unwrap().object(1).is_none());
    assert!(
        !first_terrain.unwrap()["rays"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let partition = json(run.world.partition_report().unwrap());
    assert_eq!(partition["config"]["cell_size"], 40.0);
    assert_eq!(partition["objects"].as_array().unwrap().len(), 2);
    for entry in partition["objects"].as_array().unwrap() {
        assert_eq!(
            entry["geometry"],
            json!({"shape": "Cylinder", "small": true, "major": 7.0, "minor": 7.0})
        );
        assert!(entry["dirty"] == 0 && !entry["cells"].as_array().unwrap().is_empty());
        let cell = partition["cells"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["at"] == entry["center_cell"])
            .unwrap();
        assert!(cell["objects"].as_array().unwrap().contains(&entry["id"]));
    }
    assert_eq!(
        run.world.positions().unwrap()[0],
        [1003.4098, 1339.984, 14.375]
    );

    // Source TWO_LEGS controller definition read from stock INI.
    let mut turned = false;
    let mut controller = Value::Null;
    play("ranger-locomotor-goals.json", |w| {
        let r = json(w.physics_report().unwrap());
        turned |= r["locomotors"]["objects"][0]["state"]["turning"] != 0;
        // Keep the controller of Ranger 1's walking phase.
        if w.core().unwrap().tick() == 400 {
            controller = r["locomotors"]["objects"][0].clone();
        }
    })
    .unwrap();
    let d = &controller["definition"];
    let close = |v: &Value, want: f64| (v.as_f64().unwrap() - want).abs() < 1e-6;
    assert!(close(&d["speed"], 20.0 / 30.0) && close(&d["acceleration"], 100.0 / 900.0));
    assert!(close(
        &d["turn_rate"],
        500.0 * std::f64::consts::PI / 180.0 / 30.0
    ));
    assert!(d["stick_to_ground"] == true && turned);
}

#[test]
fn map_objects_spawn_and_structures_block_routes() {
    let Some(spawned) = play("tournament-desert-map.json", |_| {}) else {
        return;
    };
    let actors = spawned.world.actors();
    assert!(actors.len() == 143 && actors[142].id == 143 && actors[142].player == 1);
    let mut players = BTreeMap::new();
    for a in &actors[..142] {
        *players.entry(a.player).or_insert(0) += 1;
    }
    assert_eq!(players, BTreeMap::from([(1000, 4), (1001, 138)]));
    let mut notes = BTreeMap::new();
    for b in spawned.world.core().unwrap().boundaries() {
        *notes.entry(b.note).or_insert(0) += 1;
    }
    assert_eq!(
        notes["map: onBuildComplete and team activation not ported"],
        142
    );
    // The four map vehicles move like any unit and occupy their pathfinder cells.
    let finder = spawned.world.core().unwrap().pathfinder().unwrap();
    let units: std::collections::BTreeSet<u32> =
        finder.occupancy().iter().map(|o| o.pos_unit).collect();
    assert!((117..=120).all(|id| units.contains(&id)));

    // The route never enters building 137 and grazes corner cells of 134.
    let mut path = vec![];
    let routed = play("ranger-move-map.json", |w| {
        path.push(w.core().unwrap().object(143).unwrap().position)
    })
    .unwrap();
    let footprints: BTreeMap<[i32; 2], u32> = routed
        .world
        .core()
        .unwrap()
        .pathfinder()
        .unwrap()
        .obstacles()
        .into_iter()
        .filter(|(_, o, _)| *o != 0)
        .map(|(c, o, _)| (c, o))
        .collect();
    let structures: std::collections::BTreeSet<u32> = footprints.values().copied().collect();
    assert!(structures.len() == 32 && footprints.len() == 1329);
    let cell = |p: [f32; 3]| [(p[0] / 10.0).floor() as i32, (p[1] / 10.0).floor() as i32];
    assert!(path.iter().all(|&p| footprints.get(&cell(p)) != Some(&137)));
    let inside: Vec<usize> = path
        .iter()
        .enumerate()
        .filter(|(_, p)| footprints.contains_key(&cell(**p)))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(inside, [506, 507, 508, 509, 510, 511]);
    let grazed: std::collections::BTreeSet<u32> =
        inside.iter().map(|&i| footprints[&cell(path[i])]).collect();
    assert_eq!(grazed, std::collections::BTreeSet::from([134]));
}

#[test]
fn fresh_worlds_repeat_and_every_stock_template_constructs() {
    let Some(vfs) = vfs() else { return };
    let path = root().join("scenarios/ranger-group-move.json");
    let checksums: Vec<u32> = (0..2)
        .map(|_| {
            let prepared = rsage_scenario::load_with_vfs(vfs, &path).unwrap();
            let mut world = prepared.initial;
            for _ in 0..prepared.scenario.tick_limit {
                world.step(|_| {});
            }
            world.checksum()
        })
        .collect();
    assert_eq!(checksums[0], checksums[1]);
    let factory = rsage_scenario::factory_report(vfs, 0).unwrap();
    assert!(
        factory.failures.is_empty()
            && factory.objects == factory.templates
            && factory.objects > 2000
    );
    // Short-lived effect objects (LifetimeUpdate) are gone after 30 frames.
    let later = rsage_scenario::factory_report(vfs, 30).unwrap();
    assert!(later.failures.is_empty() && later.objects <= later.templates && later.objects > 2000);
    assert_eq!(factory.modules["ActiveBody"][1], 0);
    assert_eq!(factory.modules["ObjectSMCHelper"], [0, factory.objects]);
}

#[test]
fn stock_ranger_death_uses_template_timing_and_cleans_up_shared_world() {
    let mut death_tick = None;
    let mut death_z = None;
    let mut removed = false;
    let Some(run) = play("ranger-move-attack.json", |w| {
        let core = w.core().unwrap();
        if let Some(o) = core.object(2) {
            if let Some(d) = o.actor.death_tick {
                death_tick = Some(d);
                let z = *death_z.get_or_insert(o.position[2]);
                let frame = w.tick() - 1;
                assert!(frame < d + 240);
                if frame >= d + 2 {
                    assert!(o.conditions.dying && !o.conditions.using_primary);
                    assert_eq!(o.ai().unwrap().state(), Some(rsage_sim::ai::AI_DEAD));
                }
                if frame < d + 90 {
                    assert_eq!(o.position[2], z);
                } else {
                    let want = z - (frame - d - 89) as f32 * (0.5 / 30.0);
                    assert!((o.position[2] - want).abs() < 0.001);
                }
                assert!(!core.selection(2).contains(&2));
            }
        } else {
            let d = death_tick.expect("death notification before destruction");
            if !removed {
                assert_eq!(w.tick() - 1, d + 240);
            }
            removed = true;
            assert!(core.partition().unwrap().entry(2).is_none());
            assert!(
                core.physics_report()
                    .unwrap()
                    .objects
                    .iter()
                    .all(|o| o.id != 2)
            );
            let cells = core.pathfinder().unwrap().unit_cells(2);
            assert_eq!((cells.current, cells.goal), ([-1; 2], [-1; 2]));
            for (h, r) in core
                .module_refs()
                .iter()
                .enumerate()
                .filter(|(_, r)| r.object == 2)
            {
                let _ = r;
                assert!(core.scheduler().modules()[h].index().is_none());
            }
        }
    }) else {
        return;
    };
    assert!(removed && run.checker.passed());
    assert!(
        run.world
            .core()
            .unwrap()
            .object(1)
            .unwrap()
            .actor
            .target
            .is_none()
    );
}

#[test]
fn stock_dozer_routes_stops_and_reverses_with_its_wheeled_controller() {
    let mut reversed = false;
    let mut detoured = false;
    let mut stopped = None;
    let Some(run) = play("dozer-move-map.json", |w| {
        let core = w.core().unwrap();
        let o = core.object(143).unwrap();
        let r = core.physics_report().unwrap();
        let locomotors = &r.locomotors.as_ref().unwrap().objects;
        let loco = locomotors.iter().find(|l| l.id == 143).unwrap();
        let wheels = loco.definition.wheels.as_ref().unwrap();
        assert_eq!(wheels.pivot, -0.5);
        assert!(wheels.can_reverse);
        assert!((wheels.min_turn_speed - 25.0 / 30.0).abs() < 1e-6);
        reversed |= loco.state.wheels.as_ref().unwrap().moving_backwards;
        detoured |= o.position[1] < 1180.0;
        if w.tick() == 361 {
            stopped = Some(o.position);
        }
        if w.tick() == 449 {
            assert_eq!(Some(o.position), stopped);
        }
        let handle = core
            .module_refs()
            .iter()
            .enumerate()
            .find(|(_, r)| {
                r.object == 143
                    && matches!(
                        o.modules[r.slot],
                        rsage_sim::objects::ModuleData::AiUpdate { .. }
                    )
            })
            .unwrap()
            .0;
        assert_eq!(core.scheduler().modules()[handle].next_frame(), w.tick());
    }) else {
        return;
    };
    assert!(reversed && detoured && run.checker.passed());
    assert_eq!(
        run.world.core().unwrap().object(143).unwrap().actor.shots,
        0
    );
}

/// Synthetic orders and setup on stock definitions/map; no executable oracle.
#[test]
fn dozer_build_rejects_money_terrain_overlap_and_stop_freezes_progress() {
    use rsage_sim::objects::{Message, MessageRecord};
    let Some(vfs) = vfs() else {
        return;
    };
    let source = root().join("scenarios/dozer-build-power.json");
    let header: Value = serde_json::from_slice(&std::fs::read(&source).unwrap()).unwrap();
    let load_variant = |name: &str, mut value: Value| {
        value["expect"] = json!([]);
        let dir = root().join("target/construction-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{name}.json"));
        std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        rsage_scenario::load_with_vfs(vfs, &path).unwrap().initial
    };
    let mut poor = header.clone();
    poor["construction"]["players"][0]["money"] = json!(799);
    let mut poor = load_variant("poor", poor);
    for _ in 0..32 {
        poor.step(|_| {});
    }
    let c = poor.core().unwrap();
    assert!(c.object(2).is_none());
    assert_eq!(c.construction_report().unwrap().players[&1].money, 799);
    assert!(
        c.boundaries()
            .iter()
            .any(|b| b.note == "construction: insufficient money")
    );
    let mut edge = header.clone();
    edge["messages"][1]["message"]["position"] = json!([-1, 500, 0]);
    let mut edge = load_variant("edge", edge);
    for _ in 0..32 {
        edge.step(|_| {});
    }
    let c = edge.core().unwrap();
    assert!(c.object(2).is_none());
    assert_eq!(c.construction_report().unwrap().players[&1].money, 10000);
    assert!(
        c.boundaries()
            .iter()
            .any(|b| b.note == "construction: restricted terrain")
    );

    let mut world = rsage_scenario::load_with_vfs(vfs, &source).unwrap().initial;
    let mut clone = world.clone();
    let mut first_contribution = None;
    for _ in 0..400 {
        world.step(|_| {});
        clone.step(|_| {});
        assert_eq!(world.checksum(), clone.checksum());
        if world
            .core()
            .unwrap()
            .construction_report()
            .unwrap()
            .sites
            .get(&2)
            .is_some_and(|s| s.percent > 0.0)
        {
            first_contribution.get_or_insert(world.tick());
        }
    }
    let before = world.core().unwrap().construction_report().unwrap().sites[&2].percent;
    assert!(before > 0.0 && before < 100.0);
    world
        .core_mut()
        .unwrap()
        .queue_message(MessageRecord {
            tick: 400,
            player: 1,
            message: Message::DoStop,
        })
        .unwrap();
    for _ in 0..100 {
        world.step(|_| {});
    }
    let c = world.core().unwrap();
    let r = c.construction_report().unwrap();
    assert_eq!(r.sites[&2].percent, before);
    assert!(r.tasks.is_empty());
    assert!(!c.object(1).unwrap().conditions.constructing);
    assert!(
        r.sites[&2].active,
        "original leaves site construction animation flag set on cancellation"
    );
    assert_eq!(r.players[&1].production, 0);
    assert_eq!(r.players[&1].money, 9200);

    for _ in 400..900 {
        clone.step(|_| {});
    }
    let c = clone.core().unwrap();
    let r = c.construction_report().unwrap();
    assert_eq!(r.sites[&2].percent, -1.0);
    assert_eq!(c.object(2).unwrap().actor.health, 800.0);
    assert_eq!(
        r.sites[&2].complete_frame.unwrap() + 2 - first_contribution.unwrap(),
        601
    );
    assert_eq!(
        (
            r.players[&1].production,
            r.players[&1].built,
            r.players[&1].spent
        ),
        (5, 1, 800)
    );
    clone
        .core_mut()
        .unwrap()
        .queue_message(MessageRecord {
            tick: 900,
            player: 1,
            message: Message::DozerConstruct {
                unit: "AmericaPowerPlant".into(),
                position: [600.0, 500.0, 0.0],
                angle: 0.0,
            },
        })
        .unwrap();
    clone.step(|_| {});
    let c = clone.core().unwrap();
    assert!(c.object(3).is_none());
    assert_eq!(c.construction_report().unwrap().players[&1].money, 9200);
    assert!(
        c.boundaries()
            .iter()
            .any(|b| b.note == "construction: objects in the way")
    );
}

/// Recorded synthetic commands on stock definitions; no stock executable oracle.
#[test]
fn construction_resume_cancel_refund_and_replacement_lifecycle() {
    let mut stopped = None;
    let Some(run) = play("dozer-build-lifecycle.json", |w| {
        let core = w.core().unwrap();
        let r = core.construction_report().unwrap();
        if (401..=600).contains(&w.tick()) {
            let state = (
                r.sites[&2].percent.to_bits(),
                core.object(2).unwrap().actor.health.to_bits(),
            );
            assert_eq!(*stopped.get_or_insert(state), state);
            assert!(r.tasks.is_empty());
        }
        if w.tick() == 1501 {
            assert!(core.object(3).is_none());
            assert!(core.partition().unwrap().entry(3).is_none());
            assert!(!r.sites.contains_key(&3));
            assert_eq!(r.players[&1].money, 9200);
        }
        if w.tick() == 1550 {
            assert!(r.tasks.is_empty());
            assert!(!core.object(1).unwrap().conditions.constructing);
        }
    }) else {
        return;
    };
    assert!(run.checker.passed() && run.assertions);
    let core = run.world.core().unwrap();
    let p = &core.construction_report().unwrap().players[&1];
    assert_eq!(
        (p.money, p.production, p.built, p.spent),
        (8400, 10, 2, 1600)
    );
    assert!(
        core.boundaries()
            .iter()
            .any(|b| b.note.contains("death OCL/FX/script"))
    );
    let mut removed = run.world.clone();
    let core = removed.core_mut().unwrap();
    core.destroy(2).unwrap();
    assert_eq!(
        core.construction_report().unwrap().players[&1].production,
        5
    );
    core.destroy(43).unwrap();
    let p = &core.construction_report().unwrap().players[&1];
    assert_eq!((p.production, p.built, p.spent), (0, 2, 1600));
}

#[test]
fn group_resume_pending_handoff_uses_last_builder_and_rejects_busy_target() {
    use rsage_sim::objects::{Message, MessageRecord};
    let Some(vfs) = vfs() else { return };
    let mut value: Value = serde_json::from_slice(
        &std::fs::read(root().join("scenarios/dozer-build-power.json")).unwrap(),
    )
    .unwrap();
    let mut second = value["objects"][0].clone();
    second["position"] = json!([350, 600, 0]);
    value["objects"].as_array_mut().unwrap().push(second);
    value["expect"] = json!([]);
    let path = root().join("target/construction-tests/group-resume.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    let mut w = rsage_scenario::load_with_vfs(vfs, &path).unwrap().initial;
    let queue = |w: &mut World, tick, message| {
        w.core_mut()
            .unwrap()
            .queue_message(MessageRecord {
                tick,
                player: 1,
                message,
            })
            .unwrap()
    };
    for _ in 0..400 {
        w.step(|_| {});
    }
    queue(&mut w, 400, Message::DoStop);
    for _ in 400..600 {
        w.step(|_| {});
    }
    queue(
        &mut w,
        600,
        Message::CreateSelectedGroup {
            new_group: true,
            objects: vec![1, 2],
        },
    );
    w.step(|_| {});
    queue(&mut w, 601, Message::ResumeConstruction { target: 3 });
    for _ in 601..603 {
        w.step(|_| {});
    }
    assert_eq!(
        w.core().unwrap().construction_report().unwrap().sites[&3].builder,
        2
    );
    for _ in 603..800 {
        w.step(|_| {});
    }
    let r = w.core().unwrap().construction_report().unwrap();
    assert!(!r.tasks.contains_key(&1));
    assert_eq!(r.sites[&3].builder, 2);
    queue(
        &mut w,
        800,
        Message::CreateSelectedGroup {
            new_group: true,
            objects: vec![1],
        },
    );
    w.step(|_| {});
    queue(&mut w, 801, Message::ResumeConstruction { target: 3 });
    for _ in 801..803 {
        w.step(|_| {});
    }
    assert_eq!(
        w.core().unwrap().construction_report().unwrap().sites[&3].builder,
        2
    );
    for _ in 803..1500 {
        w.step(|_| {});
    }
    let r = w.core().unwrap().construction_report().unwrap();
    assert_eq!(r.sites[&3].percent, -1.0);
    assert_eq!((r.players[&1].built, r.players[&1].spent), (1, 800));
}

#[test]
fn stock_default_armor_and_humvee_weapon_slots_project_from_the_catalog() {
    use rsage_sim::damage_types::DamageType as D;
    let Some(vfs) = vfs() else { return };
    let mut store = rsage_scenario::templates::Store::new(vfs).unwrap();
    let ranger = store
        .probe_definitions("AmericaInfantryRanger", true)
        .unwrap();
    assert_eq!(ranger.damage_type, D::SmallArms);
    assert_eq!(ranger.armor_table.0.len(), D::ALL.len());
    assert_eq!(ranger.armor_table.0[D::SmallArms as usize], 1.0);
    for (unit, kind, coefficient) in [
        ("AmericaVehicleDozer", D::SmallArms, 0.25),
        ("AmericaVehicleDozer", D::LandMine, 0.0),
        ("AmericaVehicleDozer", D::ArmorPiercing, 1.0),
        ("AmericaPowerPlant", D::SmallArms, 0.5),
        ("AmericaPowerPlant", D::ParticleBeam, 2.0),
        ("AmericaPowerPlant", D::ComancheVulcan, 0.5),
    ] {
        let t = store.load_unit(unit).unwrap();
        let a = t.default_armor.as_ref().unwrap();
        assert_eq!(a.0.len(), D::ALL.len());
        assert_eq!(a.0[kind as usize], coefficient, "{unit} {kind:?}");
    }
    let humvee = store.load_unit("AmericaVehicleHumvee").unwrap();
    let gun = humvee
        .definitions
        .as_ref()
        .expect("stock Humvee default gun must project");
    assert_eq!(gun.weapon, "HumveeGun");
    assert_eq!(gun.damage_type, D::ComancheVulcan);
    assert_eq!(
        (gun.damage, gun.range.as_ref().unwrap().attack_range),
        (10.0, 150.0)
    );
    let slots = gun.weapon_slots.as_ref().unwrap();
    let ranger_armor = &ranger.armor_table;
    assert_eq!(
        rsage_sim::weapon_set::choose(
            slots,
            rsage_sim::weapon_set::Target::Ground,
            ranger_armor,
            [true, true, true],
            rsage_sim::weapon_set::FROM_AI,
            &[],
        ),
        Some(0)
    );
    assert_eq!(
        rsage_sim::weapon_set::choose(
            slots,
            rsage_sim::weapon_set::Target::Air,
            ranger_armor,
            [true, true, true],
            rsage_sim::weapon_set::FROM_AI,
            &[],
        ),
        Some(1)
    );
    assert!(humvee.modules.iter().any(|m| matches!(
        &m.data,
        rsage_sim::objects::ModuleData::AiUpdate {
            turret: Some(_),
            ..
        }
    )));
    let mut catalog = rsage_assets::data::Catalog::load(vfs).unwrap();
    // Synthetic actor wrapper around stock HumveeGun and DozerArmor exercises
    // the independent normal definition projection.
    catalog.load_file(b"Object ArmorTest\nBody = ActiveBody body\nMaxHealth = 250\nInitialHealth = 250\nEnd\nWeaponSet\nConditions = None\nWeapon = PRIMARY HumveeGun\nEnd\nArmorSet\nConditions = None\nArmor = DozerArmor\nEnd\nGeometry = CYLINDER\nGeometryMajorRadius = 7\nEnd\n", "synthetic-armor.ini").unwrap();
    let store = rsage_scenario::templates::Store::from_catalog(catalog).unwrap();
    let d = store.probe_definitions("ArmorTest", true).unwrap();
    assert_eq!(d.damage_type, D::ComancheVulcan);
    assert_eq!(d.armor_table.adjust_damage(d.damage_type, d.damage), 2.5);
}

#[test]
fn map_scenarios_do_not_start_visible_ground_actors_below_terrain() {
    let Some(vfs) = vfs() else { return };
    let mut failures = vec![];
    let mut paths: Vec<_> = std::fs::read_dir(root().join("scenarios"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    for path in paths {
        let header: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        if !header["terrain"].is_object() {
            continue;
        }
        let prepared = rsage_scenario::load_with_vfs(vfs, &path).unwrap();
        let core = prepared.initial.core().unwrap();
        let terrain = core.terrain().unwrap();
        for object in core.objects() {
            let template = &core.templates()[object.template];
            if object.actor.player >= rsage_sim::objects::MAP_PLAYER_BASE
                || template.draw.is_none()
                || template.is_kind_of("AIRCRAFT")
            {
                continue;
            }
            let ground = terrain
                .sample(object.position[0], object.position[1])
                .unwrap()
                .height;
            if object.position[2] + 0.01 < ground {
                failures.push(format!(
                    "{}: {} #{} at ({:.1}, {:.1}) z={:.6}, ground={:.6}",
                    path.file_name().unwrap().to_string_lossy(),
                    template.name,
                    object.actor.id,
                    object.position[0],
                    object.position[1],
                    object.position[2],
                    ground
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} initial actors buried:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn produced_humvee_uses_its_turret_gun_against_stock_ground_victims() {
    let mut turret = BTreeMap::new();
    let Some(run) = play("humvee-turret-attack.json", |world| {
        if [500, 900, 1040, 1100].contains(&world.tick()) {
            let state = world
                .core()
                .unwrap()
                .object(5)
                .unwrap()
                .ai()
                .unwrap()
                .snapshot()
                .turret
                .unwrap();
            turret.insert(world.tick(), state);
        }
    }) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    let ranger: Vec<_> = run.events.iter().filter(|e| e.target == 3).collect();
    let structure: Vec<_> = run.events.iter().filter(|e| e.target == 4).collect();
    assert_eq!((ranger.len(), structure.len()), (18, 160));
    assert!(ranger.iter().all(|e| e.source == 5 && e.damage == 10.0));
    assert!(structure.iter().all(|e| e.source == 5 && e.damage == 5.0));
    assert!(run.events.iter().all(|e| !(850..=1050).contains(&e.tick)));
    assert_eq!(turret[&900].machine.current, Some(rsage_sim::turret::HOLD));
    assert_eq!(turret[&1040].machine.current, Some(rsage_sim::turret::IDLE));
    assert_eq!(turret[&1040].angle, 0.0);
    assert_eq!(
        run.world.core().unwrap().object(5).unwrap().actor.shots,
        178
    );

    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/humvee-turret-attack.json"))
            .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn crusader_shells_fly_and_splash_the_ranger_group_deterministically() {
    let mut max_flying = 0;
    let Some(run) = play("crusader-shell-attack.json", |world| {
        let core = world.core().unwrap();
        max_flying = max_flying.max(core.projectile_system().unwrap().flights().len());
    }) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // 17 shells: ARMOR_PIERCING 60 at 10% on the aimed Ranger every time, and on
    // two neighbors for the bursts that landed within 5 units of them.
    let hits = |target| run.events.iter().filter(|e| e.target == target).count();
    assert_eq!((hits(3), hits(4), hits(5), hits(6)), (17, 6, 6, 0));
    assert!(run.events.iter().all(|e| e.source == 7 && e.damage == 6.0));
    // One shell at a time (a 10-frame flight every 60 frames), all gone afterwards.
    assert_eq!(max_flying, 1);
    assert!(
        run.world
            .core()
            .unwrap()
            .projectile_system()
            .unwrap()
            .flights()
            .is_empty()
    );
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/crusader-shell-attack.json"))
            .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn crusader_shells_hit_their_victims_and_structures_on_contact_deterministically() {
    let mut shells = std::collections::BTreeSet::new();
    let Some(run) = play("crusader-structure-attack.json", |world| {
        let core = world.core().unwrap();
        shells.extend(core.projectile_system().unwrap().flights().keys().copied());
    }) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    let hits = |target| run.events.iter().filter(|e| e.target == target).count();
    // 18 shells, every one a hit: four destroy the 240-health Humvee, fourteen
    // the 800-health plant. The Humvee's own gun hits the Crusader meanwhile.
    assert_eq!((hits(4), hits(3)), (4, 14));
    assert!(
        run.events
            .iter()
            .filter(|e| e.source == 5)
            .all(|e| e.damage == 60.0)
    );
    assert!(run.events.iter().any(|e| e.source == 4 && e.target == 5));
    assert_eq!(shells.len(), 18);
    assert!(
        run.world
            .core()
            .unwrap()
            .projectile_system()
            .unwrap()
            .flights()
            .is_empty()
    );
    let vfs = vfs().unwrap();
    let prepared = rsage_scenario::load_with_vfs(
        vfs,
        &root().join("scenarios/crusader-structure-attack.json"),
    )
    .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn tomahawk_missiles_fly_their_states_and_destroy_the_plant_deterministically() {
    use rsage_sim::missile::State;
    let mut states = std::collections::BTreeMap::<u32, Vec<State>>::new();
    let mut peak = 0.0f32;
    let Some(run) = play("tomahawk-structure-attack.json", |world| {
        let core = world.core().unwrap();
        for (&id, m) in core.projectile_system().unwrap().missiles() {
            let seen = states.entry(id).or_default();
            if seen.last() != Some(&m.state) {
                seen.push(m.state);
            }
            let p = core.object(id).unwrap().position;
            let ground = core.terrain().unwrap().sample(p[0], p[1]).unwrap().height;
            peak = peak.max(p[2] - ground);
        }
    }) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // Six missiles, every one a 150-damage hit on the plant (none on the missiles).
    assert_eq!(run.events.len(), 6);
    assert!(run.events.iter().all(|e| e.target == 4 && e.source == 5));
    assert_eq!(states.len(), 6);
    for seen in states.values() {
        // The missile's first update (ignition) runs the frame after launch; it
        // touches the plant's box before the 10-unit lock distance, so it never
        // enters KILL, and KILL_SELF destroys it as it enters DEAD.
        assert_eq!(
            seen.as_slice(),
            [
                State::Launch,
                State::AttackNoTurn,
                State::Attack,
                State::KillSelf
            ],
            "{seen:?}"
        );
    }
    assert!((120.0..130.0).contains(&peak), "cruise height {peak}");
    let system = run.world.core().unwrap().projectile_system().unwrap();
    assert!(system.missiles().is_empty());
    let vfs = vfs().unwrap();
    let prepared = rsage_scenario::load_with_vfs(
        vfs,
        &root().join("scenarios/tomahawk-structure-attack.json"),
    )
    .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn a_tomahawk_missile_whose_target_vanishes_kills_itself_without_damage() {
    use rsage_sim::missile::State;
    let Some(vfs) = vfs() else { return };
    let path = root().join("scenarios/tomahawk-structure-attack.json");
    let mut world = rsage_scenario::load_with_vfs(vfs, &path).unwrap().initial;
    let mut events = vec![];
    for _ in 0..880 {
        world.step(|e| events.push(e));
    }
    let core = world.core_mut().unwrap();
    assert_eq!(core.missile(6).unwrap().state, State::Attack);
    // The plant disappears while the missile cruises toward it.
    core.destroy(4).unwrap();
    world.step(|e| events.push(e));
    let core = world.core().unwrap();
    assert_eq!(core.missile(6).unwrap().state, State::KillSelf);
    for _ in 0..3 {
        world.step(|e| events.push(e));
    }
    assert!(world.core().unwrap().object(6).is_none());
    assert!(events.is_empty());
}

#[test]
fn a_powered_patriot_kills_a_crusader_and_goes_dark_without_power_deterministically() {
    use rsage_sim::missile::State;
    let mut states = std::collections::BTreeMap::<u32, Vec<State>>::new();
    let Some(run) = play("patriot-base-defense.json", |world| {
        let core = world.core().unwrap();
        for (&id, m) in core.projectile_system().unwrap().missiles() {
            let seen = states.entry(id).or_default();
            if seen.last() != Some(&m.state) {
                seen.push(m.state);
            }
        }
    }) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // Sixteen missiles, all hits; none after the power plant is gone.
    let patriot: Vec<_> = run.events.iter().filter(|e| e.source == 2).collect();
    assert_eq!(patriot.len(), 16);
    assert!(
        patriot
            .iter()
            .all(|e| e.target == 3 && e.damage == 30.0 && e.tick < 600)
    );
    assert_eq!(states.len(), 16);
    // Tracking missiles lock 100 units out and fly the braking cheat into the tank.
    assert!(
        states.values().all(|s| s.contains(&State::Kill)),
        "{states:?}"
    );
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/patriot-base-defense.json"))
            .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn missile_defenders_track_vehicles_and_scatter_at_infantry_deterministically() {
    let (mut tracking, mut temporary) = (
        std::collections::BTreeSet::new(),
        std::collections::BTreeSet::new(),
    );
    let Some(run) = play("missile-defender-squad.json", |world| {
        let core = world.core().unwrap();
        for (&id, m) in core.projectile_system().unwrap().missiles() {
            if m.tracking {
                tracking.insert(id);
            }
            if m.ai.temporary.is_some() {
                temporary.insert(id);
            }
        }
    }) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // Vehicle shots track the Humvee; scattered infantry shots lock into a
    // temporary move toward their original aim point.
    assert!(run.events.iter().any(|e| e.target == 3 && e.damage == 20.0));
    assert!(!tracking.is_empty() && !temporary.is_empty());
    assert!(tracking.is_disjoint(&temporary));
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/missile-defender-squad.json"))
            .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn an_ambulance_heals_wounded_infantry_once_a_second_deterministically() {
    let mut health = vec![];
    let Some(run) = play("ambulance-healing.json", |world| {
        let core = world.core().unwrap();
        health.push(core.object(3).map_or(0.0, |o| o.actor.health));
    }) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // Every rise is one 4-point pulse (the last clamped at 100), at least 30 frames
    // after the previous one.
    let mut last = None;
    for (tick, pair) in health.windows(2).enumerate() {
        if pair[1] > pair[0] {
            assert!(pair[1] - pair[0] == 4.0 || pair[1] == 100.0, "tick {tick}");
            assert!(last.is_none_or(|l| tick - l >= 30), "tick {tick}");
            last = Some(tick);
        }
    }
    assert!(last.is_some());
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/ambulance-healing.json"))
            .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn ambulance_riders_leave_the_world_regenerate_and_exit_deterministically() {
    let (mut inside_frames, mut regen) = (0, vec![]);
    let Some(run) = play("ambulance-transport.json", |world| {
        let core = world.core().unwrap();
        if core.contained_by(2) == Some(1) {
            inside_frames += 1;
            // Out of the partition while riding.
            assert!(core.partition().unwrap().entry(2).is_none());
            regen.push(core.object(2).unwrap().actor.health);
        }
    }) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    assert!(inside_frames > 40);
    // HealthRegen%PerSec 25 of 100 health: 0.8333 per frame.
    assert!(
        regen
            .windows(2)
            .all(|w| w[1] == w[0] || ((w[1] - w[0]) - 100.0 * 25.0 / 100.0 / 30.0).abs() < 1e-3)
    );
    let core = run.world.core().unwrap();
    assert!(core.riders(1).is_empty());
    assert!(core.partition().unwrap().entry(2).is_some());
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/ambulance-transport.json"))
            .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn humvee_riders_fire_from_inside_and_die_with_it_deterministically() {
    let Some(run) = play("humvee-passengers.json", |_| {}) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // Riders' hits on the enemy Rangers, then 100% burned damage from their container.
    assert!(run.events.iter().any(|e| e.source == 2 && e.target == 4));
    let burned: Vec<_> = run
        .events
        .iter()
        .filter(|e| e.source == 1 && (e.target == 2 || e.target == 3))
        .collect();
    assert_eq!(burned.iter().map(|e| e.target).collect::<Vec<_>>(), [2, 3]);
    assert!(burned.iter().all(|e| e.died && e.damage == 180.0));
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/humvee-passengers.json"))
            .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn garrisoned_rangers_hold_a_bunker_deterministically() {
    let Some(run) = play("garrison-bunker.json", |_| {}) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // Garrisoned riders kill all three attackers; the attackers shoot the bunker.
    let killed: Vec<_> = run
        .events
        .iter()
        .filter(|e| e.died && [2, 3, 4].contains(&e.source))
        .map(|e| e.target)
        .collect();
    assert_eq!(killed, [5, 7, 6]);
    assert!(run.events.iter().any(|e| e.target == 1 && e.source >= 5));
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/garrison-bunker.json")).unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn airfield_comanche_lifts_off_deterministically() {
    let Some(run) = play("comanche-airfield.json", |_| {}) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/comanche-airfield.json"))
            .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn comanche_fires_missiles_and_cannon_from_the_air_deterministically() {
    let Some(run) = play("comanche-attack.json", |_| {}) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // SECONDARY anti-tank missiles hit the Crusader; the PRIMARY cannon the Rangers.
    let hits = |target: u32, damage: f32| {
        run.events
            .iter()
            .filter(|e| e.target == target && e.damage == damage)
            .count()
    };
    assert!(hits(2, 50.0) >= 8, "{}", hits(2, 50.0));
    assert!(hits(3, 6.0) >= 30, "{}", hits(3, 6.0));
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/comanche-attack.json")).unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn patriot_shoots_down_a_spiralling_comanche_deterministically() {
    let Some(run) = play("patriot-comanche.json", |_| {}) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // The killing blow on the Comanche is a Patriot missile.
    let kill = run.events.iter().find(|e| e.target == 3 && e.died).unwrap();
    assert_eq!(kill.tick, 327);
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/patriot-comanche.json"))
            .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn a_ranger_turns_to_face_its_victim_before_firing_deterministically() {
    // Ranger 1 starts facing east with its victim due west.
    let mut facing = None;
    let Some(run) = play("ranger-turn-to-aim.json", |world| {
        let core = world.core().unwrap();
        if core.tick() == 17 {
            facing = core.partition().and_then(|p| p.entry(1)).map(|e| e.angle);
        }
    }) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    let angle = facing.expect("Ranger 1 in the world");
    assert!(
        (angle.abs() - std::f32::consts::PI).abs() < 0.035,
        "{angle}"
    );
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/ranger-turn-to-aim.json"))
            .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn raptors_take_parking_spaces_and_taxi_from_their_hangars_deterministically() {
    let Some(run) = play("raptor-airfield.json", |_| {}) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // Each Raptor holds its space, whose door the airfield keeps open.
    let production = run.world.core().unwrap().production_report().unwrap();
    let parking = &production.parking[&1];
    assert_eq!(&parking.spaces[..2], &[(3, false), (4, false)]);
    assert!(parking.spaces[2..].iter().all(|s| *s == (0, false)));
    let doors = &production.queues[&1].doors;
    assert!(doors[0].hold_open && doors[1].hold_open && !doors[2].hold_open);
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/raptor-airfield.json")).unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn a_raptor_takes_off_from_its_runway_deterministically() {
    let mut runway_held = false;
    let Some(run) = play("raptor-takeoff.json", |world| {
        let p = &world.core().unwrap().production_report().unwrap().parking;
        runway_held |= p.get(&1).is_some_and(|p| p.runways[0].0 == 3);
    }) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // The Raptor held runway 1 during takeoff and released it; it keeps its space.
    assert!(runway_held);
    let parking = &run
        .world
        .core()
        .unwrap()
        .production_report()
        .unwrap()
        .parking[&1];
    assert_eq!(parking.runways[0], (0, 0, false));
    assert_eq!(parking.spaces[0], (3, false));
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/raptor-takeoff.json")).unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn crusaders_trade_shells_and_both_die_deterministically() {
    // Debris pieces and hulks exist after the wrecks blow apart, then vanish again.
    let mut pieces = (0, 0, 0);
    let Some(run) = play("crusader-duel.json", |world| {
        let core = world.core().unwrap();
        let debris = core
            .objects()
            .filter(|o| o.debris_model().is_some())
            .count();
        let others = core.objects().filter(|o| o.actor.id > 20).count();
        if debris > 0 && pieces.0 == 0 {
            pieces.0 = core.tick();
        }
        pieces.1 = pieces.1.max(debris);
        pieces.2 = pieces.2.max(others);
    }) else {
        return;
    };
    assert!(
        pieces.0 > 929 && pieces.1 >= 4 && pieces.2 > pieces.1,
        "{pieces:?}"
    );
    let core = run.world.core().unwrap();
    assert_eq!(core.objects().filter(|o| o.actor.id > 20).count(), 0);
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // Eight 60-damage shells each, the shells' own hit per victim.
    let hits = |target| run.events.iter().filter(|e| e.target == target).count();
    assert_eq!((hits(3), hits(4)), (8, 8));
    assert!(run.events.iter().all(|e| e.damage == 60.0));
    let death = |target| {
        run.events
            .iter()
            .find(|e| e.target == target && e.died)
            .map(|e| e.tick)
    };
    assert_eq!((death(4), death(3)), (Some(929), Some(930)));
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/crusader-duel.json")).unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn kills_promote_a_crusader_whose_shells_then_hit_harder_and_faster() {
    let Some(run) = play("crusader-veterancy.json", |_| {}) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    let on_last: Vec<_> = run.events.iter().filter(|e| e.target == 7).collect();
    // 66 = 60 x 110% (a veteran's DAMAGE bonus); floor(60 / 1.2) = 50-frame cadence.
    assert!(on_last.iter().all(|e| e.damage == 66.0));
    let ticks: Vec<u32> = on_last.iter().map(|e| e.tick).collect();
    assert_eq!(ticks, [1234, 1284, 1334, 1384]);
    // Before the promotion every shell does 60 on a 60-frame cadence.
    let early: Vec<_> = run
        .events
        .iter()
        .filter(|e| e.tick < 1176 && e.source == 8)
        .collect();
    assert!(!early.is_empty() && early.iter().all(|e| e.damage == 60.0));
    let world = run.world.core().unwrap();
    assert_eq!(world.veterancy_of(8), Some((250, 1)));
    assert_eq!(world.max_health_of(8), Some(480.0 * 1.2));
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/crusader-veterancy.json"))
            .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn attack_move_engages_targets_on_the_way_then_resumes_deterministically() {
    let mut states = std::collections::BTreeSet::new();
    let Some(run) = play("crusader-attack-move.json", |world| {
        let core = world.core().unwrap();
        if let Some(state) = core.object(6).and_then(|o| o.ai()).and_then(|a| a.state()) {
            states.insert(state);
        }
    }) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // The nested attack machine fights inside AI_ATTACK_MOVE_TO: the tank itself never
    // enters AI_ATTACK_OBJECT, and it ends idle at its destination.
    assert!(states.contains(&rsage_sim::ai::AI_ATTACK_MOVE_TO));
    assert!(!states.contains(&rsage_sim::ai::AI_ATTACK_OBJECT));
    let hits = |target| {
        run.events
            .iter()
            .filter(|e| e.source == 6 && e.target == target)
            .count()
    };
    // Four 60-damage shells kill each 240-health Humvee; the plant is never shot.
    assert_eq!((hits(4), hits(5), hits(3)), (4, 4, 0));
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/crusader-attack-move.json"))
            .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn a_guarding_crusader_kills_the_intruder_in_its_circle_and_returns_deterministically() {
    let mut states = std::collections::BTreeSet::new();
    let mut farthest: f32 = 0.0;
    let Some(run) = play("crusader-guard.json", |world| {
        let core = world.core().unwrap();
        if let Some(o) = core.object(6) {
            if let Some(state) = o.ai().and_then(|a| a.state()) {
                states.insert(state);
            }
            if core.tick() > 460 {
                farthest = farthest.max((o.position[0] - 600.0).hypot(o.position[1] - 520.0));
            }
        }
    }) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // The tank is in AI_GUARD throughout its nested attacks, leaves the post to shoot
    // the Humvee 215 units away, and never engages the one 445 units away.
    assert!(states.contains(&rsage_sim::ai::AI_GUARD));
    assert!(!states.contains(&rsage_sim::ai::AI_ATTACK_OBJECT));
    assert!(farthest > 40.0 && farthest < 270.0, "{farthest}");
    let hits = |source, target| {
        run.events
            .iter()
            .filter(|e| e.source == source && e.target == target)
            .count()
    };
    assert_eq!((hits(6, 4), hits(6, 5)), (4, 0));
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/crusader-guard.json")).unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn losing_the_last_victory_building_defeats_a_player_and_kills_the_rest_deterministically() {
    // The plant's death spreads debris pieces and two Ranger survivors for the dying
    // player, and the victory check kills those survivors in the same frame.
    let mut aftermath = None;
    let Some(run) = play("crusader-victory.json", |world| {
        let core = world.core().unwrap();
        if core.tick() == 1372 {
            let debris = core
                .objects()
                .filter(|o| o.debris_model().is_some())
                .count();
            let rangers: Vec<_> = core
                .objects()
                .filter(|o| core.templates()[o.template].name == "AmericaInfantryRanger")
                .map(|o| (o.actor.player, o.actor.health))
                .collect();
            aftermath = Some((debris, rangers));
        }
    }) else {
        return;
    };
    let (debris, rangers) = aftermath.unwrap();
    assert!(debris >= 40, "{debris}");
    assert_eq!(rangers, [(2, 0.0), (2, 0.0)]);
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    let report = run.world.core().unwrap().victory_report().unwrap();
    assert_eq!(report.defeated, [(2, 1370)]);
    assert_eq!(report.end_frame, Some(1370));
    assert_eq!(report.winners, [1]);
    // The defeated side's Humvee died in the same frame, without a killer's credit.
    let death = run
        .events
        .iter()
        .find(|e| e.target == 3 && e.died)
        .map(|e| e.tick);
    assert_eq!(death, Some(1370));
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/crusader-victory.json"))
            .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn selling_a_plant_counts_down_refunds_half_and_frees_the_footprint_deterministically() {
    let mut sold_ticks = vec![];
    let Some(run) = play("dozer-sell.json", |w| {
        let core = w.core().unwrap();
        if !core.selling().is_empty() {
            sold_ticks.push(w.tick());
        }
        // A sold structure is unselectable.
        if (1202..1381).contains(&w.tick()) {
            assert!(!core.selection(1).contains(&2));
        }
    }) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    // Sold at 1201, destroyed at 1380: no death explosion, so no debris objects exist.
    assert_eq!((sold_ticks[0], *sold_ticks.last().unwrap()), (1202, 1380));
    let core = run.world.core().unwrap();
    assert!(core.objects().all(|o| o.debris_model().is_none()));
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/dozer-sell.json")).unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn a_dozer_repairs_on_order_and_one_dozer_heals_a_building_at_a_time() {
    use rsage_sim::objects::{Message, MessageRecord};
    let Some(vfs) = vfs() else { return };
    let mut value: Value =
        serde_json::from_slice(&std::fs::read(root().join("scenarios/dozer-repair.json")).unwrap())
            .unwrap();
    // Far from the plant (beyond BoredRange): only an order sends it.
    value["objects"][0]["position"] = json!([355, 505, 40]);
    value["expect"] = json!([]);
    let path = root().join("target/construction-tests/repair-order.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    let mut w = rsage_scenario::load_with_vfs(vfs, &path).unwrap().initial;
    let queue = |w: &mut World, tick, message| {
        w.core_mut()
            .unwrap()
            .queue_message(MessageRecord {
                tick,
                player: 1,
                message,
            })
            .unwrap()
    };
    let mut healed = None;
    for tick in 0..900 {
        if tick == 500 {
            queue(
                &mut w,
                tick,
                Message::CreateSelectedGroup {
                    new_group: true,
                    objects: vec![1],
                },
            );
            queue(&mut w, tick, Message::DoRepair { target: 2 });
        }
        w.step(|_| {});
        let core = w.core().unwrap();
        if tick == 499 {
            assert_eq!(core.object(2).unwrap().actor.health, 715.0);
            assert!(core.construction_report().unwrap().tasks.is_empty());
        }
        if tick > 500 && core.object(2).unwrap().actor.health == 800.0 && healed.is_none() {
            healed = Some(tick);
        }
    }
    // 85 health at 16 health/s after the dozer drives over.
    let healed = healed.expect("repaired");
    assert!((500 + 150..900).contains(&healed), "{healed}");
}

#[test]
fn composite_armor_research_upgrades_existing_and_new_crusaders_deterministically() {
    let Some(run) = play("upgrade-composite-armor.json", |_| {}) else {
        return;
    };
    assert!(run.assertions);
    assert!(run.checker.outcomes.iter().all(|o| o.passed == Some(true)));
    let core = run.world.core().unwrap();
    let state = core.upgrades_of(1).unwrap();
    assert!(state.completed.contains("Upgrade_AmericaCompositeArmor"));
    assert!(state.in_production.is_empty());
    // Two MaxHealthUpgrade modules of +100 each, ADD_CURRENT_HEALTH_TOO.
    assert_eq!(core.max_health_of(4), Some(680.0));
    assert_eq!(core.max_health_of(5), Some(680.0));
    let vfs = vfs().unwrap();
    let prepared =
        rsage_scenario::load_with_vfs(vfs, &root().join("scenarios/upgrade-composite-armor.json"))
            .unwrap();
    let mut first = prepared.initial;
    let mut replay = first.clone();
    for tick in 0..prepared.scenario.tick_limit {
        first.step(|_| {});
        replay.step(|_| {});
        assert_eq!(first.checksum(), replay.checksum(), "tick {tick}");
    }
}

#[test]
fn a_cancelled_upgrade_is_refunded_and_can_be_queued_again() {
    use rsage_sim::objects::{Message, MessageRecord};
    let Some(vfs) = vfs() else { return };
    let mut value: Value = serde_json::from_slice(
        &std::fs::read(root().join("scenarios/upgrade-composite-armor.json")).unwrap(),
    )
    .unwrap();
    value["expect"] = json!([]);
    let path = root().join("target/construction-tests/upgrade-cancel.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    let mut w = rsage_scenario::load_with_vfs(vfs, &path).unwrap().initial;
    let queue = |w: &mut World, tick, message| {
        w.core_mut()
            .unwrap()
            .queue_message(MessageRecord {
                tick,
                player: 1,
                message,
            })
            .unwrap()
    };
    for tick in 0..400 {
        if tick == 100 {
            queue(
                &mut w,
                tick,
                Message::CreateSelectedGroup {
                    new_group: true,
                    objects: vec![3],
                },
            );
            queue(
                &mut w,
                tick,
                Message::CancelUpgrade {
                    upgrade: "Upgrade_AmericaCompositeArmor".into(),
                },
            );
        }
        w.step(|_| {});
        let core = w.core().unwrap();
        let money = core.construction_report().unwrap().players[&1].money;
        let queued = core.production_report().unwrap().queues[&3].entries.len();
        match tick {
            99 => assert_eq!((money, queued), (2100, 1)),
            100 => {
                // $2000 back; the Crusader's $900 is still spent.
                assert_eq!((money, queued), (4100, 0));
                assert!(core.upgrades_of(1).unwrap().in_production.is_empty());
            }
            _ => {}
        }
    }
    // Queued again after the cancel: charged again.
    queue(
        &mut w,
        400,
        Message::CreateSelectedGroup {
            new_group: true,
            objects: vec![3],
        },
    );
    queue(
        &mut w,
        400,
        Message::QueueUpgrade {
            upgrade: "Upgrade_AmericaCompositeArmor".into(),
        },
    );
    w.step(|_| {});
    let core = w.core().unwrap();
    assert_eq!(core.construction_report().unwrap().players[&1].money, 2100);
    assert!(
        core.upgrades_of(1)
            .unwrap()
            .in_production
            .contains("Upgrade_AmericaCompositeArmor")
    );
}
