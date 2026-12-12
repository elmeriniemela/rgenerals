//! Campaign walkthroughs (milestone 8): a human player's orders, chosen from the
//! mission's scripts and objectives, play a Campaign.ini mission to its victory
//! script. The player selects units the way a player would (by kind and place, as
//! the world shows them), so produced units need no fixed IDs.
//! Skips without the local content profile.
use crate::common::vfs;
use rsage_compat::numeric::hypot;
use rsage_scenario::World;
use rsage_sim::objects::{Message, MessageRecord};
use serde_json::json;

const HUMAN: u32 = 1002;

fn mission(map: &str, difficulty: &str) -> Option<World> {
    let vfs = vfs()?;
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "content_fingerprint": vfs.fingerprint, "seed": 1, "tick_limit": 1_000_000,
        "terrain": {"map": map, "active_boundary": 0},
        "map_objects": true, "map_sides": true, "difficulty": difficulty,
        "objects": [], "messages": [],
    });
    Some(rsage_scenario::load_value(vfs, scenario).unwrap().initial)
}

fn flag(w: &World, name: &str) -> bool {
    let e = w.core().script_engine().unwrap();
    e.flags.iter().any(|(n, v)| n == name && *v)
}

fn area_contains(w: &World, area: &str, p: [f32; 3]) -> bool {
    let core = w.core();
    let a = core
        .trigger_areas()
        .unwrap()
        .iter()
        .find(|a| a.name == area)
        .unwrap();
    a.contains([p[0] as i32, p[1] as i32])
}

/// The human's living, selectable units of `kind` that ride in nothing.
fn army(w: &World, kind: &str) -> Vec<u32> {
    let core = w.core();
    core.objects()
        .filter(|o| {
            let t = &core.templates()[o.template];
            o.actor.player == HUMAN
                && o.actor.health > 0.0
                && t.is_kind_of(kind)
                && t.is_kind_of("SELECTABLE")
                && !t.is_kind_of("AIRCRAFT")
                && core.contained_by(o.actor.id).is_none()
                && core.team_name(o.actor.id) != Some("Sentries")
        })
        .map(|o| o.actor.id)
        .collect()
}

fn message(value: serde_json::Value) -> Message {
    serde_json::from_value(value).unwrap()
}

fn select(objects: &[u32]) -> Message {
    message(json!({"type": "create_selected_group", "new_group": true, "objects": objects}))
}

/// The mean position of `ids`.
fn center(w: &World, ids: &[u32]) -> [f32; 3] {
    let core = w.core();
    let mut sum = [0.0; 3];
    for id in ids {
        let p = core.object(*id).unwrap().position;
        (0..3).for_each(|i| sum[i] += p[i] / ids.len() as f32);
    }
    sum
}

/// One step of a walkthrough: once `ready`, the player gives `orders` (one per
/// frame, as clicks are), and the next step waits.
struct Step {
    name: &'static str,
    ready: fn(&World) -> bool,
    orders: fn(&World) -> Vec<Message>,
    /// Give the orders again every this many frames until the next step is ready.
    repeat: Option<u32>,
}

/// Plays `steps` in order (a step may repeat its orders every `repeat` frames while
/// its successor is not ready) until `done`, failing past `limit` with the state.
fn walk(
    w: &mut World,
    steps: &[Step],
    done: fn(&World) -> bool,
    limit: u32,
) -> Vec<(u32, &'static str)> {
    let mut log = vec![];
    let mut next = 0;
    let mut pending: Vec<Message> = vec![];
    let mut issued = 0;
    while !done(w) {
        assert!(
            w.tick() < limit,
            "stalled after {:?} at {}; boundaries {:?}",
            log.last(),
            w.tick(),
            w.core().boundaries()
        );
        let input = !w.core().script_engine().unwrap().ending.input_disabled;
        if input && pending.is_empty() {
            if next < steps.len() && (steps[next].ready)(w) {
                log.push((w.tick(), steps[next].name));
                pending = (steps[next].orders)(w);
                next += 1;
                issued = w.tick();
            } else if let Some(every) = next.checked_sub(1).and_then(|s| steps[s].repeat)
                && w.tick() >= issued + every
            {
                pending = (steps[next - 1].orders)(w);
                issued = w.tick();
            }
            pending.reverse();
        }
        if input && let Some(message) = pending.pop() {
            let record = MessageRecord {
                tick: w.tick(),
                player: HUMAN,
                message,
            };
            w.core_mut().queue_message(record).unwrap();
        }
        w.step(|_| {});
    }
    log
}

fn named(w: &World, name: &str) -> Option<u32> {
    w.core().object_named(name)
}

fn of_unit(w: &World, unit: &str) -> u32 {
    let core = w.core();
    core.objects()
        .find(|o| o.actor.player == HUMAN && core.templates()[o.template].name == unit)
        .unwrap()
        .actor
        .id
}

/// `player`'s living selectable objects in `area`, nearest to `from` first.
fn targets_in(w: &World, player: u32, area: &str, from: [f32; 3], structures: bool) -> Vec<u32> {
    let core = w.core();
    let mut found: Vec<(f32, u32)> = core
        .objects()
        .filter(|o| {
            let t = &core.templates()[o.template];
            o.actor.player == player
                && o.actor.health > 0.0
                && t.is_kind_of(if structures {
                    "STRUCTURE"
                } else {
                    "SELECTABLE"
                })
                && area_contains(w, area, o.position)
        })
        .map(|o| {
            (
                hypot(o.position[0] - from[0], o.position[1] - from[1]),
                o.actor.id,
            )
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, id)| id).collect()
}

fn attack_nearest(
    w: &World,
    units: Vec<u32>,
    player: u32,
    area: &str,
    structures: bool,
) -> Vec<Message> {
    if units.is_empty() {
        return vec![];
    }
    let from = center(w, &units);
    match targets_in(w, player, area, from, structures).first() {
        Some(&target) => vec![
            select(&units),
            message(json!({"type": "do_attack_object", "target": target})),
        ],
        None => vec![],
    }
}

fn fighters(w: &World) -> Vec<u32> {
    let mut units = army(w, "VEHICLE");
    units.extend(army(w, "INFANTRY"));
    units
}

/// Source-derived walkthrough of the first USA mission (md_usa01, Easy), following its
/// scripts' objectives: once the intro hands over control the player builds tanks
/// and Rangers, clears GLA_Forces from Train_Depot_Area (Player Succeeds), boards
/// the train cars until neither has a free slot (Check the Train), rides to the launch
/// facility (Braked: Mission_Phase_Three) and destroys every GLA_Forces_LF structure
/// in Launch_Facility_Area (Mission Win Condition). The MOAB cinematic then sets
/// EXIT_THIS_MONKEY and the Win/Loss scripts reach VICTORY.
#[test]
fn usa01_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_usa01/md_usa01.map", "easy") else {
        return;
    };
    const LF: u32 = 1007;
    let steps = [
        Step {
            name: "build up",
            repeat: None,
            ready: |w| flag(w, "INTRO_DONE"),
            orders: |w| {
                let factory = of_unit(w, "AmericaWarFactory");
                let barracks = of_unit(w, "AmericaBarracks");
                let mut m = vec![select(&[factory])];
                for (i, unit) in [
                    "AmericaTankCrusader",
                    "AmericaTankCrusader",
                    "AmericaTankCrusader",
                    "AmericaTankCrusader",
                    "AmericaTankPaladin",
                    "AmericaTankPaladin",
                ]
                .iter()
                .enumerate()
                {
                    m.push(message(
                        json!({"type": "queue_unit_create", "unit": unit, "production_id": i + 1}),
                    ));
                }
                m.push(message(json!({"type": "set_rally_point", "object": factory, "position": [1500.0, 1900.0, 16.0]})));
                m.push(select(&[barracks]));
                for i in 0..6 {
                    m.push(message(json!({"type": "queue_unit_create", "unit": "AmericaInfantryRanger", "production_id": 10 + i})));
                }
                m.push(message(json!({"type": "set_rally_point", "object": barracks, "position": [2000.0, 900.0, 16.0]})));
                m
            },
        },
        Step {
            name: "stage",
            repeat: None,
            ready: |_| true,
            orders: |w| {
                vec![
                    select(&army(w, "VEHICLE")),
                    message(json!({"type": "do_move_to", "position": [1500.0, 1900.0, 16.0]})),
                ]
            },
        },
        Step {
            name: "assault the depot",
            repeat: None,
            ready: |w| {
                let staged = army(w, "VEHICLE")
                    .iter()
                    .filter(|&&id| {
                        let p = w.core().object(id).unwrap().position;
                        hypot(p[0] - 1500.0, p[1] - 1900.0) < 400.0
                    })
                    .count();
                staged >= 10 || w.tick() > 7000
            },
            orders: |w| {
                vec![
                    select(&army(w, "VEHICLE")),
                    message(
                        json!({"type": "do_attack_move_to", "position": [900.0, 2100.0, 16.0]}),
                    ),
                ]
            },
        },
        Step {
            name: "clear the depot",
            repeat: Some(120),
            ready: |_| true,
            orders: |w| attack_nearest(w, army(w, "VEHICLE"), 1003, "Train_Depot_Area", false),
        },
        Step {
            name: "infantry to the depot",
            repeat: None,
            ready: |w| flag(w, "Train_Depot_Secured"),
            orders: |w| {
                vec![
                    select(&army(w, "INFANTRY")),
                    message(json!({"type": "do_move_to", "position": [900.0, 2100.0, 16.0]})),
                ]
            },
        },
        Step {
            name: "board the train",
            repeat: Some(90),
            ready: |w| {
                named(w, "The_Train").is_some_and(|t| {
                    area_contains(w, "Train_Depot_Area", w.core().object(t).unwrap().position)
                })
            },
            orders: |w| {
                let car = ["TrainCar1", "TrainCar2"]
                    .into_iter()
                    .filter_map(|n| named(w, n))
                    .find(|&c| w.core().contain_free_slots(c).unwrap_or(0) > 0);
                let Some(car) = car else { return vec![] };
                let units = fighters(w);
                if units.is_empty() {
                    return vec![];
                }
                vec![
                    select(&units),
                    message(json!({"type": "enter", "target": car})),
                ]
            },
        },
        Step {
            name: "storm the launch facility",
            repeat: None,
            ready: |w| flag(w, "Mission_Phase_Three"),
            orders: |w| {
                vec![
                    select(&fighters(w)),
                    message(
                        json!({"type": "do_attack_move_to", "position": [631.0, 705.0, 109.0]}),
                    ),
                ]
            },
        },
        Step {
            name: "destroy the facility",
            repeat: Some(120),
            ready: |_| true,
            orders: |w| attack_nearest(w, fighters(w), LF, "Launch_Facility_Area", true),
        },
    ];
    let log = walk(
        &mut w,
        &steps,
        |w| {
            matches!(
                w.core().script_engine().unwrap().ending.window,
                Some((rsage_sim::scripts::Outcome::Victory, _))
            )
        },
        60_000,
    );
    eprintln!("{log:?}");
    assert!(flag(&w, "EXIT_THIS_MONKEY"));
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
}
