//! Campaign walkthroughs (milestone 8): a human player's orders, chosen from the
//! mission's scripts and objectives, play a Campaign.ini mission to its victory
//! script. The player selects units the way a player would (by kind and place, as
//! the world shows them), so produced units need no fixed IDs.
//! Skips without the local game data.
use crate::common::vfs;
use rsage_compat::numeric::hypot;
use rsage_scenario::World;
use rsage_sim::objects::{Message, MessageRecord};
use serde_json::json;

/// The mission's human player.
fn human(w: &World) -> u32 {
    w.core().local_player().unwrap()
}

fn mission(map: &str, difficulty: &str) -> Option<World> {
    let vfs = vfs()?;
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": 1_000_000,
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
    let human = human(w);
    core.objects()
        .filter(|o| {
            let t = &core.templates()[o.template];
            o.actor.player == human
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
            "stalled after {:?} at {}; boundaries {:?}; pending {} ending {:?}",
            log.last(),
            w.tick(),
            w.core().boundaries(),
            pending.len(),
            w.core().script_engine().unwrap().ending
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
                player: human(w),
                message,
            };
            w.core_mut().queue_message(record).unwrap();
        }
        w.step(|_| {});
    }
    log
}

/// The campaign's next mission loads and plays its first second without a boundary.
fn next_mission_starts(map: &str) {
    let mut w = mission(map, "easy").unwrap();
    while w.tick() < 30 {
        w.step(|_| {});
    }
    assert!(
        w.core().boundaries().is_empty(),
        "{map}: {:?}",
        w.core().boundaries()
    );
}

fn named(w: &World, name: &str) -> Option<u32> {
    w.core().object_named(name)
}

fn of_unit(w: &World, unit: &str) -> u32 {
    let core = w.core();
    let human = human(w);
    core.objects()
        .find(|o| o.actor.player == human && core.templates()[o.template].name == unit)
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
    next_mission_starts("maps/md_usa02/md_usa02.map");
}

/// A legal site for `unit` from `dozer` nearest `near`, as a player slides the
/// placement preview until it turns green.
fn site(w: &World, dozer: u32, unit: &str, near: [f32; 2]) -> Option<[f32; 3]> {
    for r in 0..12 {
        for k in 0..(8 * r).max(1) {
            let a = k as f32 * std::f32::consts::TAU / (8 * r).max(1) as f32;
            let p = [
                near[0] + 40.0 * r as f32 * rsage_compat::numeric::cos(a),
                near[1] + 40.0 * r as f32 * rsage_compat::numeric::sin(a),
                0.0,
            ];
            if w.core().placement_legal(dozer, unit, p, 0.0) {
                return Some(p);
            }
        }
    }
    None
}

/// The human's finished structure of `unit`.
fn built(w: &World, unit: &str) -> Option<u32> {
    all_built(w, unit).first().copied()
}

/// The human's finished structures of `unit`.
fn all_built(w: &World, unit: &str) -> Vec<u32> {
    let core = w.core();
    let human = human(w);
    core.objects()
        .filter(|o| {
            o.actor.player == human
                && o.actor.health > 0.0
                && core.templates()[o.template].name == unit
                && core.construction_percent(o.actor.id) < 0.0
        })
        .map(|o| o.actor.id)
        .collect()
}

/// The human's first dozer with a legal site for `unit` near `near` builds it there,
/// idle dozers before busy ones (such as a gathering worker).
fn construct(w: &World, unit: &str, near: [f32; 2]) -> Vec<Message> {
    let mut dozers = army(w, "DOZER");
    dozers.sort_by_key(|&d| !idle(w, d));
    let Some((dozer, site)) = dozers
        .into_iter()
        .find_map(|d| site(w, d, unit, near).map(|p| (d, p)))
    else {
        return vec![];
    };
    vec![
        select(&[dozer]),
        message(json!({"type": "dozer_construct", "unit": unit, "position": site, "angle": 0.0})),
    ]
}

/// The human's units able to fight, aircraft included.
fn strike_force(w: &World) -> Vec<u32> {
    let core = w.core();
    let human = human(w);
    core.objects()
        .filter(|o| {
            let t = &core.templates()[o.template];
            o.actor.player == human
                && o.actor.health > 0.0
                && t.is_kind_of("SELECTABLE")
                && (t.is_kind_of("VEHICLE") || t.is_kind_of("INFANTRY"))
                && !t.is_kind_of("DOZER")
                && !t.is_kind_of("HARVESTER")
                && !t.is_kind_of("TRANSPORT")
                && core.contained_by(o.actor.id).is_none()
                && !core
                    .team_name(o.actor.id)
                    .is_some_and(|t| t.starts_with("Truck"))
        })
        .map(|o| o.actor.id)
        .collect()
}

/// Source-derived walkthrough of the second USA mission (md_usa02, Easy), following
/// its scripts' objectives: once the intro hands over control the player's Rangers,
/// Burton and sentry drones (and each reinforcement wave) clear the road to the
/// Warehouse Lot of the GLA technicals and the Warehouse Guards, so a convoy truck
/// reaches it (Trucks to Warehouse). The dozer that then arrives builds a power
/// plant, supply center and war factory; once twelve Crusaders stand they destroy
/// every GLA_attackers 'GLA_Buildings' structure (Start Win Sequence), and the Win
/// counter reaches VICTORY.
#[test]
fn usa02_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_usa02/md_usa02.map", "easy") else {
        return;
    };
    let steps = [
        Step {
            name: "secure the road",
            repeat: Some(600),
            ready: |w| flag(w, "INTRO_DONE"),
            orders: |w| {
                vec![
                    select(&strike_force(w)),
                    message(
                        json!({"type": "do_attack_move_to", "position": [2350.0, 2050.0, 11.0]}),
                    ),
                ]
            },
        },
        Step {
            name: "command the base",
            repeat: Some(300),
            ready: |w| flag(w, "Trucks to Warehouse"),
            orders: |w| {
                let plan = usa_plan([560.0, 1150.0], [430.0, 1250.0], [600.0, 1500.0]);
                command_base(
                    w,
                    strike_force(w),
                    [650.0, 1300.0, 26.0],
                    &plan,
                    1006,
                    (12, 6),
                )
            },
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
        70_000,
    );
    eprintln!("{log:?}");
    assert!(flag(&w, "Trucks to Warehouse"));
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
    next_mission_starts("maps/md_usa03/md_usa03.map");
}

/// The human's money.
fn money(w: &World) -> u32 {
    let report = w.core().construction_report().unwrap();
    report.players.get(&human(w)).map_or(0, |p| p.money)
}

/// The human's Chinooks within reach of `center` (the reinforcement transports
/// wait off the map).
fn supply_chinooks(w: &World, center: u32) -> usize {
    let core = w.core();
    let c = core.object(center).unwrap().position;
    core.objects()
        .filter(|o| {
            o.actor.player == human(w)
                && o.actor.health > 0.0
                && core.templates()[o.template].name == "AmericaVehicleChinook"
                && hypot(o.position[0] - c[0], o.position[1] - c[1]) < 600.0
        })
        .count()
}

/// The queue length of `producer`.
fn queued(w: &World, producer: u32) -> usize {
    w.core()
        .production_report()
        .and_then(|p| p.queues.get(&producer))
        .map_or(0, |q| q.entries.len())
}

/// A building of a base plan: its template, the building it needs first, where it
/// goes and the money a player keeps for it.
type Plan = [(&'static str, Option<&'static str>, [f32; 2], u32)];

/// The usual USA opening: power plant, supply center by the supplies, war factory.
fn usa_plan(
    power: [f32; 2],
    supply: [f32; 2],
    factory: [f32; 2],
) -> [(&'static str, Option<&'static str>, [f32; 2], u32); 3] {
    [
        ("AmericaPowerPlant", None, power, 800),
        (
            "AmericaSupplyCenter",
            Some("AmericaPowerPlant"),
            supply,
            2000,
        ),
        (
            "AmericaWarFactory",
            Some("AmericaSupplyCenter"),
            factory,
            2000,
        ),
    ]
}

/// An idle dozer resumes an unfinished building; otherwise the human's dozer builds
/// the first missing building of `plan` (a template listed twice is wanted twice)
/// whose prerequisite stands, once the money for it is there.
fn build_base(w: &World, plan: &Plan) -> Vec<Message> {
    let count = |unit: &str| {
        let core = w.core();
        core.objects()
            .filter(|o| {
                o.actor.player == human(w)
                    && o.actor.health > 0.0
                    && core.templates()[o.template].name == unit
            })
            .count()
    };
    let core = w.core();
    let unfinished = core.objects().find(|o| {
        o.actor.player == human(w)
            && o.actor.health > 0.0
            && core.construction_percent(o.actor.id) >= 0.0
    });
    if let Some(site) = unfinished
        && let Some(&dozer) = army(w, "DOZER").iter().find(|&&d| idle(w, d))
    {
        return vec![
            select(&[dozer]),
            message(json!({"type": "resume_construction", "target": site.actor.id})),
        ];
    }
    let wanted = |i: usize| plan[..=i].iter().filter(|e| e.0 == plan[i].0).count();
    match (0..plan.len()).find(|&i| {
        let (unit, needs, _, cost) = plan[i];
        // The plan's cost is at least what the player pays (build_cost_of).
        let pays = core
            .templates()
            .iter()
            .position(|t| t.name == unit)
            .map_or(0, |t| core.build_cost_of(human(w), t).max(0) as u32);
        count(unit) < wanted(i)
            && needs.is_none_or(|n| built(w, n).is_some())
            && money(w) >= cost.max(pays)
    }) {
        Some(i) => construct(w, plan[i].0, plan[i].2),
        None => vec![],
    }
}

/// The player builds `plan` with the dozer, buys two more supply Chinooks, keeps the
/// factory making Crusaders and holds the army at `base` until `assault` stand, then
/// sends it against `enemy`'s base buildings while `hold` or more remain.
fn command_base(
    w: &World,
    force: Vec<u32>,
    base: [f32; 3],
    plan: &Plan,
    enemy: u32,
    (assault, hold): (usize, usize),
) -> Vec<Message> {
    let mut m = build_base(w, plan);
    if let Some(center) = built(w, "AmericaSupplyCenter")
        && supply_chinooks(w, center) < 3
        && queued(w, center) == 0
        && money(w) >= 1200
        && built(w, "AmericaWarFactory").is_some()
    {
        m.push(select(&[center]));
        m.push(message(json!({"type": "queue_unit_create", "unit": "AmericaVehicleChinook", "production_id": w.tick()})));
    }
    let mut cash = money(w);
    for (k, factory) in all_built(w, "AmericaWarFactory").into_iter().enumerate() {
        if queued(w, factory) < 2 && cash >= 900 {
            cash -= 900;
            m.push(select(&[factory]));
            m.push(message(json!({"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": w.tick() + 1 + k as u32})));
        }
    }
    let tanks = force
        .iter()
        .filter(|&&id| {
            w.core().templates()[w.core().object(id).unwrap().template].name
                == "AmericaTankCrusader"
        })
        .count();
    let away = !force.is_empty() && {
        let c = center(w, &force);
        hypot(c[0] - base[0], c[1] - base[1]) > 1200.0
    };
    if tanks >= assault || (away && tanks >= hold) {
        m.extend(attack_buildings(w, &force, enemy));
    } else if !force.is_empty() {
        m.push(select(&force));
        m.push(message(
            json!({"type": "do_attack_move_to", "position": base}),
        ));
    }
    m
}

/// `units` attack-move on `player`'s structure of the mission's 'GLA_Buildings' list
/// nearest their center, and attack it once any of them is within 400.
fn attack_buildings(w: &World, units: &[u32], player: u32) -> Vec<Message> {
    const LIST: [&str; 12] = [
        "FakeGLAArmsDealer",
        "FakeGLABarracks",
        "FakeGLABlackMarket",
        "FakeGLACommandCenter",
        "FakeGLASupplyStash",
        "GLAArmsDealer",
        "GLABarracks",
        "GLABlackMarket",
        "GLACommandCenter",
        "GLAPalace",
        "GLAScudStorm",
        "GLASupplyStash",
    ];
    if units.is_empty() {
        return vec![];
    }
    let from = center(w, units);
    let core = w.core();
    let target = core
        .objects()
        .filter(|o| {
            o.actor.player == player
                && o.actor.health > 0.0
                && LIST.contains(&core.templates()[o.template].name.as_str())
        })
        .min_by(|a, b| {
            let d = |p: [f32; 3]| hypot(p[0] - from[0], p[1] - from[1]);
            d(a.position).total_cmp(&d(b.position))
        });
    match target {
        Some(t)
            if units.iter().any(|&id| {
                let q = core.object(id).unwrap().position;
                hypot(t.position[0] - q[0], t.position[1] - q[1]) < 400.0
            }) =>
        {
            vec![
                select(units),
                message(json!({"type": "do_attack_object", "target": t.actor.id})),
            ]
        }
        Some(t) => vec![
            select(units),
            message(json!({"type": "do_attack_move_to", "position": t.position})),
        ],
        None => vec![],
    }
}

/// The human's armed enemies within `r` of `p`.
fn enemies_near(w: &World, p: [f32; 3], r: f32) -> Vec<(u32, [f32; 3])> {
    let core = w.core();
    let human = human(w);
    core.objects()
        .filter(|o| {
            let t = &core.templates()[o.template];
            o.actor.health > 0.0
                && core.player_relationship(human, o.actor.player)
                    == rsage_sim::players::Relationship::Enemies
                && t.weapon_sets.iter().any(|s| s.definitions.is_some())
                && core.contained_by(o.actor.id).is_none()
                && hypot(o.position[0] - p[0], o.position[1] - p[1]) < r
        })
        .map(|o| (o.actor.id, o.position))
        .collect()
}

/// The squad (Burton excepted) attack-moves on the first living building of `names`
/// while Burton, once idle, plants timed charges on it.
fn raze(w: &World, names: &[&str]) -> Vec<Message> {
    let Some(target) = names
        .iter()
        .filter_map(|n| named(w, n))
        .find(|&id| w.core().object(id).is_some_and(|o| o.actor.health > 0.0))
    else {
        return vec![];
    };
    let p = w.core().object(target).unwrap().position;
    let burton = named(w, "Burton");
    let squad: Vec<u32> = strike_force(w)
        .into_iter()
        .filter(|&id| Some(id) != burton)
        .collect();
    let mut m = vec![
        select(&squad),
        message(json!({"type": "do_attack_move_to", "position": p})),
    ];
    if let Some(burton) = burton.filter(|&b| idle(w, b)) {
        // Idle beside the target, he has just planted his charges: he steps back out of
        // the blast (the building's death takes him with it).
        let b = w.core().object(burton).unwrap().position;
        let (dx, dy) = (b[0] - p[0], b[1] - p[1]);
        let d = hypot(dx, dy).max(1.0);
        m.push(select(&[burton]));
        if d < 300.0 {
            let away = [p[0] + dx / d * 400.0, p[1] + dy / d * 400.0, b[2]];
            m.push(message(json!({"type": "do_move_to", "position": away})));
        } else {
            m.push(message(json!({"type": "do_special_power_at_object", "power": "SpecialAbilityColonelBurtonTimedCharges", "target": target, "source": null})));
        }
    }
    m
}

/// The squad's Missile Defenders and vehicles, the units that hurt buildings, attack
/// `target` together.
fn heavy_at(w: &World, squad: &[u32], target: u32) -> Vec<Message> {
    let heavy = heavy(w, squad);
    if heavy.is_empty() {
        return vec![];
    }
    vec![
        select(&heavy),
        message(json!({"type": "do_attack_object", "target": target})),
    ]
}

fn heavy(w: &World, squad: &[u32]) -> Vec<u32> {
    let core = w.core();
    squad
        .iter()
        .copied()
        .filter(|&id| {
            let t = &core.templates()[core.object(id).unwrap().template];
            t.name == "AmericaInfantryMissileDefender" || t.is_kind_of("VEHICLE")
        })
        .collect()
}

/// The squad without Burton.
fn squad(w: &World) -> Vec<u32> {
    let burton = named(w, "Burton");
    strike_force(w)
        .into_iter()
        .filter(|&id| Some(id) != burton)
        .collect()
}

/// Whether the squad (Burton excepted) has gathered within `r` of `p`.
fn squad_near(w: &World, p: [f32; 3], r: f32) -> bool {
    let squad = squad(w);
    !squad.is_empty() && {
        let c = center(w, &squad);
        hypot(c[0] - p[0], c[1] - p[1]) < r
    }
}

/// The squad (Burton excepted) attack-moves to the first point of `route` it has not
/// gathered at, so it travels the road together.
fn squad_along(w: &World, route: &[[f32; 3]]) -> Vec<Message> {
    let squad = squad(w);
    if squad.is_empty() {
        return vec![];
    }
    let c = center(w, &squad);
    let reached = route
        .iter()
        .rposition(|p| hypot(c[0] - p[0], c[1] - p[1]) < 250.0)
        .map_or(0, |i| i + 1);
    let to = route[reached.min(route.len() - 1)];
    vec![
        select(&squad),
        message(json!({"type": "do_attack_move_to", "position": to})),
    ]
}

/// POW Camp 02's unmanned captured vehicles (Unman POW02 Vehicles) by the camp.
fn captured_vehicles(w: &World) -> Vec<(u32, [f32; 3])> {
    let core = w.core();
    core.objects()
        .filter(|o| {
            o.actor.health > 0.0
                && o.disabled_types(w.tick()).unmanned
                && hypot(o.position[0] - 1350.0, o.position[1] - 2100.0) < 300.0
        })
        .map(|o| (o.actor.id, o.position))
        .collect()
}

/// The squad's infantry other than Burton, who could crew a captured vehicle.
fn crews(w: &World) -> Vec<u32> {
    let burton = named(w, "Burton");
    let core = w.core();
    strike_force(w)
        .into_iter()
        .filter(|&id| Some(id) != burton)
        .filter(|&id| core.templates()[core.object(id).unwrap().template].is_kind_of("INFANTRY"))
        .collect()
}

/// The squad travels together around the cliffs to POW Camp 02 (the only ground
/// route), then each captured vehicle gets the nearest free infantryman sent into it
/// (canEnterObject's unmanned case makes him its driver).
fn crew_captured_vehicles(w: &World) -> Vec<Message> {
    let camp = [1450.0, 1950.0, 10.0];
    if !squad_near(w, camp, 350.0) {
        let route = [
            [1900.0, 990.0, 40.0],
            [2000.0, 1090.0, 10.0],
            [1830.0, 1480.0, 20.0],
            camp,
        ];
        return squad_along(w, &route);
    }
    let mut crews = crews(w);
    let mut m = vec![];
    for (vehicle, p) in captured_vehicles(w) {
        let Some(i) = (0..crews.len()).min_by(|&a, &b| {
            let d = |id: u32| {
                let q = w.core().object(id).unwrap().position;
                hypot(q[0] - p[0], q[1] - p[1])
            };
            d(crews[a]).total_cmp(&d(crews[b]))
        }) else {
            break;
        };
        m.push(select(&[crews.swap_remove(i)]));
        m.push(message(json!({"type": "enter", "target": vehicle})));
    }
    m
}

/// Burton, who must survive, leapfrogs behind his squad along `route`. At the first
/// waypoint from the one nearest Burton with armed enemies within 450, the squad
/// attack-moves on the nearest one while Burton walks (staying stealthed) to the last
/// waypoint before it; once only structures are left there, its Missile Defenders
/// and vehicles attack them.
fn escort_burton(w: &World, route: &[[f32; 3]]) -> Vec<Message> {
    let Some(burton) = named(w, "Burton") else {
        return vec![];
    };
    let squad: Vec<u32> = strike_force(w)
        .into_iter()
        .filter(|&id| id != burton)
        .collect();
    let b = w.core().object(burton).unwrap().position;
    let start = (0..route.len())
        .min_by(|&i, &j| {
            let d = |p: [f32; 3]| hypot(p[0] - b[0], p[1] - b[1]);
            d(route[i]).total_cmp(&d(route[j]))
        })
        .unwrap();
    let contested = (start..route.len())
        .find(|&i| !enemies_near(w, route[i], 450.0).is_empty())
        .unwrap_or(route.len());
    let mut m = vec![];
    let burton_to = contested
        .checked_sub(1)
        .filter(|&i| i >= start)
        .map(|i| route[i]);
    if contested < route.len() {
        let c = if squad.is_empty() {
            w.core().object(burton).unwrap().position
        } else {
            center(w, &squad)
        };
        let near = enemies_near(w, route[contested], 450.0);
        let core = w.core();
        let structure =
            |id: u32| core.templates()[core.object(id).unwrap().template].is_kind_of("STRUCTURE");
        let only_structures = near.iter().all(|&(id, _)| structure(id));
        let (target, p) = near
            .into_iter()
            .min_by(|a, b| {
                hypot(a.1[0] - c[0], a.1[1] - c[1]).total_cmp(&hypot(b.1[0] - c[0], b.1[1] - c[1]))
            })
            .unwrap();
        if squad.is_empty() {
        } else if only_structures {
            m.extend(heavy_at(w, &squad, target));
        } else {
            m.push(select(&squad));
            m.push(message(json!({"type": "do_attack_move_to", "position": p})));
        }
    }
    if let Some(safe) = burton_to {
        m.push(select(&[burton]));
        m.push(message(json!({"type": "do_move_to", "position": safe})));
    }
    m
}

/// Whether `id`'s AI is idle, as its unit card shows.
fn idle(w: &World, id: u32) -> bool {
    w.ai_views()
        .and_then(|v| v.into_iter().find(|a| a.id == id))
        .is_some_and(|a| a.state == Some("AI_IDLE"))
}

/// Source-derived walkthrough of the third USA mission (md_usa03, Easy), following
/// its scripts' objectives: Burton's squad destroys POW Camp 01's barracks, stinger
/// and tunnel (POW1 Base Cleared frees the prisoners); the squad goes around the
/// cliffs to POW Camp 02, whose unmanned captured tanks (Unman POW02 Vehicles) its
/// infantry crews; the squad clears the school, and Burton then reaches the School
/// Area once PEnemy has left it (Spawn School Reinforcers), which opens the whole map
/// (SUB-Secret Lab Objective Inform). Crusaders and Rangers from the player's base
/// join the squad, which clears the GLA's final defenses until Burton, stealthed,
/// reaches the End Game Mountain Area (Burton Reaches Lab), whose ending dialog and
/// avalanche cinematic reach VICTORY.
#[test]
fn usa03_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_usa03/md_usa03.map", "easy") else {
        return;
    };
    let steps = [
        Step {
            name: "free POW Camp 01",
            repeat: Some(300),
            ready: |w| flag(w, "INTRO_DONE"),
            orders: |w| {
                raze(
                    w,
                    &[
                        "POW Camp 01 Tunnel",
                        "POW Camp 01 Barracks",
                        "POW Camp 01 Stinger",
                    ],
                )
            },
        },
        Step {
            name: "crew the captured vehicles",
            repeat: Some(300),
            ready: |w| flag(w, "Objective 1 Completed"),
            orders: crew_captured_vehicles,
        },
        Step {
            name: "clear the school",
            repeat: Some(300),
            ready: |w| captured_vehicles(w).is_empty() || crews(w).is_empty(),
            orders: |w| squad_along(w, &[[2456.0, 1208.0, 10.0]]),
        },
        Step {
            name: "rescue the school",
            repeat: Some(300),
            ready: |w| squad_near(w, [2456.0, 1208.0, 10.0], 300.0),
            orders: |w| {
                let mut m = squad_along(w, &[[2456.0, 1208.0, 10.0]]);
                if let Some(burton) = named(w, "Burton") {
                    m.push(select(&[burton]));
                    m.push(message(
                        json!({"type": "do_move_to", "position": [2456.0, 1208.0, 10.0]}),
                    ));
                }
                m
            },
        },
        Step {
            name: "build an army at the school",
            repeat: Some(300),
            ready: |w| flag(w, "BOOL-RescuedSchool"),
            orders: |w| {
                let mut m = train_rangers(w, 6);
                if let Some(factory) = built(w, "AmericaWarFactory")
                    && queued(w, factory) < 2
                    && money(w) >= 900
                {
                    m.push(select(&[factory]));
                    m.push(message(json!({"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": w.tick()})));
                }
                m
            },
        },
        Step {
            name: "race to the lab",
            repeat: Some(300),
            ready: |w| squad(w).len() >= 12,
            orders: |w| {
                let route = [
                    [2300.0, 1450.0, 20.0],
                    [1516.0, 1975.0, 20.0],
                    [1450.0, 2650.0, 30.0],
                    [1450.0, 2950.0, 30.0],
                ];
                escort_burton(w, &route)
            },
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
    assert!(flag(&w, "BOOL-Begin End Cinematic"), "{log:?}");
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
    next_mission_starts("maps/md_usa04/md_usa04.map");
}

/// The army at `base` charges the nearest enemy unit the player sees within 600 of it,
/// as a player does whose army stands under Scud Launcher fire from out of its reach.
fn meet_raiders(w: &World, army: &[u32], base: [f32; 3]) -> Vec<Message> {
    let core = w.core();
    let home: Vec<u32> = army
        .iter()
        .copied()
        .filter(|&id| {
            let p = core.object(id).unwrap().position;
            hypot(p[0] - base[0], p[1] - base[1]) < 600.0
        })
        .collect();
    let Some(raider) = core
        .objects()
        .filter(|o| {
            o.actor.health > 0.0
                && core.player_enemies(human(w), o.actor.player)
                && !core.templates()[o.template].is_kind_of("STRUCTURE")
                && hypot(o.position[0] - base[0], o.position[1] - base[1]) < 600.0
                && core.shroud_status(human(w), [o.position[0], o.position[1]])
                    == Some(rsage_sim::shroud::Status::Clear)
        })
        .min_by(|a, b| {
            let d = |p: [f32; 3]| hypot(p[0] - base[0], p[1] - base[1]);
            d(a.position).total_cmp(&d(b.position))
        })
    else {
        return vec![];
    };
    if home.is_empty() {
        return vec![];
    }
    vec![
        select(&home),
        message(json!({"type": "do_attack_move_to", "position": raider.position})),
    ]
}

/// md_usa04's base by the supply piles, with four war factories.
fn usa04_plan() -> Vec<(&'static str, Option<&'static str>, [f32; 2], u32)> {
    let mut plan = usa_plan([2050.0, 250.0], [1760.0, 250.0], [2150.0, 450.0]).to_vec();
    // Four factories spend the crates' money while the GLA base is still small.
    plan.extend([
        (
            "AmericaWarFactory",
            Some("AmericaSupplyCenter"),
            [2350.0, 350.0],
            2000,
        ),
        ("AmericaPowerPlant", None, [2250.0, 200.0], 800),
        (
            "AmericaWarFactory",
            Some("AmericaSupplyCenter"),
            [2350.0, 600.0],
            2000,
        ),
        (
            "AmericaWarFactory",
            Some("AmericaSupplyCenter"),
            [2150.0, 750.0],
            2000,
        ),
    ]);
    plan
}

/// The money crates along the north edge of md_usa04, near the player's start.
fn north_crates(w: &World) -> Vec<(u32, [f32; 3])> {
    let core = w.core();
    core.objects()
        .filter(|o| {
            core.templates()[o.template].name.ends_with("DollarCrate") && o.position[1] < 450.0
        })
        .map(|o| (o.actor.id, o.position))
        .collect()
}

/// The human's living units of `template`.
fn units_of(w: &World, template: &str) -> Vec<u32> {
    let core = w.core();
    core.objects()
        .filter(|o| {
            o.actor.player == human(w)
                && o.actor.health > 0.0
                && core.templates()[o.template].name == template
                && core.contained_by(o.actor.id).is_none()
        })
        .map(|o| o.actor.id)
        .collect()
}

/// The named derricks of `names` the human does not own yet.
fn uncaptured(w: &World, names: &[&str]) -> Vec<u32> {
    names
        .iter()
        .filter_map(|n| named(w, n))
        .filter(|&id| {
            w.core()
                .object(id)
                .is_some_and(|o| o.actor.player != human(w))
        })
        .collect()
}

/// Each uncaptured derrick of `names` gets the nearest idle Ranger sent to capture it
/// (SpecialAbilityRangerCaptureBuilding, which the mission's Upgrade_InfantryCaptureBuilding
/// unpauses).
fn capture(w: &World, names: &[&str]) -> Vec<Message> {
    capture_ids(w, &uncaptured(w, names))
}

/// Each Humvee drives to the nearest crate not already claimed.
fn collect_crates(w: &World, crates: Vec<(u32, [f32; 3])>) -> Vec<Message> {
    let core = w.core();
    let mut humvees = units_of(w, "AmericaVehicleHumvee");
    let mut m = vec![];
    for (_, p) in crates {
        let Some(i) = (0..humvees.len()).min_by(|&a, &b| {
            let d = |id: u32| {
                let q = core.object(id).unwrap().position;
                hypot(q[0] - p[0], q[1] - p[1])
            };
            d(humvees[a]).total_cmp(&d(humvees[b]))
        }) else {
            break;
        };
        m.push(select(&[humvees.swap_remove(i)]));
        m.push(message(json!({"type": "do_move_to", "position": p})));
    }
    m
}

/// Source-derived walkthrough of the fourth USA mission (md_usa04, Easy), following
/// its scripts' objectives: once the intro hands over control the Humvees collect
/// the money crates by the start and Rangers capture the nearby derricks
/// (REMOVE_Easy_Bonus_Stuff keeps the Easy ones; OilDerrik_01 is booby-trapped) while
/// a dozer builds power, a supply center and four war factories by the supply
/// piles.
/// Rangers go on capturing every other derrick that is not booby-trapped, and thirty
/// Crusaders take the GLA base offline, its arms dealers, barracks,
/// command center, palace and supply stash destroyed (WinCondition; Easy deletes
/// the Scud Storm), and the ending reaches VICTORY.
#[test]
fn usa04_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_usa04/md_usa04.map", "easy") else {
        return;
    };
    const BASE: [f32; 3] = [1650.0, 650.0, 31.0];
    const NEAR: [&str; 3] = ["EASY_Derrick01", "EASY_Derrick02", "OilDerrik_13"];
    // Every derrick but the booby-trapped ones (Set_BoobyTraps_Easy), nearest first.
    const DERRICKS: [&str; 19] = [
        "EASY_Derrick01",
        "EASY_Derrick02",
        "OilDerrik_13",
        "OilDerrik_03",
        "OilDerrik_02",
        "OilDerrik_07",
        "OilDerrik_11",
        "OilDerrik_12",
        "OilDerrik_06",
        "OilDerrik_10",
        "OilDerrik_14",
        "OilDerrik_05",
        "OilDerrik_09",
        "OilDerrik_08",
        "OilDerrik_15",
        "OilDerrik_19",
        "OilDerrik_17",
        "OilDerrik_18",
        "OilDerrik_20",
    ];
    let steps = [
        Step {
            name: "collect the crates",
            repeat: Some(200),
            ready: |w| flag(w, "IFINTRO_DONE"),
            orders: |w| {
                let mut m = build_base(w, &usa04_plan());
                m.extend(collect_crates(w, north_crates(w)));
                m.extend(capture(w, &NEAR));
                m
            },
        },
        Step {
            name: "command the base",
            repeat: Some(300),
            ready: |w| {
                (north_crates(w).is_empty() && uncaptured(w, &NEAR).is_empty()) || w.tick() > 12_000
            },
            orders: |w| {
                let core = w.core();
                let army: Vec<u32> = strike_force(w)
                    .into_iter()
                    .filter(|&id| {
                        core.templates()[core.object(id).unwrap().template].name
                            != "AmericaInfantryRanger"
                    })
                    .collect();
                let mut m = command_base(w, army.clone(), BASE, &usa04_plan(), 1001, (30, 10));
                m.extend(meet_raiders(w, &army, BASE));
                // Scud Launchers shelling the base from beyond it are hunted down.
                if let Some((raider, _)) = raider_near(w, BASE, 1200.0) {
                    order(
                        &mut m,
                        &army,
                        json!({"type": "do_attack_object", "target": raider}),
                    );
                }
                m.extend(capture(w, &DERRICKS));
                m
            },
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
        100_000,
    );
    eprintln!("{log:?}");
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
    next_mission_starts("maps/md_usa05/md_usa05.map");
}

/// The player named `name`.
fn player_named(w: &World, name: &str) -> u32 {
    let players = w.core().players().unwrap();
    players.players.iter().find(|p| p.name == name).unwrap().id
}

/// The oil derricks within `r` of `p` the human does not own yet.
fn derricks_near(w: &World, p: [f32; 2], r: f32) -> Vec<u32> {
    let core = w.core();
    core.objects()
        .filter(|o| {
            o.actor.player != human(w)
                && o.actor.health > 0.0
                && core.templates()[o.template].name == "TechOilDerrick"
                && hypot(o.position[0] - p[0], o.position[1] - p[1]) < r
        })
        .map(|o| o.actor.id)
        .collect()
}

/// Each of `targets` gets the nearest idle Ranger sent to capture it.
fn capture_ids(w: &World, targets: &[u32]) -> Vec<Message> {
    capture_with(
        w,
        "AmericaInfantryRanger",
        "SpecialAbilityRangerCaptureBuilding",
        targets,
    )
}

/// Each of `targets` gets the nearest idle `unit` sent to capture it with `power`.
fn capture_with(w: &World, unit: &str, power: &str, targets: &[u32]) -> Vec<Message> {
    let core = w.core();
    let mut rangers: Vec<u32> = units_of(w, unit)
        .into_iter()
        .filter(|&id| idle(w, id))
        .collect();
    let mut m = vec![];
    for &target in targets {
        let p = core.object(target).unwrap().position;
        let Some(i) = (0..rangers.len()).min_by(|&a, &b| {
            let d = |id: u32| {
                let q = core.object(id).unwrap().position;
                hypot(q[0] - p[0], q[1] - p[1])
            };
            d(rangers[a]).total_cmp(&d(rangers[b]))
        }) else {
            break;
        };
        m.push(select(&[rangers.swap_remove(i)]));
        m.push(message(json!({"type": "do_special_power_at_object", "power": power, "target": target, "source": null})));
    }
    m
}

/// md_usa05's base by the rebel supply dock: power, supply center, barracks and two
/// war factories.
fn usa05_plan() -> Vec<(&'static str, Option<&'static str>, [f32; 2], u32)> {
    let mut plan = usa_plan([2650.0, 250.0], [2950.0, 330.0], [2600.0, 600.0]).to_vec();
    plan.insert(
        2,
        (
            "AmericaBarracks",
            Some("AmericaPowerPlant"),
            [2250.0, 600.0],
            500,
        ),
    );
    plan.push((
        "AmericaWarFactory",
        Some("AmericaSupplyCenter"),
        [2300.0, 800.0],
        2000,
    ));
    plan
}

/// The barracks keeps `rangers` Rangers standing and researches capturing buildings.
fn train_rangers(w: &World, rangers: usize) -> Vec<Message> {
    let Some(barracks) = built(w, "AmericaBarracks") else {
        return vec![];
    };
    let mut m = vec![];
    let state = w.core().upgrades_of(human(w));
    let have =
        |set: fn(&rsage_sim::upgrade::PlayerState) -> &std::collections::BTreeSet<String>| {
            state.is_some_and(|s| set(s).contains("Upgrade_InfantryCaptureBuilding"))
        };
    if !have(|s| &s.completed) && !have(|s| &s.in_production) && money(w) >= 1000 {
        m.push(select(&[barracks]));
        m.push(message(
            json!({"type": "queue_upgrade", "upgrade": "Upgrade_InfantryCaptureBuilding"}),
        ));
    } else if units_of(w, "AmericaInfantryRanger").len() + queued(w, barracks) < rangers
        && queued(w, barracks) < 2
        && money(w) >= 225
    {
        m.push(select(&[barracks]));
        m.push(message(json!({"type": "queue_unit_create", "unit": "AmericaInfantryRanger", "production_id": w.tick()})));
    }
    m
}

/// md_usa05's four toxin structures, in the order the army takes them.
const TOXIN: [&str; 4] = [
    "Toxin Vat 2",
    "Toxin Vat 1",
    "Toxin Missile Site 2",
    "Toxin Missile Site 1",
];

/// The army attack-moves on the first toxin structure the human does not own and the
/// Rangers follow its unit nearest the structure; once the player sees no enemy within
/// 350 of the structure, the Rangers capture it.
fn take_toxin(w: &World, army: Vec<u32>) -> Vec<Message> {
    let Some(&target) = uncaptured(w, &TOXIN).first() else {
        return vec![];
    };
    let p = w.core().object(target).unwrap().position;
    let mut m = vec![];
    if !army.is_empty() {
        m.push(select(&army));
        m.push(message(json!({"type": "do_attack_move_to", "position": p})));
    }
    let rangers = units_of(w, "AmericaInfantryRanger");
    // The player sees no enemy there (camouflaged Rebels stay unseen).
    let seen = enemies_near(w, p, 350.0)
        .into_iter()
        .filter(|&(id, _)| !w.core().stealthed_undetected(id))
        .count();
    if seen == 0 {
        m.extend(capture_ids(w, &[target]));
    } else if let Some(lead) = army.iter().copied().min_by(|&a, &b| {
        let d = |id: u32| {
            let q = w.core().object(id).unwrap().position;
            hypot(q[0] - p[0], q[1] - p[1])
        };
        d(a).total_cmp(&d(b))
    }) && !rangers.is_empty()
    {
        // The Rangers stay behind the unit nearest the structure.
        let q = w.core().object(lead).unwrap().position;
        m.push(select(&rangers));
        m.push(message(json!({"type": "do_attack_move_to", "position": q})));
    }
    m
}

/// Source-derived walkthrough of the fifth USA mission (md_usa05, Easy), following its
/// scripts' objectives: the Humvees drive into the rebel GLA base ('GLA Call for help'),
/// which player0002 hands to the player; the dozers build a base by the rebel supply
/// dock, Rangers research capturing and take the nearby derricks, and once the army
/// stands it fights to each toxin structure for the Rangers to capture. The fourth
/// capture stops the launch (Missile Captured Speech 4), Congratulate Player sets
/// JDG_StartEnd and the Winning scripts reach VICTORY, the USA campaign's last.
#[test]
fn usa05_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_usa05/md_usa05.map", "easy") else {
        return;
    };
    const BASE: [f32; 3] = [2700.0, 900.0, 0.0];
    let steps = [
        Step {
            name: "join the rebels",
            repeat: Some(200),
            ready: |w| flag(w, "INTRO_Done"),
            orders: |w| {
                let mut m = build_base(w, &usa05_plan());
                if !flag(w, "Player entered Good GLA base") {
                    m.push(select(&units_of(w, "AmericaVehicleHumvee")));
                    m.push(message(
                        json!({"type": "do_move_to", "position": [3330.0, 640.0, 0.0]}),
                    ));
                }
                m.extend(train_rangers(w, 4));
                m.extend(capture_ids(w, &derricks_near(w, [2900.0, 300.0], 400.0)));
                m
            },
        },
        Step {
            name: "command the base",
            repeat: Some(300),
            ready: |w| {
                named(w, "GLA Command")
                    .is_some_and(|id| w.core().object(id).unwrap().actor.player == human(w))
            },
            orders: |w| {
                let enemy = player_named(w, "Toxin_GLA_2");
                let army: Vec<u32> = strike_force(w)
                    .into_iter()
                    .filter(|&id| {
                        let core = w.core();
                        core.templates()[core.object(id).unwrap().template].name
                            != "AmericaInfantryRanger"
                    })
                    .collect();
                // Toxin_GLA_1's guard Scorpions west of the barracks site shell the
                // barracks and the second war factory: the first Crusaders clear them.
                const GUARDS: [f32; 3] = [2080.0, 670.0, 0.0];
                let guards = !enemies_near(w, GUARDS, 250.0).is_empty();
                let tanks = army
                    .iter()
                    .filter(|&&id| {
                        let core = w.core();
                        core.templates()[core.object(id).unwrap().template].name
                            == "AmericaTankCrusader"
                    })
                    .count();
                let mut m = command_base(
                    w,
                    if guards && tanks >= 6 {
                        vec![]
                    } else {
                        army.clone()
                    },
                    BASE,
                    &usa05_plan(),
                    enemy,
                    (usize::MAX, usize::MAX),
                );
                if guards && tanks >= 6 {
                    m.push(select(&army));
                    m.push(message(
                        json!({"type": "do_attack_move_to", "position": GUARDS}),
                    ));
                }
                m.extend(train_rangers(w, 8));
                m.extend(capture_ids(w, &derricks_near(w, [2900.0, 800.0], 1000.0)));
                m
            },
        },
        Step {
            name: "take the toxin structures",
            repeat: Some(200),
            ready: |w| {
                let core = w.core();
                strike_force(w)
                    .iter()
                    .filter(|&&id| {
                        core.templates()[core.object(id).unwrap().template].name
                            == "AmericaTankCrusader"
                    })
                    .count()
                    >= 30
            },
            orders: |w| {
                let army: Vec<u32> = strike_force(w)
                    .into_iter()
                    .filter(|&id| {
                        let core = w.core();
                        core.templates()[core.object(id).unwrap().template].name
                            != "AmericaInfantryRanger"
                    })
                    .collect();
                let mut m =
                    command_base(w, vec![], BASE, &usa05_plan(), 0, (usize::MAX, usize::MAX));
                m.extend(train_rangers(w, 8));
                m.extend(take_toxin(w, army));
                m
            },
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
        120_000,
    );
    eprintln!("{log:?}");
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
}

/// The human's fighting units other than the GLA leader's limo.
fn escort(w: &World) -> Vec<u32> {
    let core = w.core();
    strike_force(w)
        .into_iter()
        .filter(|&id| core.templates()[core.object(id).unwrap().template].name != "ShiekLimo")
        .collect()
}

/// `player`'s living structures of `unit`.
fn structures_of(w: &World, player: u32, unit: &str) -> Vec<u32> {
    let core = w.core();
    core.objects()
        .filter(|o| {
            o.actor.player == player
                && o.actor.health > 0.0
                && core.templates()[o.template].name == unit
        })
        .map(|o| o.actor.id)
        .collect()
}

/// A GLA base's production: the command center keeps `gatherers` workers, idle ones
/// gather at the supply dock nearest it, the arms dealers make Scorpions and the
/// barracks RPG troopers.
fn gla_production(w: &World, gatherers: usize) -> Vec<Message> {
    gla_economy(w, gatherers, true, true)
}

/// Idle GLA workers dock at the supply dock with boxes left nearest `cc`.
fn gla_gather(w: &World, cc: Option<u32>, workers: Vec<u32>) -> Vec<Message> {
    let mut m = vec![];
    let core = w.core();
    let from = cc.map_or([0.0; 3], |id| core.object(id).unwrap().position);
    let dock = core
        .objects()
        .filter(|o| {
            core.templates()[o.template].name == "SupplyDock"
                && core.warehouse_boxes(o.actor.id).is_none_or(|b| b > 0)
        })
        .min_by(|a, b| {
            let d = |p: [f32; 3]| hypot(p[0] - from[0], p[1] - from[1]);
            d(a.position).total_cmp(&d(b.position))
        })
        .map(|o| o.actor.id);
    let idle_workers: Vec<u32> = workers.into_iter().filter(|&id| idle(w, id)).collect();
    if let Some(dock) = dock
        && !idle_workers.is_empty()
    {
        m.push(select(&idle_workers));
        m.push(message(json!({"type": "dock", "target": dock})));
    }
    m
}

/// gla_production, training army units only when `units` and RPG troopers only
/// with `infantry` (workers always).
fn gla_economy(w: &World, gatherers: usize, units: bool, infantry: bool) -> Vec<Message> {
    let mut m = vec![];
    let workers = units_of(w, "GLAInfantryWorker");
    let cc = built(w, "GLACommandCenter");
    if let Some(cc) = cc
        && workers.len() + queued(w, cc) < gatherers
        && queued(w, cc) == 0
        && money(w) >= 200
    {
        m.push(select(&[cc]));
        m.push(message(json!({"type": "queue_unit_create", "unit": "GLAInfantryWorker", "production_id": w.tick()})));
    }
    m.extend(gla_gather(w, cc, workers));
    if !units {
        return m;
    }
    // Without infantry the arms dealers alternate Quad Cannons (against the
    // enemy's infantry) with Scorpions.
    let vehicle = if !infantry
        && units_of(w, "GLAVehicleQuadCannon").len() < units_of(w, "GLATankScorpion").len()
    {
        ("GLAArmsDealer", "GLAVehicleQuadCannon", 700)
    } else {
        ("GLAArmsDealer", "GLATankScorpion", 600)
    };
    for (k, (producer, unit, cost)) in [vehicle, ("GLABarracks", "GLAInfantryTunnelDefender", 300)]
        .into_iter()
        .enumerate()
        .take(if infantry { 2 } else { 1 })
    {
        for p in all_built(w, producer) {
            if queued(w, p) < 2 && money(w) >= cost {
                m.push(select(&[p]));
                m.push(message(json!({"type": "queue_unit_create", "unit": unit, "production_id": w.tick() + 1 + k as u32})));
            }
        }
    }
    m
}

/// The GLA barracks researches Upgrade_InfantryCaptureBuilding, trains up to `rebels`
/// GLAInfantryRebels, and idle Rebels capture the named `targets` the human does not
/// own (SpecialAbilityRebelCaptureBuilding).
fn rebel_capture(w: &World, rebels: usize, targets: &[&str]) -> Vec<Message> {
    rebel_capture_ids(w, rebels, &uncaptured(w, targets))
}

/// rebel_capture for the objects `targets`.
fn rebel_capture_ids(w: &World, rebels: usize, targets: &[u32]) -> Vec<Message> {
    let Some(barracks) = built(w, "GLABarracks") else {
        return vec![];
    };
    let mut m = vec![];
    let state = w.core().upgrades_of(human(w));
    let have =
        |set: fn(&rsage_sim::upgrade::PlayerState) -> &std::collections::BTreeSet<String>| {
            state.is_some_and(|s| set(s).contains("Upgrade_InfantryCaptureBuilding"))
        };
    let done = have(|s| &s.completed);
    if !done && !have(|s| &s.in_production) && money(w) >= 1000 {
        m.push(select(&[barracks]));
        m.push(message(
            json!({"type": "queue_upgrade", "upgrade": "Upgrade_InfantryCaptureBuilding"}),
        ));
    } else if units_of(w, "GLAInfantryRebel").len() < rebels
        && queued(w, barracks) < 2
        && money(w) >= 150
    {
        m.push(select(&[barracks]));
        m.push(message(json!({"type": "queue_unit_create", "unit": "GLAInfantryRebel", "production_id": w.tick() + 3})));
    }
    if done {
        m.extend(capture_with(
            w,
            "GLAInfantryRebel",
            "SpecialAbilityRebelCaptureBuilding",
            targets,
        ));
    }
    m
}

/// Source-derived walkthrough of the first GLA mission (md_gla01, Easy), following
/// its scripts' objectives: once the intro ends, the bikes, quad cannons and
/// technicals drive the US guards out of GLABase_Area, so the rebel base passes to
/// the player (PlayerEntersGLABase); its workers gather at the supply dock and its
/// arms dealer and barracks build an army that destroys USBase2's fire bases, and the
/// leader's limo drives to the airfield until it reaches AirfieldArea or a spy drone
/// sights it (Win Condition: WIN_EXIT); the take-off ending then reaches VICTORY.
#[test]
fn gla01_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_gla01/md_gla01.map", "easy") else {
        return;
    };
    const BASE: [f32; 3] = [2300.0, 1450.0, 0.0];
    let steps = [
        Step {
            name: "take the GLA base",
            repeat: Some(300),
            ready: |w| flag(w, "Intro_Done"),
            orders: |w| {
                let units = escort(w);
                if units.is_empty() {
                    return vec![];
                }
                vec![
                    select(&units),
                    message(json!({"type": "do_attack_move_to", "position": BASE})),
                ]
            },
        },
        Step {
            name: "build the army",
            repeat: Some(300),
            ready: |w| flag(w, "Has Captured Base"),
            orders: |w| {
                let mut m = gla_production(w, 3);
                let units = escort(w);
                if !units.is_empty() {
                    m.push(select(&units));
                    m.push(message(
                        json!({"type": "do_attack_move_to", "position": BASE}),
                    ));
                }
                m
            },
        },
        Step {
            name: "destroy the fire bases",
            repeat: Some(300),
            ready: |w| escort(w).len() >= 25,
            orders: |w| {
                let mut m = gla_production(w, 3);
                let base = player_named(w, "USBase2");
                let units = escort(w);
                let mut targets = structures_of(w, base, "AmericaFireBase");
                eprintln!(
                    "T{} escort {} firebases {}",
                    w.tick(),
                    units.len(),
                    targets.len()
                );
                let from = center(w, &units);
                targets.sort_by(|&a, &b| {
                    let d = |id: u32| {
                        let p = w.core().object(id).unwrap().position;
                        hypot(p[0] - from[0], p[1] - from[1])
                    };
                    d(a).total_cmp(&d(b))
                });
                if let Some(&t) = targets.first()
                    && !units.is_empty()
                {
                    let p = w.core().object(t).unwrap().position;
                    let near = units.iter().any(|&id| {
                        let q = w.core().object(id).unwrap().position;
                        hypot(p[0] - q[0], p[1] - q[1]) < 400.0
                    });
                    m.push(select(&units));
                    m.push(if near {
                        message(json!({"type": "do_attack_object", "target": t}))
                    } else {
                        message(json!({"type": "do_attack_move_to", "position": p}))
                    });
                }
                m
            },
        },
        Step {
            name: "drive the leader to the airfield",
            repeat: Some(300),
            ready: |w| structures_of(w, player_named(w, "USBase2"), "AmericaFireBase").is_empty(),
            orders: |w| {
                let mut m = vec![];
                let units = escort(w);
                if !units.is_empty() {
                    m.push(select(&units));
                    m.push(message(
                        json!({"type": "do_attack_move_to", "position": [450.0, 2000.0, 0.0]}),
                    ));
                }
                if let Some(limo) = named(w, "GLALeader") {
                    m.push(select(&[limo]));
                    m.push(message(
                        json!({"type": "do_move_to", "position": [450.0, 2000.0, 0.0]}),
                    ));
                }
                m
            },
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
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
    next_mission_starts("maps/md_gla02/md_gla02.map");
}

/// md_gla02's strike force without the Rebels that capture its derricks and the
/// radar vans that scan from the base.
fn gla02_army(w: &World) -> Vec<u32> {
    let mut others = units_of(w, "GLAInfantryRebel");
    others.extend(units_of(w, "GLAVehicleRadarVan"));
    strike_force(w)
        .into_iter()
        .filter(|id| !others.contains(id))
        .collect()
}

/// md_gla02's economy and base: idle workers gather; while the base plan waits on
/// nothing, the command center, arms dealers and barracks train and the Rebels capture
/// the derricks, otherwise the money goes to the next structure.
fn gla02_orders(w: &World) -> Vec<Message> {
    let mut plan = gla02_plan();
    // A second stash by expansion 2's supply dock once workers gathering there have
    // revealed it.
    const STASH: [f32; 2] = [1250.0, 350.0];
    if w.core()
        .shroud_status(human(w), STASH)
        .is_some_and(|s| s != rsage_sim::shroud::Status::Shrouded)
    {
        plan.push(("GLASupplyStash", None, STASH, 1500));
    }
    // A home tunnel for the Sneak Attack once the sneak attack base has fallen.
    if gla02_standing(w, "Enemy sneak attack CC").is_none() {
        plan.push(("GLATunnelNetwork", None, [2300.0, 1000.0], 800));
    }
    let base = build_base(w, &plan);
    // Vehicles only: the enemy's stealthed snipers pick off infantry. No worker
    // takes the money a structure's order is about to spend.
    let workers = if base.is_empty() { 6 } else { 0 };
    // A raided base (a stealthed Combat Bike parks by the supply stash) needs a few
    // vehicles to shoot what the radar vans reveal, whatever the plan still waits on.
    let raided = damaged_building(w).is_some() && gla02_army(w).len() < 4;
    let mut m = gla_economy(w, workers, base.is_empty() || raided, false);
    if base.is_empty() {
        m.extend(rebel_capture(w, 3, &GLA02_WELLS));
    }
    m.extend(base);
    m.extend(scan_damaged_base(w));
    m
}

/// A building of the player's taking damage from nothing to be seen (the enemy's
/// stealthed Combat Bikes raid the base): a ready radar van scans the most damaged
/// one, and the army sent there sees what to shoot at.
fn scan_damaged_base(w: &World) -> Vec<Message> {
    let core = w.core();
    let van = units_of(w, "GLAVehicleRadarVan").into_iter().find(|&v| {
        core.special_power_ready_frame(v, "SpecialPowerRadarVanScan")
            .is_some_and(|f| f <= w.tick())
    });
    let (Some(at), Some(van)) = (damaged_building(w), van) else {
        return vec![];
    };
    vec![
        select(&[van]),
        message(
            json!({"type": "do_special_power_at_location", "power": "SpecialPowerRadarVanScan", "position": at, "angle": 0.0, "source": van}),
        ),
    ]
}

/// Where the human's most damaged finished building stands.
fn damaged_building(w: &World) -> Option<[f32; 3]> {
    let core = w.core();
    core.objects()
        .filter(|o| {
            o.actor.player == human(w)
                && o.actor.health > 0.0
                && core.templates()[o.template].is_kind_of("STRUCTURE")
                && core.construction_percent(o.actor.id) < 0.0
        })
        .filter_map(|o| {
            let max = core.max_health_of(o.actor.id)?;
            (o.actor.health < max).then_some((o.actor.health / max, o.position))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|d| d.1)
}

/// The enemy vehicle nearest `base` within `range` of it, such as a raid's Scud
/// Launcher that veterancy from its kills would soon make heroic.
fn raider_near(w: &World, base: [f32; 3], range: f32) -> Option<(u32, [f32; 3])> {
    let core = w.core();
    let me = human(w);
    let d = |p: [f32; 3]| hypot(p[0] - base[0], p[1] - base[1]);
    core.objects()
        .filter(|o| {
            let t = &core.templates()[o.template];
            o.actor.health > 0.0
                && t.is_kind_of("VEHICLE")
                && t.is_kind_of("SELECTABLE")
                && !t.is_kind_of("AIRCRAFT")
                && core.player_relationship(me, o.actor.player)
                    == rsage_sim::players::Relationship::Enemies
                && d(o.position) < range
        })
        .min_by(|a, b| d(a.position).total_cmp(&d(b.position)))
        .map(|o| (o.actor.id, o.position))
}

/// The named md_gla02 command center while it stands and the player does not own it.
fn gla02_standing(w: &World, name: &str) -> Option<u32> {
    uncaptured(w, &[name]).first().copied()
}

/// md_gla02's economy, with the army attack-moving on the named command center and
/// attacking it once within 400, or holding at the base without one standing.
fn gla02_assault(w: &World, name: Option<&str>) -> Vec<Message> {
    let mut m = gla02_orders(w);
    let units = gla02_army(w);
    if units.is_empty() {
        return m;
    }
    const BASE: [f32; 3] = [2400.0, 800.0, 0.0];
    let Some(cc) = name.and_then(|n| gla02_standing(w, n)) else {
        let at = damaged_building(w).unwrap_or(BASE);
        m.push(select(&units));
        m.push(message(
            json!({"type": "do_attack_move_to", "position": at}),
        ));
        return m;
    };
    let p = w.core().object(cc).unwrap().position;
    // The sneak attack base lies across the river: the army gathers by the fallen GPS
    // scrambler base, clear of the demo-trapped valley, and crosses by its bridge;
    // else it gathers by its own base.
    let staging = match name {
        Some("Enemy sneak attack CC") => [2400.0, 2800.0, 0.0],
        _ => BASE,
    };
    let reach = hypot(staging[0] - p[0], staging[1] - p[1]);
    let within = |id: u32, q: [f32; 3], r: f32| {
        let o = w.core().object(id).unwrap().position;
        hypot(o[0] - q[0], o[1] - q[1]) < r
    };
    // Fighting once any unit is on its way on from the staging point.
    let fighting = units.iter().any(|&id| within(id, p, reach - 100.0));
    let gathered = units
        .iter()
        .filter(|&&id| within(id, staging, 400.0))
        .count();
    let go = fighting || (units.len() >= 12 && gathered * 3 >= units.len() * 2);
    // Units still far off (reinforcements) gather while the front attacks.
    let (front, rear): (Vec<u32>, Vec<u32>) = units
        .iter()
        .partition(|&&id| go && (!fighting || within(id, p, reach + 300.0)));
    if !rear.is_empty() {
        m.push(select(&rear));
        m.push(message(
            json!({"type": "do_attack_move_to", "position": staging}),
        ));
    }
    // A ready radar van scans ahead of the front (SpecialPowerRadarVanScan, the
    // mission's free Upgrade_GLARadarVanScan): its RadarVanPing detects the
    // enemy's stealthed units there.
    let lead = front.iter().copied().min_by(|&a, &b| {
        let d = |id: u32| {
            let q = w.core().object(id).unwrap().position;
            hypot(q[0] - p[0], q[1] - p[1])
        };
        d(a).total_cmp(&d(b))
    });
    let van = units_of(w, "GLAVehicleRadarVan").into_iter().find(|&v| {
        w.core()
            .special_power_ready_frame(v, "SpecialPowerRadarVanScan")
            .is_some_and(|f| f <= w.tick())
    });
    if let (Some(lead), Some(van)) = (lead, van) {
        let q = w.core().object(lead).unwrap().position;
        let d = hypot(p[0] - q[0], p[1] - q[1]).max(1.0);
        let step = d.min(100.0) / d;
        let mut at = [
            q[0] + (p[0] - q[0]) * step,
            q[1] + (p[1] - q[1]) * step,
            q[2],
        ];
        // Approaching the bridge, the scan sweeps its deck and ends.
        const BRIDGE: [[f32; 3]; 3] = [
            [1900.0, 2860.0, 0.0],
            [1800.0, 2900.0, 0.0],
            [1680.0, 2950.0, 0.0],
        ];
        if name == Some("Enemy sneak attack CC")
            && let Some(&b) = BRIDGE
                .iter()
                .find(|b| hypot(b[0] - q[0], b[1] - q[1]) < 450.0)
        {
            at = BRIDGE[(w.tick() / 300) as usize % 3].map(|v| v);
            let _ = b;
        }
        m.push(select(&[van]));
        m.push(message(json!({"type": "do_special_power_at_location", "power": "SpecialPowerRadarVanScan", "position": at, "angle": 0.0, "source": van})));
    }
    // Across the river the front crosses by the bridge: up to its east end, then
    // over it without stopping to fight under the bridge cannon.
    let (front, crossing): (Vec<u32>, Vec<u32>) = if name == Some("Enemy sneak attack CC") {
        const EAST: [f32; 3] = [1990.0, 2850.0, 0.0];
        const WEST: [f32; 3] = [1600.0, 2960.0, 0.0];
        let across = |id: u32| {
            let q = w.core().object(id).unwrap().position;
            (q[0] < 1720.0 && q[1] > 2300.0) || q[0] < 1300.0
        };
        let (west, east): (Vec<u32>, Vec<u32>) = front.into_iter().partition(|&id| across(id));
        let (at_bridge, before): (Vec<u32>, Vec<u32>) =
            east.into_iter().partition(|&id| within(id, EAST, 350.0));
        if !before.is_empty() {
            m.push(select(&before));
            m.push(message(
                json!({"type": "do_attack_move_to", "position": EAST}),
            ));
        }
        if !at_bridge.is_empty() {
            m.push(select(&at_bridge));
            m.push(message(
                json!({"type": "do_attack_move_to", "position": WEST}),
            ));
        }
        // Over the bridge the front first silences the bridge cannon covering it.
        if let Some(cannon) = gla02_standing(w, "enemy bridge cannon")
            && !west.is_empty()
        {
            m.push(select(&west));
            m.push(message(
                json!({"type": "do_attack_object", "target": cannon}),
            ));
            return m;
        }
        (west, vec![])
    } else {
        (front, vec![])
    };
    let _ = crossing;
    if !front.is_empty() {
        m.push(select(&front));
        m.push(if front.iter().any(|&id| within(id, p, 400.0)) {
            message(json!({"type": "do_attack_object", "target": cc}))
        } else {
            message(json!({"type": "do_attack_move_to", "position": p}))
        });
    }
    m
}

/// Where the Sneak Attack opens a tunnel: beside the Primary enemy CC on its island,
/// which no ground path reaches.
const GLA02_SNEAK_SITE: [f32; 3] = [885.0, 3235.0, 0.0];

/// The human's finished GLASneakAttackTunnelNetwork.
fn gla02_sneak_tunnel(w: &World) -> Option<u32> {
    built(w, "GLASneakAttackTunnelNetwork")
}

/// The army goes through the tunnel network: units outside enter the home tunnel
/// (up to MaxTunnelCapacity), riders evacuate at the sneak attack tunnel, and units
/// on the island attack the Primary enemy CC.
fn gla02_tunnel_assault(w: &World) -> Vec<Message> {
    let mut m = gla02_orders(w);
    let Some(home) = built(w, "GLATunnelNetwork") else {
        return m;
    };
    if let Some(cc) = built(w, "GLACommandCenter")
        && gla02_sneak_tunnel(w).is_none()
        && w.core()
            .special_power_ready_frame(cc, "SuperweaponSneakAttack")
            .is_some_and(|f| f <= w.tick())
    {
        m.push(select(&[cc]));
        m.push(message(json!({"type": "do_special_power_at_location", "power": "SuperweaponSneakAttack", "position": GLA02_SNEAK_SITE, "angle": 0.0, "source": cc})));
    }
    let riders = w.core().riders(home);
    if let Some(sneak) = gla02_sneak_tunnel(w)
        && !riders.is_empty()
    {
        m.push(select(&[sneak]));
        m.push(message(json!({"type": "evacuate"})));
    }
    let island = |id: u32| {
        let q = w.core().object(id).unwrap().position;
        hypot(q[0] - GLA02_SNEAK_SITE[0], q[1] - GLA02_SNEAK_SITE[1]) < 700.0
    };
    let (there, here): (Vec<u32>, Vec<u32>) = gla02_army(w).into_iter().partition(|&id| island(id));
    let room = 10usize.saturating_sub(riders.len());
    let entering: Vec<u32> = here
        .into_iter()
        .filter(|&id| idle(w, id))
        .take(room)
        .collect();
    if !entering.is_empty() {
        m.push(select(&entering));
        m.push(message(json!({"type": "enter", "target": home})));
    }
    if let Some(cc) = gla02_standing(w, "Primary enemy CC")
        && !there.is_empty()
    {
        let p = w.core().object(cc).unwrap().position;
        let close = there.iter().any(|&id| {
            let q = w.core().object(id).unwrap().position;
            hypot(q[0] - p[0], q[1] - p[1]) < 400.0
        });
        m.push(select(&there));
        m.push(if close {
            message(json!({"type": "do_attack_object", "target": cc}))
        } else {
            message(json!({"type": "do_attack_move_to", "position": p}))
        });
    }
    m
}

/// md_gla02's oil derricks near the player's base, in capture order.
const GLA02_WELLS: [&str; 4] = [
    "player well",
    "Oil rig pyr S",
    "Oil rig shanty",
    "Oil rig pyr W",
];

/// md_gla02's base beside the player's command center and its supply dock.
fn gla02_plan() -> Vec<(&'static str, Option<&'static str>, [f32; 2], u32)> {
    vec![
        // A lost command center comes back for the Sneak Attack.
        ("GLACommandCenter", None, [2350.0, 750.0], 2000),
        ("GLASupplyStash", None, [2600.0, 250.0], 1500),
        ("GLABarracks", None, [2560.0, 700.0], 500),
        // A tunnel's defenders meet the Rebels and Combat Bikes raiding the base.
        ("GLATunnelNetwork", None, [2500.0, 550.0], 800),
        (
            "GLAArmsDealer",
            Some("GLASupplyStash"),
            [2450.0, 450.0],
            2500,
        ),
        (
            "GLAArmsDealer",
            Some("GLASupplyStash"),
            [2450.0, 700.0],
            2500,
        ),
        (
            "GLAArmsDealer",
            Some("GLASupplyStash"),
            [2250.0, 450.0],
            4000,
        ),
        (
            "GLAArmsDealer",
            Some("GLASupplyStash"),
            [2250.0, 700.0],
            4000,
        ),
    ]
}

/// Source-derived walkthrough of the second GLA mission (md_gla02, Easy), following
/// its scripts' objectives: workers build a supply stash, a barracks and arms dealers,
/// gather and capture the nearby derricks with Rebels; Quad Cannons and Scorpions,
/// scanning ahead with radar vans for the stealthed defenders, take the GPS scrambler
/// and sneak attack bases. The Sneak Attack power that the second one grants opens a
/// tunnel on the palace island, which no ground path reaches; the army rides the
/// tunnel network there and destroys the Primary enemy CC, whose END GAME timer
/// reaches VICTORY.
#[test]
fn gla02_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_gla02/md_gla02.map", "easy") else {
        return;
    };
    const BASE: [f32; 3] = [2400.0, 800.0, 0.0];
    let steps = [
        Step {
            name: "build the base",
            repeat: Some(300),
            ready: |w| !w.core().script_engine().unwrap().ending.input_disabled && w.tick() > 30,
            orders: |w| {
                let mut m = gla02_orders(w);
                let units = gla02_army(w);
                if !units.is_empty() {
                    let at = damaged_building(w).unwrap_or(BASE);
                    m.push(select(&units));
                    m.push(message(
                        json!({"type": "do_attack_move_to", "position": at}),
                    ));
                }
                m
            },
        },
        Step {
            name: "take the GPS scrambler base",
            repeat: Some(300),
            ready: |w| gla02_army(w).len() >= 16,
            orders: |w| gla02_assault(w, Some("Enemy GPS scram CC")),
        },
        Step {
            name: "hold the base against the hunt",
            repeat: Some(300),
            ready: |w| gla02_standing(w, "Enemy GPS scram CC").is_none(),
            orders: |w| gla02_assault(w, None),
        },
        Step {
            name: "take the sneak attack base",
            repeat: Some(300),
            ready: |w| gla02_army(w).len() >= 30,
            orders: |w| gla02_assault(w, Some("Enemy sneak attack CC")),
        },
        Step {
            name: "hold the base again",
            repeat: Some(300),
            ready: |w| gla02_standing(w, "Enemy sneak attack CC").is_none(),
            orders: |w| gla02_assault(w, None),
        },
        Step {
            name: "destroy the primary command center through the tunnels",
            repeat: Some(150),
            ready: |w| gla02_army(w).len() >= 30 && built(w, "GLATunnelNetwork").is_some(),
            orders: gla02_tunnel_assault,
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
        180_000,
    );
    eprintln!("{log:?}");
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
    next_mission_starts("maps/md_gla03/md_gla03.map");
}

/// md_gla03's first island (the start and the Particle Cannon), which only the tunnel
/// network leaves.
fn gla03_island1(w: &World, p: [f32; 3]) -> bool {
    in_area(w, "ISLAND-01", p)
}

/// Whether `p` is inside the map's trigger area `name`.
fn in_area(w: &World, name: &str, p: [f32; 3]) -> bool {
    w.core()
        .trigger_areas()
        .unwrap()
        .iter()
        .any(|a| a.name == name && a.contains([p[0] as i32, p[1] as i32]))
}

/// md_gla03's army: its fighting units, Hijackers and the power plants' Tunnel
/// Defenders apart.
fn gla03_army(w: &World) -> Vec<u32> {
    let core = w.core();
    let guarding = !all_built(w, "AmericaPowerPlant").is_empty();
    strike_force(w)
        .into_iter()
        .filter(|&id| {
            let o = core.object(id).unwrap();
            match core.templates()[o.template].name.as_str() {
                "GLAInfantryHijacker" => false,
                "GLAInfantryTunnelDefender" => !(guarding && in_area(w, "ISLAND-02", o.position)),
                _ => true,
            }
        })
        .collect()
}

/// The Particle Cannon's garrison: the starting Quad Cannons, Toxin Truck and Tunnel
/// Defenders stay on the first island against the USA's paradrops (Paradrop-01,
/// Mobilize Paradrop-01), which come to capture the cannon.
fn gla03_guard(w: &World) -> Vec<u32> {
    let core = w.core();
    gla03_army(w)
        .into_iter()
        .filter(|&id| {
            let o = core.object(id).unwrap();
            matches!(
                core.templates()[o.template].name.as_str(),
                "GLAVehicleQuadCannon" | "GLAVehicleToxinTruck" | "GLAInfantryTunnelDefender"
            ) && gla03_island1(w, o.position)
        })
        .collect()
}

/// The garrison attack-moves back to the Particle Cannon when it is idle away from it,
/// and shoots at the helicopters the player sees.
fn gla03_hold_pc(w: &World) -> Vec<Message> {
    let mut m = gla03_hold_pc_ground(w);
    m.extend(shoot_down(w));
    m
}

/// Each enemy aircraft the player sees gets the human's anti-air units within 400 of it
/// ordered onto it: an idle Quad Cannon acquires only within its VisionRange (150),
/// short of its QuadCannonGunAir's reach (350), while TEAM-Task-C's Comanches fire
/// from 200.
fn shoot_down(w: &World) -> Vec<Message> {
    let core = w.core();
    let mut m = vec![];
    let aa: Vec<u32> = core
        .objects()
        .filter(|o| {
            o.actor.player == human(w)
                && o.actor.health > 0.0
                && matches!(
                    core.templates()[o.template].name.as_str(),
                    "GLAVehicleQuadCannon" | "GLAInfantryTunnelDefender"
                )
                && core.contained_by(o.actor.id).is_none()
        })
        .map(|o| o.actor.id)
        .collect();
    for o in core.objects().filter(|o| {
        o.actor.health > 0.0
            && core.player_enemies(human(w), o.actor.player)
            && core.templates()[o.template].is_kind_of("AIRCRAFT")
            && core.shroud_status(human(w), [o.position[0], o.position[1]])
                == Some(rsage_sim::shroud::Status::Clear)
    }) {
        let near: Vec<u32> = aa
            .iter()
            .copied()
            .filter(|&id| {
                let p = core.object(id).unwrap().position;
                hypot(p[0] - o.position[0], p[1] - o.position[1]) < 400.0
            })
            .collect();
        if !near.is_empty() {
            m.push(select(&near));
            m.push(message(
                json!({"type": "do_attack_object", "target": o.actor.id}),
            ));
        }
    }
    m
}

/// The garrison attack-moves back to the Particle Cannon when it is idle away from it.
fn gla03_hold_pc_ground(w: &World) -> Vec<Message> {
    const PC: [f32; 3] = [1171.0, 208.0, 0.0];
    let away: Vec<u32> = gla03_guard(w)
        .into_iter()
        .filter(|&id| {
            let p = w.core().object(id).unwrap().position;
            idle(w, id) && hypot(p[0] - PC[0], p[1] - PC[1]) > 150.0
        })
        .collect();
    if away.is_empty() {
        return vec![];
    }
    vec![
        select(&away),
        message(json!({"type": "do_attack_move_to", "position": PC})),
    ]
}

/// Idle units at `from` ride the tunnel network out of `to` (up to MaxTunnelCapacity at
/// a time); whoever is inside leaves at `to`.
fn tunnel_ride(w: &World, units: &[u32], from: u32, to: u32) -> Vec<Message> {
    let mut m = vec![];
    let riders = w.core().riders(from);
    if !riders.is_empty() {
        m.push(select(&[to]));
        m.push(message(json!({"type": "evacuate"})));
    }
    let entering: Vec<u32> = units
        .iter()
        .copied()
        .filter(|&id| idle(w, id))
        .take(10usize.saturating_sub(riders.len()))
        .collect();
    if !entering.is_empty() {
        m.push(select(&entering));
        m.push(message(json!({"type": "enter", "target": from})));
    }
    m
}

/// Four Tunnel Defenders guard each captured power plant that runs the Particle Cannon:
/// the player's arrival at AREA-Perimeter-C sends TEAM-Task-C's Comanches to hunt the
/// player's structures.
fn gla03_guard_plants(w: &World) -> Vec<Message> {
    let core = w.core();
    // The posts stand east of the plants, over the water the helicopters come across,
    // so the Tunnel Defenders (175) reach a Comanche before its missiles (200) reach
    // the plant.
    let posts: Vec<([f32; 3], usize)> = all_built(w, "AmericaPowerPlant")
        .into_iter()
        .map(|id| {
            let p = core.object(id).unwrap().position;
            ([p[0] + 120.0, p[1], p[2]], 4)
        })
        .collect();
    let mut m = vec![];
    if posts.is_empty() {
        return m;
    }
    // Advanced Control Rods (PowerPlantUpgrade, EnergyBonus 5) let one plant alone
    // power the uplink (EnergyProduction -10).
    for plant in all_built(w, "AmericaPowerPlant") {
        if !core.object_has_upgrade(plant, "Upgrade_AmericaAdvancedControlRods")
            && queued(w, plant) == 0
            && money(w) >= 500
        {
            m.push(select(&[plant]));
            m.push(message(
                json!({"type": "queue_upgrade", "upgrade": "Upgrade_AmericaAdvancedControlRods"}),
            ));
            return m;
        }
    }
    let barracks = built(w, "GLABarracks");
    let defenders: Vec<u32> = units_of(w, "GLAInfantryTunnelDefender")
        .into_iter()
        .filter(|&id| {
            in_area(w, "ISLAND-02", core.object(id).unwrap().position)
                && core.contained_by(id).is_none()
        })
        .collect();
    let at = |id: u32, p: [f32; 3]| {
        let q = core.object(id).unwrap().position;
        hypot(q[0] - p[0], q[1] - p[1]) < 250.0
    };
    // An idle defender away from every post goes to the one furthest short of its
    // quota.
    let mut short: Vec<isize> = posts
        .iter()
        .map(|&(p, n)| n as isize - defenders.iter().filter(|&&id| at(id, p)).count() as isize)
        .collect();
    for id in defenders.iter().copied() {
        if !idle(w, id) || posts.iter().any(|&(p, _)| at(id, p)) {
            continue;
        }
        let k = (0..posts.len()).max_by_key(|&k| short[k]).unwrap();
        short[k] -= 1;
        m.push(select(&[id]));
        m.push(message(
            json!({"type": "do_attack_move_to", "position": posts[k].0}),
        ));
    }
    if defenders.len() < posts.iter().map(|p| p.1).sum::<usize>()
        && let Some(barracks) = barracks
        && queued(w, barracks) == 0
        && money(w) >= 300
    {
        m.push(select(&[barracks]));
        m.push(message(json!({"type": "queue_unit_create", "unit": "GLAInfantryTunnelDefender", "production_id": w.tick() + 1})));
    }
    m
}

/// Stinger Sites between the captured power plants outrange the Comanches'
/// missiles, which the Tunnel Defenders do not: a worker trained at the command
/// center rides the tunnel network from the first island to the palace island and
/// builds two. Whether one stands.
fn gla03_stinger(w: &World) -> (Vec<Message>, bool) {
    let core = w.core();
    let plants: Vec<[f32; 3]> = all_built(w, "AmericaPowerPlant")
        .into_iter()
        .map(|id| core.object(id).unwrap().position)
        .collect();
    let Some(first) = plants.first() else {
        return (vec![], true);
    };
    let last = plants[plants.len() - 1];
    let mid = [(first[0] + last[0]) / 2.0, (first[1] + last[1]) / 2.0];
    let site = |o: &rsage_sim::objects::Object| {
        o.actor.player == human(w)
            && o.actor.health > 0.0
            && core.templates()[o.template].name == "GLAStingerSite"
    };
    // Two sites hold off the Comanches their kills make veteran; one defends.
    let sites = all_built(w, "GLAStingerSite").len();
    let defended = sites > 0;
    if sites >= 2 {
        return (vec![], true);
    }
    if core.objects().filter(|o| site(o)).count() > sites {
        return (vec![], defended);
    }
    let (there, here): (Vec<u32>, Vec<u32>) = units_of(w, "GLAInfantryWorker")
        .into_iter()
        .partition(|&id| in_area(w, "ISLAND-02", core.object(id).unwrap().position));
    if !there.is_empty() {
        let m = if money(w) >= 900 {
            construct(w, "GLAStingerSite", [mid[0] + 150.0 * sites as f32, mid[1]])
        } else {
            vec![]
        };
        return (m, defended);
    }
    let (Some(from), Some(to)) = (
        named(w, "STRUCTURE-TunnelNetwork-01"),
        named(w, "STRUCTURE-TunnelNetwork-02"),
    ) else {
        return (vec![], true);
    };
    let riding = !core.riders(to).is_empty();
    if riding || !here.is_empty() {
        return (tunnel_ride(w, &here, from, to), defended);
    }
    let mut m = vec![];
    if let Some(cc) = built(w, "GLACommandCenter")
        && queued(w, cc) == 0
        && money(w) >= 200 + 900
    {
        m.push(select(&[cc]));
        m.push(message(
            json!({"type": "queue_unit_create", "unit": "GLAInfantryWorker", "production_id": w.tick() + 2}),
        ));
    }
    (m, defended)
}

/// The md_gla03 island (trigger area) holding `p`.
fn gla03_island_of(w: &World, p: [f32; 3]) -> Option<&'static str> {
    [
        "ISLAND-01",
        "ISLAND-02",
        "ISLAND-03",
        "ISLAND-04",
        "ISLAND-05",
        "MAINLAND",
    ]
    .into_iter()
    .find(|a| in_area(w, a, p))
}

/// The player's tunnel network the army rides from: the palace island's while it stands
/// (TEAM-Task-C's Comanches hunt the player's structures), else another.
fn gla03_home_tunnel(w: &World) -> Option<u32> {
    let alive = |id: &u32| w.core().object(*id).is_some_and(|o| o.actor.health > 0.0);
    named(w, "STRUCTURE-TunnelNetwork-02")
        .filter(alive)
        .or_else(|| named(w, "STRUCTURE-TunnelNetwork-01").filter(alive))
        .or_else(|| all_built(w, "GLATunnelNetworkNoSpawn").first().copied())
}

/// The army crosses to the second island by the tunnel network and fights through
/// TEAM-Tanks-01 to the palace and barracks.
fn gla03_island2(w: &World) -> Vec<Message> {
    let (Some(t1), Some(t2)) = (
        named(w, "STRUCTURE-TunnelNetwork-01"),
        named(w, "STRUCTURE-TunnelNetwork-02"),
    ) else {
        return vec![];
    };
    let guard = gla03_guard(w);
    let (here, there): (Vec<u32>, Vec<u32>) = strike_force(w)
        .into_iter()
        .filter(|id| !guard.contains(id))
        .partition(|&id| gla03_island1(w, w.core().object(id).unwrap().position));
    let mut m = gla03_hold_pc(w);
    m.extend(tunnel_ride(w, &here, t1, t2));
    if !there.is_empty() {
        m.push(select(&there));
        m.push(message(
            json!({"type": "do_attack_move_to", "position": [1300.0, 950.0, 0.0]}),
        ));
    }
    m
}

/// The enemy's living objects of `template` within `r` of `p`, nearest first.
fn enemy_near(w: &World, template: &str, p: [f32; 2], r: f32) -> Vec<u32> {
    let core = w.core();
    let mut v: Vec<(f32, u32)> = core
        .objects()
        .filter(|o| {
            core.templates()[o.template].name == template
                && o.actor.player != human(w)
                && o.actor.health > 0.0
        })
        .map(|o| {
            (
                hypot(o.position[0] - p[0], o.position[1] - p[1]),
                o.actor.id,
            )
        })
        .filter(|&(d, _)| d < r)
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.into_iter().map(|(_, id)| id).collect()
}

/// md_gla03's second objective: the army destroys the fire bases guarding the power
/// plants on the palace island, and Rebels from the captured barracks research
/// capturing and take the plants that would power the Particle Cannon.
fn gla03_power(w: &World) -> Vec<Message> {
    const PLANTS: [f32; 2] = [1700.0, 1530.0];
    let plants = enemy_near(w, "AmericaPowerPlant", PLANTS, 400.0);
    let mut m = rebel_capture_ids(w, 8, &plants);
    let bases = enemy_near(w, "AmericaFireBase", PLANTS, 700.0);
    if let Some(&base) = bases.first() {
        // The Particle Cannon burns the fire bases one by one.
        if let Some(pc) = built(w, "AmericaParticleCannonUplink")
            && gla03_cannon_ready(w)
        {
            let at = w.core().object(base).unwrap().position;
            m.push(select(&[pc]));
            m.push(message(json!({"type": "do_special_power_at_location", "power": "SuperweaponParticleUplinkCannon", "position": at, "angle": 0.0, "source": pc})));
        }
        return m;
    }
    // Then the army and the Rebels go to the plants, where the Rebels can see them.
    let far: Vec<u32> = gla03_army(w)
        .into_iter()
        .filter(|&id| {
            let p = w.core().object(id).unwrap().position;
            !gla03_island1(w, p) && idle(w, id) && hypot(p[0] - PLANTS[0], p[1] - PLANTS[1]) > 300.0
        })
        .collect();
    if !far.is_empty() {
        m.push(select(&far));
        m.push(message(
            json!({"type": "do_attack_move_to", "position": [PLANTS[0], PLANTS[1], 0.0]}),
        ));
    }
    m
}

/// md_gla03's third island comes within 220 of the second's west shore: the army
/// there sees its north-east corner for a Sneak Attack. Once the player reaches the
/// island, SUB-HELP - Arms Dealer-01 reveals RALLY-ArmsDealer-01 for good, where
/// later Sneak Attacks open.
const GLA03_ISLAND2_SHORE: [f32; 3] = [1010.0, 1380.0, 0.0];
const GLA03_ISLAND3_CORNER: [f32; 3] = [960.0, 1620.0, 0.0];
const GLA03_ISLAND3_SITE: [f32; 3] = [326.0, 2176.0, 0.0];

/// The captured Particle Cannon's uplink power is ready.
fn gla03_cannon_ready(w: &World) -> bool {
    built(w, "AmericaParticleCannonUplink").is_some_and(|pc| {
        w.core()
            .special_power_ready_frame(pc, "SuperweaponParticleUplinkCannon")
            .is_some_and(|f| f <= w.tick())
    })
}

/// The human's finished Sneak Attack tunnel within 300 of `site`.
fn sneak_tunnel_at(w: &World, site: [f32; 3]) -> Option<u32> {
    all_built(w, "GLASneakAttackTunnelNetwork")
        .into_iter()
        .find(|&t| {
            let p = w.core().object(t).unwrap().position;
            hypot(p[0] - site[0], p[1] - site[1]) < 300.0
        })
}

/// The command center opens a Sneak Attack at the legal site nearest `site` whenever
/// none stands there;
/// `units` (Jarmen Kell first) enter the tunnel network at `home` (up to
/// MaxTunnelCapacity) and the riders leave at the Sneak Attack tunnel.
fn sneak_ride(w: &World, site: [f32; 3], home: u32, units: Vec<u32>) -> Vec<Message> {
    let mut m = vec![];
    let sneak = sneak_tunnel_at(w, site);
    if let Some(cc) = built(w, "GLACommandCenter")
        && sneak.is_none()
        && w.core()
            .special_power_ready_frame(cc, "SuperweaponSneakAttack")
            .is_some_and(|f| f <= w.tick())
        && let Some(site) = sneak_site(w, cc, [site[0], site[1]])
    {
        m.push(select(&[cc]));
        m.push(message(json!({"type": "do_special_power_at_location", "power": "SuperweaponSneakAttack", "position": site, "angle": 0.0, "source": cc})));
    }
    let riders = w.core().riders(home);
    if let Some(sneak) = sneak
        && !riders.is_empty()
    {
        m.push(select(&[sneak]));
        m.push(message(json!({"type": "evacuate"})));
    }
    let core = w.core();
    let mut units = units;
    units.sort_by_key(|&id| {
        core.templates()[core.object(id).unwrap().template].name != "GLAInfantryJarmenKell"
    });
    let entering: Vec<u32> = units
        .into_iter()
        .filter(|&id| idle(w, id))
        .take(10usize.saturating_sub(riders.len()))
        .collect();
    if !entering.is_empty() {
        m.push(select(&entering));
        m.push(message(json!({"type": "enter", "target": home})));
    }
    m
}

/// md_gla03's third island: its trigger area, or the corner by the second island
/// that lies outside it.
fn gla03_island3_land(w: &World, p: [f32; 3]) -> bool {
    let c = GLA03_ISLAND3_CORNER;
    in_area(w, "ISLAND-03", p) || p[1] > 1500.0 && hypot(p[0] - c[0], p[1] - c[1]) < 250.0
}

/// The army goes to the second island's west shore, then rides to a Sneak Attack
/// tunnel on the third island's corner it sees and fights the arms dealer's guard,
/// so the arms dealer passes to the player.
fn gla03_island3(w: &World) -> Vec<Message> {
    let Some(home) = gla03_home_tunnel(w) else {
        return vec![];
    };
    let near = |id: u32| gla03_island3_land(w, w.core().object(id).unwrap().position);
    let (there, here): (Vec<u32>, Vec<u32>) = gla03_army(w).into_iter().partition(|&id| near(id));
    let here: Vec<u32> = here
        .into_iter()
        .filter(|&id| !gla03_island1(w, w.core().object(id).unwrap().position))
        .collect();
    let corner = [GLA03_ISLAND3_CORNER[0], GLA03_ISLAND3_CORNER[1]];
    if there.is_empty()
        && sneak_tunnel_at(w, GLA03_ISLAND3_CORNER).is_none()
        && built(w, "GLACommandCenter").is_some_and(|cc| sneak_site(w, cc, corner).is_none())
    {
        let idle: Vec<u32> = here.into_iter().filter(|&id| idle(w, id)).collect();
        if !idle.is_empty() {
            return vec![
                select(&idle),
                message(json!({"type": "do_attack_move_to", "position": GLA03_ISLAND2_SHORE})),
            ];
        }
        return vec![];
    }
    let mut m = sneak_ride(w, GLA03_ISLAND3_CORNER, home, here);
    if !there.is_empty() {
        m.push(select(&there));
        m.push(message(
            json!({"type": "do_attack_move_to", "position": [326.0, 2176.0, 0.0]}),
        ));
    }
    m
}

/// md_gla03's third island: the arms dealers build Scorpions and Quad Cannons,
/// which join the army there; it destroys the Patriots guarding the GLA base
/// (STRUCTURE-Patriot-03 and -04), so its command center and black market pass to
/// the player.
fn gla03_island3_base(w: &World) -> Vec<Message> {
    // $1600 stays back for Jarmen Kell.
    let mut m = if money(w) >= 1600 + 700 {
        gla_economy(w, 0, true, false)
    } else {
        vec![]
    };
    // Two Quad Cannons ride with the island's army against TEAM-Task-C's Comanches,
    // which the player's arrival at AREA-Perimeter-C sends out.
    if let Some(dealer) = built(w, "GLAArmsDealer")
        && queued(w, dealer) == 0
        && money(w) >= 700
        && units_of(w, "GLAVehicleQuadCannon")
            .into_iter()
            .filter(|&id| !gla03_island1(w, w.core().object(id).unwrap().position))
            .count()
            < 2
    {
        m.push(select(&[dealer]));
        m.push(message(json!({"type": "queue_unit_create", "unit": "GLAVehicleQuadCannon", "production_id": w.tick()})));
    }
    let Some(home) = gla03_home_tunnel(w) else {
        return m;
    };
    let (there, here): (Vec<u32>, Vec<u32>) = gla03_army(w)
        .into_iter()
        .filter(|&id| !gla03_island1(w, w.core().object(id).unwrap().position))
        .partition(|&id| gla03_island3_land(w, w.core().object(id).unwrap().position));
    m.extend(sneak_ride(w, GLA03_ISLAND3_SITE, home, here));
    let patriots: Vec<u32> = ["STRUCTURE-Patriot-03", "STRUCTURE-Patriot-04"]
        .into_iter()
        .filter_map(|n| named(w, n))
        .filter(|&id| w.core().object(id).is_some_and(|o| o.actor.health > 0.0))
        .collect();
    if let Some(&target) = patriots.first() {
        // The Particle Cannon burns the Patriots one by one.
        if let Some(pc) = built(w, "AmericaParticleCannonUplink")
            && gla03_cannon_ready(w)
        {
            let at = w.core().object(target).unwrap().position;
            m.push(select(&[pc]));
            m.push(message(json!({"type": "do_special_power_at_location", "power": "SuperweaponParticleUplinkCannon", "position": at, "angle": 0.0, "source": pc})));
        }
        if !there.is_empty() {
            m.push(select(&there));
            m.push(message(
                json!({"type": "do_attack_move_to", "position": [326.0, 2176.0, 0.0]}),
            ));
        }
    } else if there.len() >= 8 {
        m.push(select(&there));
        m.push(message(
            json!({"type": "do_attack_move_to", "position": [1295.0, 3448.0, 0.0]}),
        ));
    } else if !there.is_empty() {
        m.push(select(&there));
        m.push(message(
            json!({"type": "do_attack_move_to", "position": [326.0, 2176.0, 0.0]}),
        ));
    }
    m
}

/// Response-Initial-Cond-01-C sends TEAM-Task-C's Comanches whenever the player
/// stands in AREA-Perimeter-C: with the Black Market's base taken, the player sells
/// what was captured there (and the arms dealers, done building) and the army falls
/// back to the third island.
fn gla03_leave_perimeter(w: &World) -> Vec<Message> {
    let core = w.core();
    let mut m = vec![];
    let inside: Vec<(u32, bool)> = core
        .objects()
        .filter(|o| {
            o.actor.player == human(w)
                && o.actor.health > 0.0
                && core.contained_by(o.actor.id).is_none()
                && in_area(w, "AREA-Perimeter-C", o.position)
        })
        .map(|o| {
            (
                o.actor.id,
                core.templates()[o.template].is_kind_of("STRUCTURE"),
            )
        })
        .collect();
    let dealers = all_built(w, "GLAArmsDealer")
        .into_iter()
        .map(|id| (id, true));
    for (id, _) in inside
        .iter()
        .copied()
        .filter(|&(_, structure)| structure)
        .chain(dealers)
    {
        m.push(select(&[id]));
        m.push(message(json!({"type": "sell"})));
    }
    let army: Vec<u32> = inside
        .iter()
        .filter(|&&(id, structure)| !structure && idle(w, id))
        .map(|&(id, _)| id)
        .collect();
    if !army.is_empty() {
        m.push(select(&army));
        m.push(message(
            json!({"type": "do_attack_move_to", "position": GLA03_ISLAND3_SITE}),
        ));
    }
    m
}

/// md_gla03's aircraft carrier lies off the US base's north shore, the only land
/// within Jarmen Kell's ShroudClearingRange (400) of its hull. The shore's water edge
/// lies north of the MAINLAND trigger area, so a lookout there sends out none of the
/// mainland's responses (Respond-Initial-Cond-01-A/B/C). Patriot batteries
/// (StealthDetectorUpdate, DetectionRange 200) guard the shore; with the west one
/// burned, the lookout is out of the east one's range.
const GLA03_SHORE_PATRIOT: [f32; 3] = [3179.0, 597.0, 10.0];
const GLA03_LOOKOUT: [f32; 3] = [3300.0, 555.0, 0.0];
/// The Sneak Attack opens west of the lookout: its riders leave on the tunnel's east
/// side, which must stay out of the east battery's DetectionRange.
const GLA03_LANDING: [f32; 2] = [3230.0, 555.0];

/// The legal Sneak Attack site nearest `near`, as the placement cursor shows it
/// (visible, clear ground), outside md_gla03's MAINLAND trigger area.
fn sneak_site(w: &World, cc: u32, near: [f32; 2]) -> Option<[f32; 3]> {
    (0..8).find_map(|r| {
        (0..(8 * r).max(1)).find_map(|k| {
            let a = k as f32 * std::f32::consts::TAU / (8 * r).max(1) as f32;
            let p = [
                near[0] + 20.0 * r as f32 * rsage_compat::numeric::cos(a),
                near[1] + 20.0 * r as f32 * rsage_compat::numeric::sin(a),
                0.0,
            ];
            (!in_area(w, "MAINLAND", p)
                && w.core()
                    .placement_legal(cc, "GLASneakAttackTunnelNetwork", p, 0.0))
            .then_some(p)
        })
    })
}

/// md_gla03's last objective: Jarmen Kell (trained at the barracks when he is lost)
/// waits in the tunnel network. With both superweapons ready the Particle Cannon burns the shore
/// Patriot, and while its ViewObject shows the shore a Sneak Attack opens there
/// (Reached MAINLAND). Kell leaves it for the lookout and, stealthed, keeps the
/// aircraft carrier in sight until the cannon is ready again (Win Condition-01). The
/// mission removes the radar van and its scan.
fn gla03_mainland(w: &World) -> Vec<Message> {
    // Jarmen Kell holds until the plants have their Stinger Site.
    let (mut m, defended) = gla03_stinger(w);
    let (Some(home), Some(cc), Some(pc)) = (
        gla03_home_tunnel(w),
        built(w, "GLACommandCenter"),
        built(w, "AmericaParticleCannonUplink"),
    ) else {
        return m;
    };
    let ready = |id, power| {
        w.core()
            .special_power_ready_frame(id, power)
            .is_some_and(|f| f <= w.tick())
    };
    let is_kell = |id: &u32| {
        let core = w.core();
        core.templates()[core.object(*id).unwrap().template].name == "GLAInfantryJarmenKell"
    };
    let inside = w.core().riders(home).iter().any(is_kell);
    if let Some(kell) = units_of(w, "GLAInfantryJarmenKell").first().copied() {
        let p = w.core().object(kell).unwrap().position;
        let to = GLA03_LOOKOUT;
        let ashore = in_area(w, "MAINLAND", p) || hypot(p[0] - to[0], p[1] - to[1]) < 300.0;
        if !idle(w, kell)
            || ashore && hypot(p[0] - to[0], p[1] - to[1]) < 20.0
            || !ashore && !defended
        {
            return m;
        }
        // He rides from a tunnel on his own island (the network shares its riders); on
        // the third island, or with his island's tunnels hunted down by the
        // Comanches, a Sneak Attack opens one by him.
        let island = gla03_island_of(w, p);
        let mut door = ["GLATunnelNetworkNoSpawn", "GLASneakAttackTunnelNetwork"]
            .into_iter()
            .flat_map(|t| all_built(w, t))
            .find(|&t| gla03_island_of(w, w.core().object(t).unwrap().position) == island);
        let near = if gla03_island3_land(w, p) {
            door = sneak_tunnel_at(w, GLA03_ISLAND3_SITE)
                .or_else(|| sneak_tunnel_at(w, GLA03_ISLAND3_CORNER));
            [GLA03_ISLAND3_SITE[0], GLA03_ISLAND3_SITE[1]]
        } else {
            [p[0], p[1]]
        };
        if door.is_none()
            && ready(cc, "SuperweaponSneakAttack")
            && let Some(site) = sneak_site(w, cc, near)
        {
            m.push(select(&[cc]));
            m.push(message(json!({"type": "do_special_power_at_location", "power": "SuperweaponSneakAttack", "position": site, "angle": 0.0, "source": cc})));
        }
        if ashore {
            m.push(select(&[kell]));
            m.push(message(json!({"type": "do_move_to", "position": to})));
        } else if let Some(door) = door {
            m.push(select(&[kell]));
            m.push(message(json!({"type": "enter", "target": door})));
        }
        return m;
    }
    if !inside {
        if let Some(barracks) = built(w, "GLABarracks")
            && queued(w, barracks) == 0
            && money(w) >= 1500
        {
            m.push(select(&[barracks]));
            m.push(message(json!({"type": "queue_unit_create", "unit": "GLAInfantryJarmenKell", "production_id": w.tick()})));
        }
        return m;
    }
    if let Some(sneak) = sneak_tunnel_at(w, GLA03_LOOKOUT) {
        m.push(select(&[sneak]));
        m.push(message(json!({"type": "evacuate"})));
    } else if !ready(cc, "SuperweaponSneakAttack") {
    } else if let Some(site) = sneak_site(w, cc, GLA03_LANDING) {
        m.push(select(&[cc]));
        m.push(message(json!({"type": "do_special_power_at_location", "power": "SuperweaponSneakAttack", "position": site, "angle": 0.0, "source": cc})));
    } else if ready(pc, "SuperweaponParticleUplinkCannon") {
        m.push(select(&[pc]));
        m.push(message(json!({"type": "do_special_power_at_location", "power": "SuperweaponParticleUplinkCannon", "position": GLA03_SHORE_PATRIOT, "angle": 0.0, "source": pc})));
    }
    m
}

#[test]
fn gla03_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_gla03/md_gla03.map", "easy") else {
        return;
    };
    let steps = [
        Step {
            name: "take the particle cannon",
            repeat: Some(300),
            ready: |w| flag(w, "INTRO_DONE"),
            orders: |w| {
                let units = gla03_army(w);
                vec![
                    select(&units),
                    message(json!({"type": "do_attack_move_to", "position": [1251.0, 273.0, 0.0]})),
                ]
            },
        },
        Step {
            name: "cross to the palace island",
            repeat: Some(150),
            ready: |w| flag(w, "BOOL-ThePlayerCapturedPC"),
            orders: gla03_island2,
        },
        Step {
            name: "capture the power plants",
            repeat: Some(150),
            ready: |w| {
                flag(w, "BOOL-Eliminated-TEAM-Tanks-01") && built(w, "GLABarracks").is_some()
            },
            orders: |w| {
                let mut m = gla03_hold_pc(w);
                m.extend(gla03_power(w));
                m
            },
        },
        Step {
            name: "sneak onto the third island",
            repeat: Some(150),
            ready: |w| all_built(w, "AmericaPowerPlant").len() >= 2,
            orders: |w| {
                let mut m = gla03_hold_pc(w);
                m.extend(gla03_guard_plants(w));
                m.extend(gla03_island3(w));
                m
            },
        },
        Step {
            name: "take the third island's GLA base",
            repeat: Some(150),
            ready: |w| built(w, "GLAArmsDealer").is_some(),
            orders: |w| {
                let mut m = gla03_hold_pc(w);
                m.extend(gla03_guard_plants(w));
                m.extend(gla03_island3_base(w));
                m
            },
        },
        Step {
            name: "sight the carrier from the mainland",
            repeat: Some(30),
            ready: |w| built(w, "GLABlackMarket").is_some(),
            orders: |w| {
                let mut m = gla03_hold_pc(w);
                m.extend(gla03_guard_plants(w));
                m.extend(gla03_leave_perimeter(w));
                m.extend(gla03_mainland(w));
                m
            },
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
        70_000,
    );
    eprintln!("{log:?}");
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
    next_mission_starts("maps/md_gla04/md_gla04.map");
}

/// md_gla04's unmanned vehicles (snipered by the setup Kells) within `r` of `p`.
fn unmanned_near(w: &World, p: [f32; 2], r: f32) -> Vec<u32> {
    let core = w.core();
    core.objects()
        .filter(|o| {
            o.actor.health > 0.0
                && o.disabled_types(w.tick()).unmanned
                && hypot(o.position[0] - p[0], o.position[1] - p[1]) < r
        })
        .map(|o| o.actor.id)
        .collect()
}

/// Each of `vehicles` gets the nearest infantryman of `crews` sent into it (a
/// Hijacker steals an enemy's).
fn crew(w: &World, crews: &[u32], vehicles: &[u32]) -> Vec<Message> {
    let mut crews = crews.to_vec();
    let mut m = vec![];
    for &v in vehicles {
        let p = w.core().object(v).unwrap().position;
        let Some(i) = (0..crews.len()).min_by(|&a, &b| {
            let d = |id: u32| {
                let q = w.core().object(id).unwrap().position;
                hypot(q[0] - p[0], q[1] - p[1])
            };
            d(crews[a]).total_cmp(&d(crews[b]))
        }) else {
            break;
        };
        m.push(select(&[crews.swap_remove(i)]));
        m.push(message(json!({"type": "enter", "target": v})));
    }
    m
}

/// md_gla04's units: the human's selectable infantry and vehicles, transports too.
fn gla04_units(w: &World) -> Vec<u32> {
    let core = w.core();
    core.objects()
        .filter(|o| {
            let t = &core.templates()[o.template];
            o.actor.player == human(w)
                && o.actor.health > 0.0
                && t.is_kind_of("SELECTABLE")
                && (t.is_kind_of("VEHICLE") || t.is_kind_of("INFANTRY"))
                && !t.is_kind_of("AIRCRAFT")
                && core.contained_by(o.actor.id).is_none()
        })
        .map(|o| o.actor.id)
        .collect()
}

fn of_template(w: &World, ids: &[u32], name: &str) -> Vec<u32> {
    let core = w.core();
    ids.iter()
        .copied()
        .filter(|&id| core.templates()[core.object(id).unwrap().template].name == name)
        .collect()
}

/// md_gla04's west team: Jarmen Kell's Hijackers steal the Crusader and Humvees
/// guarding the road to the ferry (Get Ferry), then the team goes to it.
fn gla04_team_a(w: &World, a: &[u32]) -> Vec<Message> {
    if a.is_empty() {
        return vec![];
    }
    let c = center(w, a);
    let core = w.core();
    let vehicles: Vec<u32> = core
        .objects()
        .filter(|o| {
            let t = &core.templates()[o.template];
            o.actor.player != human(w)
                && o.actor.health > 0.0
                && t.is_kind_of("VEHICLE")
                && !t.is_kind_of("AIRCRAFT")
                && core.player_enemies(human(w), o.actor.player)
                && hypot(o.position[0] - c[0], o.position[1] - c[1]) < 600.0
        })
        .map(|o| o.actor.id)
        .collect();
    let hijackers: Vec<u32> = of_template(w, a, "GLAInfantryHijacker")
        .into_iter()
        .filter(|&id| idle(w, id))
        .collect();
    let m = crew(w, &hijackers, &vehicles);
    if !m.is_empty() {
        return m;
    }
    let idle: Vec<u32> = a.iter().copied().filter(|&id| idle(w, id)).collect();
    if idle.is_empty() {
        return vec![];
    }
    vec![
        select(&idle),
        message(json!({"type": "do_move_to", "position": [300.0, 1200.0, 0.0]})),
    ]
}

fn owned(w: &World, name: &str) -> bool {
    named(w, name).is_some_and(|id| {
        w.core()
            .object(id)
            .is_some_and(|o| o.actor.player == human(w) && o.actor.health > 0.0)
    })
}

fn gone(w: &World, name: &str) -> bool {
    named(w, name).is_none_or(|id| w.core().object(id).is_none_or(|o| o.actor.health <= 0.0))
}

/// Team B's infantry crews the unmanned Radar Van (Obtain Radar Van).
fn gla04_radar_van(w: &World) -> Vec<Message> {
    let Some(van) = named(w, "RV_Van1").filter(|_| !owned(w, "RV_Van1")) else {
        return vec![];
    };
    let core = w.core();
    let Some(rebel) = gla04_van_crew(w) else {
        // Team B rode in the Technicals: everyone gets out.
        let carriers: Vec<u32> = gla04_army(w)
            .into_iter()
            .filter(|&id| !core.riders(id).is_empty())
            .collect();
        if carriers.is_empty() {
            return vec![];
        }
        return vec![select(&carriers), message(json!({"type": "evacuate"}))];
    };
    if !idle(w, rebel) {
        return vec![];
    }
    crew(w, &[rebel], &[van])
}

/// The Rebel of team B nearest the Radar Van, who crews it.
fn gla04_van_crew(w: &World) -> Option<u32> {
    let core = w.core();
    let van = core.object(named(w, "RV_Van1")?)?.position;
    of_template(w, &gla04_army(w), "GLAInfantryRebel")
        .into_iter()
        .min_by(|&a, &b| {
            let d = |id: u32| {
                let p = core.object(id).unwrap().position;
                hypot(p[0] - van[0], p[1] - van[1])
            };
            d(a).total_cmp(&d(b))
        })
}

/// md_gla04's beach (a pocket below the cliffs until the reservoir drains).
fn gla04_on_beach(p: [f32; 3]) -> bool {
    (1100.0..1800.0).contains(&p[0]) && (1150.0..2650.0).contains(&p[1])
}

/// Team B's army: the human's units off the beach, the Radar Van apart.
fn gla04_army(w: &World) -> Vec<u32> {
    let core = w.core();
    gla04_units(w)
        .into_iter()
        .filter(|&id| {
            let o = core.object(id).unwrap();
            !gla04_on_beach(o.position) && core.templates()[o.template].name != "GLAVehicleRadarVan"
        })
        .collect()
}

/// The army's idle Hijackers steal the enemy vehicles near it (not from a bridge,
/// where CrateCollide::isValidToExecute refuses one above the terrain); the rest
/// attack-move to `to`.
fn gla04_advance(w: &World, to: [f32; 2]) -> Vec<Message> {
    let mut m = gla04_radar_van(w);
    let crew_id = (!owned(w, "RV_Van1")).then(|| gla04_van_crew(w)).flatten();
    let army: Vec<u32> = gla04_army(w)
        .into_iter()
        .filter(|&id| Some(id) != crew_id)
        .collect();
    if army.is_empty() {
        return m;
    }
    let core = w.core();
    let c = center(w, &army);
    let vehicles: Vec<u32> = core
        .objects()
        .filter(|o| {
            let t = &core.templates()[o.template];
            o.actor.player == 1001
                && o.actor.health > 0.0
                && t.is_kind_of("VEHICLE")
                && !t.is_kind_of("AIRCRAFT")
                && !t.is_kind_of("IMMUNE_TO_CAPTURE")
                && hypot(o.position[0] - c[0], o.position[1] - c[1]) < 450.0
        })
        .map(|o| o.actor.id)
        .collect();
    let idle_army: Vec<u32> = army.iter().copied().filter(|&id| idle(w, id)).collect();
    let hijackers = of_template(w, &idle_army, "GLAInfantryHijacker");
    let stealing = crew(w, &hijackers, &vehicles);
    let busy: Vec<u32> = hijackers.iter().copied().take(stealing.len() / 2).collect();
    m.extend(stealing);
    let rest: Vec<u32> = idle_army
        .into_iter()
        .filter(|&id| {
            let p = core.object(id).unwrap().position;
            !busy.contains(&id) && hypot(p[0] - to[0], p[1] - to[1]) > 150.0
        })
        .collect();
    if !rest.is_empty() {
        m.push(select(&rest));
        m.push(message(
            json!({"type": "do_attack_move_to", "position": [to[0], to[1], 0.0]}),
        ));
    }
    m
}

/// One infantryman garrisons the Valve Station, which drains the coolant reservoir
/// (If Station Garrisoned); the rest of the army waits by it.
/// The camouflaged Rebel (Upgrade_GLACamouflage) who slips past the bridge guards to
/// the Valve Station: the first of team B's Rebels.
fn gla04_runner(w: &World) -> Option<u32> {
    of_template(w, &gla04_army(w), "GLAInfantryRebel")
        .into_iter()
        .min()
}

/// Over the west bridge (L5) to its south bank, below the Valve Station.
const GLA04_BRIDGE_LANE: [[f32; 2]; 2] = [[2080.0, 930.0], [1990.0, 1340.0]];

/// The runner garrisons the Valve Station (If Station Garrisoned drains the reservoir).
fn gla04_valve(w: &World) -> Vec<Message> {
    let (Some(station), Some(rebel)) = (named(w, "Valve_Station"), gla04_runner(w)) else {
        return vec![];
    };
    if w.core().object(station).unwrap().actor.player == human(w) || !idle(w, rebel) {
        return vec![];
    }
    vec![
        select(&[rebel]),
        message(json!({"type": "enter", "target": station})),
    ]
}

const GLA04_SYMPATHIZERS: [f32; 2] = [2720.0, 680.0];
/// The staging ground north of the west bridge, out of its guards' range.
const GLA04_BRIDGE_NORTH: [f32; 2] = [2130.0, 860.0];

fn gla04_within(w: &World, id: u32, p: [f32; 2], r: f32) -> bool {
    let q = w.core().object(id).unwrap().position;
    hypot(q[0] - p[0], q[1] - p[1]) < r
}

/// Whether the script `name` has run its actions.
fn ran(w: &World, name: &str) -> bool {
    w.core()
        .script_engine()
        .unwrap()
        .fired
        .iter()
        .any(|f| f.2 == name)
}

/// md_gla04's lane from the beach down the demo-trapped west shore (GLADemoTrap's
/// TriggerDetonationRange 40 kept clear), round the south loop and up into the beach
/// prison camp (POW_Team_B_Area).
const GLA04_LANE: [[f32; 2]; 18] = [
    [1330.0, 1650.0],
    [1350.0, 1720.0],
    [1385.0, 1800.0],
    [1390.0, 1905.0],
    [1400.0, 2000.0],
    [1200.0, 2060.0],
    [1060.0, 2140.0],
    [1030.0, 2260.0],
    [1030.0, 2400.0],
    [1100.0, 2470.0],
    [1300.0, 2500.0],
    [1590.0, 2480.0],
    [1600.0, 2340.0],
    [1650.0, 2150.0],
    [1640.0, 1900.0],
    [1610.0, 1700.0],
    [1560.0, 1580.0],
    [1540.0, 1590.0],
];

/// md_gla04's beach squad: the units below the plateau west of the Valve Station.
fn gla04_squad(w: &World) -> Vec<u32> {
    let core = w.core();
    gla04_units(w)
        .into_iter()
        .filter(|&id| {
            let o = core.object(id).unwrap();
            let p = o.position;
            let name = &core.templates()[o.template].name;
            name != "GLAVehicleRadarVan"
                && name != "CivilianVehicleFerry"
                && p[1] > 1150.0
                && !(p[0] > 1750.0 && p[1] < 1750.0)
        })
        .collect()
}

/// Each idle unit of `ids` walks `lane`: to its nearest lane point, or on to the
/// next once there.
fn gla04_follow(w: &World, ids: &[u32], lane: &[[f32; 2]]) -> Vec<Message> {
    let mut by: Vec<(usize, Vec<u32>)> = vec![];
    for &id in ids.iter().filter(|&&id| idle(w, id)) {
        let q = w.core().object(id).unwrap().position;
        let d = |p: [f32; 2]| hypot(p[0] - q[0], p[1] - q[1]);
        let k = (0..lane.len())
            .min_by(|&a, &b| d(lane[a]).total_cmp(&d(lane[b])))
            .unwrap();
        let to = if d(lane[k]) < 40.0 {
            (k + 1).min(lane.len() - 1)
        } else {
            k
        };
        if to == k && d(lane[k]) < 40.0 {
            continue;
        }
        match by.iter_mut().find(|(t, _)| *t == to) {
            Some((_, v)) => v.push(id),
            None => by.push((to, vec![id])),
        }
    }
    let mut m = vec![];
    for (to, v) in by {
        m.push(select(&v));
        m.push(message(
            json!({"type": "do_move_to", "position": [lane[to][0], lane[to][1], 0.0]}),
        ));
    }
    m
}

/// The human's Tomahawks (stolen from the pocket by the beach prison camp).
fn gla04_owned_tomahawks(w: &World) -> Vec<u32> {
    of_template(w, &gla04_units(w), "AmericaVehicleTomahawk")
}

/// Where the Tomahawks stand to reach both bridge batteries over the cliff.
const GLA04_TOMAHAWK_SPOT: [f32; 2] = [1695.0, 1335.0];

/// md_gla04 before the reservoir drains, by each team's progress. Team B takes the
/// Radar Van and frees the sympathizers, then waits north of the west bridge (its
/// Patriots detect the camouflaged Rebels) until the batteries fall, when its
/// runner garrisons the Valve Station. The beach team walks the south loop clear of
/// the demo traps into the prison camp (If In Vicinity Team B), steals the two
/// Tomahawks (When Tomahawks Captured), takes the artillery platform with a Rebel
/// (Upgrade_InfantryCaptureBuilding) and shells the bridge guards over the cliff.
fn gla04_before_drain(w: &World) -> Vec<Message> {
    let mut m = vec![];
    // Team B.
    if !ran(w, "If In Vicinity Sympathizer") || !owned(w, "RV_Van1") {
        m.extend(gla04_advance(w, GLA04_SYMPATHIZERS));
    } else if !(gone(w, "Bridge_Battery1") && gone(w, "Bridge_Battery2")) {
        let army: Vec<u32> = gla04_army(w)
            .into_iter()
            .filter(|&id| idle(w, id) && !gla04_within(w, id, GLA04_BRIDGE_NORTH, 120.0))
            .collect();
        if !army.is_empty() {
            m.push(select(&army));
            m.push(message(json!({"type": "do_move_to", "position": [GLA04_BRIDGE_NORTH[0], GLA04_BRIDGE_NORTH[1], 0.0]})));
        }
    } else if let Some(runner) = gla04_runner(w) {
        if gla04_within(w, runner, GLA04_BRIDGE_LANE[1], 40.0) {
            m.extend(gla04_valve(w));
        } else {
            m.extend(gla04_follow(w, &[runner], &GLA04_BRIDGE_LANE));
        }
    }
    // The beach team.
    let squad = gla04_squad(w);
    if !ran(w, "If In Vicinity Team B") {
        m.extend(gla04_follow(w, &squad, &GLA04_LANE));
        return m;
    }
    let core = w.core();
    let idle_squad: Vec<u32> = squad.iter().copied().filter(|&id| idle(w, id)).collect();
    let tomahawks: Vec<u32> = core
        .objects()
        .filter(|o| {
            o.actor.player == 1001
                && o.actor.health > 0.0
                && core.templates()[o.template].name == "AmericaVehicleTomahawk"
        })
        .map(|o| o.actor.id)
        .collect();
    m.extend(crew(
        w,
        &of_template(w, &idle_squad, "GLAInfantryHijacker"),
        &tomahawks,
    ));
    if let Some(platform) = named(w, "Artillery1")
        && core
            .object(platform)
            .is_some_and(|o| o.actor.player != human(w))
        && let Some(&rebel) = of_template(w, &idle_squad, "GLAInfantryRebel").first()
    {
        m.push(select(&[rebel]));
        m.push(message(json!({"type": "do_special_power_at_object", "power": "SpecialAbilityRebelCaptureBuilding", "target": platform, "source": null})));
    }
    let targets: Vec<u32> = ["Bridge_Battery2", "Bridge_Battery1"]
        .into_iter()
        .filter(|n| !gone(w, n))
        .filter_map(|n| named(w, n))
        .collect();
    for t in gla04_owned_tomahawks(w)
        .into_iter()
        .filter(|&id| idle(w, id))
    {
        m.push(select(&[t]));
        if !gla04_within(w, t, GLA04_TOMAHAWK_SPOT, 30.0) {
            m.push(message(json!({"type": "do_move_to", "position": [GLA04_TOMAHAWK_SPOT[0], GLA04_TOMAHAWK_SPOT[1], 0.0]})));
        } else if let Some(&target) = targets.first() {
            m.push(message(
                json!({"type": "do_attack_object", "target": target}),
            ));
        }
    }
    m
}

/// Everyone the human fights with in md_gla04 once the reservoir is drained: the
/// selectable units, the Radar Van apart.
fn gla04_force(w: &World) -> Vec<u32> {
    let core = w.core();
    gla04_units(w)
        .into_iter()
        .filter(|&id| {
            let name = &core.templates()[core.object(id).unwrap().template].name;
            let p = core.object(id).unwrap().position;
            // Team B holds the east bank north of the bunker line (Bottom_Half).
            let team_b = p[0] > 1900.0 && p[1] < 1750.0;
            // What no longer fit on the ferry stays at its west landing.
            let ashore = hypot(p[0] - 433.0, p[1] - 1195.0) < 300.0;
            name != "GLAVehicleRadarVan"
                && !ashore
                && name != "CivilianVehicleFerry"
                && name != "GLAInfantryJarmenKell"
                && name != "ToxicSupplyTruck"
                && !team_b
        })
        .collect()
}

/// The town's south exit, past the Patriot and the Missile Defender bunker that hold
/// it, then east around the cliffs to the power plants' plateau.
const GLA04_SOUTH_LANE: [[f32; 2]; 10] = [
    [1320.0, 3300.0],
    [1320.0, 3400.0],
    [1610.0, 3400.0],
    [1810.0, 3430.0],
    [2000.0, 3260.0],
    [2080.0, 3160.0],
    [2270.0, 3050.0],
    [2430.0, 2850.0],
    [2500.0, 2650.0],
    [2620.0, 2600.0],
];

/// From the power plants back west round the cliffs to the toxin trucks' road.
const GLA04_WEST_LANE: [[f32; 2]; 8] = [
    [2530.0, 2630.0],
    [2450.0, 2830.0],
    [2300.0, 3030.0],
    [2100.0, 3110.0],
    [1900.0, 3310.0],
    [1720.0, 3510.0],
    [1720.0, 3610.0],
    GLA04_ROAD_WEST,
];

/// The trucks' road west of the toxin facility, out of its bunkers' reach.
const GLA04_ROAD_WEST: [f32; 2] = [1700.0, 3590.0];

/// Along the trucks' road east into the toxin facility (TF_Area).
const GLA04_FACILITY_LANE: [[f32; 2]; 5] = [
    GLA04_ROAD_WEST,
    [1880.0, 3770.0],
    [2080.0, 3800.0],
    [2280.0, 3790.0],
    [2450.0, 3815.0],
];

/// America's garrisoned bunkers on the trucks' road west and over the docks, each
/// with the point the tractors gather at beyond its Missile Defenders' reach (the
/// one over the facility is out of the trucks' way and left alone).
const GLA04_BUNKERS: [([f32; 2], [f32; 2]); 3] = [
    ([1865.0, 3919.0], GLA04_ROAD_WEST),
    ([2192.0, 3765.0], [1880.0, 3770.0]),
    ([2753.0, 3564.0], [2760.0, 3870.0]),
];

/// The tractors among `ids` empty the first of `bunkers` still garrisoned: they
/// gather at its rally point beyond its Missile Defenders' reach and spray it
/// together, since a lone tractor falls to them. `None` once every bunker is empty.
fn gla04_clear(w: &World, ids: &[u32], bunkers: &[([f32; 2], [f32; 2])]) -> Option<Vec<Message>> {
    let (target, rally) = bunkers
        .iter()
        .find_map(|&(b, r)| gla04_guard(w, &[b], b).map(|t| (t, r)))?;
    let views = w.ai_views().unwrap_or_default();
    let view = |id: u32| views.iter().find(|a| a.id == id);
    let tractors: Vec<u32> = gla04_kind(w, false)
        .into_iter()
        .filter(|id| ids.contains(id))
        .collect();
    if tractors.is_empty() {
        return Some(vec![]);
    }
    let attacking: Vec<u32> = tractors
        .iter()
        .copied()
        .filter(|&id| view(id).and_then(|a| a.goal_object) == Some(target))
        .collect();
    if !attacking.is_empty() {
        // A tractor the defenders have worn down backs off for the next one to draw
        // their fire.
        let core = w.core();
        let worn: Vec<u32> = attacking
            .into_iter()
            .filter(|&id| core.object(id).unwrap().actor.health < 100.0)
            .collect();
        if worn.is_empty() {
            return Some(vec![]);
        }
        return Some(vec![
            select(&worn),
            message(json!({"type": "do_move_to", "position": [rally[0], rally[1], 0.0]})),
        ]);
    }
    let away: Vec<u32> = tractors
        .iter()
        .copied()
        .filter(|&id| !gla04_within(w, id, rally, 80.0))
        .collect();
    if away.is_empty() {
        let core = w.core();
        let fresh: Vec<u32> = tractors
            .iter()
            .copied()
            .filter(|&id| core.object(id).unwrap().actor.health >= 100.0)
            .collect();
        return Some(vec![
            select(if fresh.is_empty() { &tractors } else { &fresh }),
            message(json!({"type": "do_attack_object", "target": target})),
        ]);
    }
    let send: Vec<u32> = away
        .into_iter()
        .filter(|&id| {
            !view(id)
                .and_then(|a| a.goal_position)
                .is_some_and(|g| hypot(g[0] - rally[0], g[1] - rally[1]) < 20.0)
        })
        .collect();
    if send.is_empty() {
        return Some(vec![]);
    }
    Some(vec![
        select(&send),
        message(json!({"type": "do_move_to", "position": [rally[0], rally[1], 0.0]})),
    ])
}

/// The tractors go round the facility's bunker along the trucks' road to the docks,
/// then empty the bunker over the docks from there.
fn gla04_docks_tractors(w: &World) -> Vec<Message> {
    let (east, west): (Vec<u32>, Vec<u32>) = gla04_kind(w, false)
        .into_iter()
        // Arrived at the lane's end (2450, within the 40 `gla04_follow` stops at).
        .partition(|&id| w.core().object(id).unwrap().position[0] > 2400.0);
    let mut m = gla04_follow(w, &west, &GLA04_FACILITY_LANE);
    // Tractors that took up the unpowered Patriot on the road (a base defense they
    // acquire on their own) leave it for the docks.
    let views = w.ai_views().unwrap_or_default();
    let distracted: Vec<u32> = west
        .iter()
        .copied()
        .filter(|&id| views.iter().any(|a| a.id == id && a.goal_object.is_some()))
        .collect();
    if !distracted.is_empty() {
        let end = GLA04_FACILITY_LANE[GLA04_FACILITY_LANE.len() - 1];
        m.push(select(&distracted));
        m.push(message(
            json!({"type": "do_move_to", "position": [end[0], end[1], 0.0]}),
        ));
    }
    if west.is_empty()
        && let Some(c) = gla04_clear(w, &east, &GLA04_BUNKERS[2..])
    {
        m.extend(c);
    }
    m
}

/// North of the reservoir, beyond the airfield's Raptors.
const GLA04_HOLD: [f32; 2] = [1600.0, 1600.0];
/// North of the town, out of its garrisoned shop's reach.
const GLA04_STAGING: [f32; 2] = [1600.0, 2500.0];

/// The unmanned Quad Cannons south of the trucks' road.
const GLA04_QUADS: [f32; 2] = [2240.0, 3995.0];

/// The toxin facility's docks, where new trucks arrive (Extra_ToxTrucks).
const GLA04_DOCKS: [f32; 2] = [2750.0, 3850.0];

/// West of the docks, where the terrorists wait for the attack waves.
const GLA04_TERROR_SPOT: [f32; 2] = [2620.0, 3900.0];

/// North of the checkpoint, beyond its Patriot's and Missile Defenders' reach.
const GLA04_TOWN: [f32; 2] = [1550.0, 2900.0];

/// The force's vehicles (or terrorists).
fn gla04_kind(w: &World, terrorists: bool) -> Vec<u32> {
    let core = w.core();
    gla04_force(w)
        .into_iter()
        .filter(|&id| {
            let t = &core.templates()[core.object(id).unwrap().template];
            if terrorists {
                t.name == "GLAInfantryTerrorist"
            } else {
                t.name == "GLAVehicleToxinTruck"
            }
        })
        .collect()
}

/// The force's idle toxin tractors (or terrorists) attack `target`.
fn gla04_strike(w: &World, terrorists: bool, target: Option<u32>) -> Vec<Message> {
    let ids: Vec<u32> = gla04_kind(w, terrorists)
        .into_iter()
        .filter(|&id| idle(w, id))
        .collect();
    match target {
        Some(target) if !ids.is_empty() => vec![
            select(&ids),
            message(json!({"type": "do_attack_object", "target": target})),
        ],
        _ => vec![],
    }
}

/// America's structure of `name` nearest `p`.
fn gla04_nearest(w: &World, name: &str, p: [f32; 2]) -> Option<u32> {
    let core = w.core();
    core.objects()
        .filter(|o| {
            o.actor.player == 1001
                && o.actor.health > 0.0
                && core.templates()[o.template].name == name
        })
        .min_by(|a, b| {
            let d = |q: [f32; 3]| hypot(q[0] - p[0], q[1] - p[1]);
            d(a.position).total_cmp(&d(b.position))
        })
        .map(|o| o.actor.id)
}

/// The most damaged of America's power plants (BaseRegenerateUpdate heals the ones
/// left alone), the nearest the way in first.
fn gla04_weakest_plant(w: &World) -> Option<u32> {
    let core = w.core();
    core.objects()
        .filter(|o| {
            o.actor.player == 1001
                && o.actor.health > 0.0
                && core.templates()[o.template].name == "AmericaPowerPlant"
        })
        .min_by(|a, b| {
            let key = |o: &rsage_sim::objects::Object| {
                (
                    o.actor.health as i32 / 50,
                    hypot(o.position[0] - 2620.0, o.position[1] - 2600.0) as i32,
                )
            };
            key(a).cmp(&key(b))
        })
        .map(|o| o.actor.id)
}

/// The nearest to `from` of the garrisoned `bunkers` (their Missile Defenders reach
/// the toxin trucks' road), or of America's infantry out by them.
fn gla04_guard(w: &World, bunkers: &[[f32; 2]], from: [f32; 2]) -> Option<u32> {
    let core = w.core();
    core.objects()
        .filter(|o| o.actor.player == 1001 && o.actor.health > 0.0)
        .filter(|o| {
            let t = &core.templates()[o.template];
            let near = |r: f32| {
                bunkers
                    .iter()
                    .any(|b| hypot(o.position[0] - b[0], o.position[1] - b[1]) < r)
            };
            (t.is_kind_of("STRUCTURE") && near(30.0) && !core.riders(o.actor.id).is_empty())
                || (t.is_kind_of("INFANTRY")
                    && core.contained_by(o.actor.id).is_none()
                    && near(150.0))
        })
        .min_by(|a, b| {
            let d = |p: [f32; 3]| hypot(p[0] - from[0], p[1] - from[1]);
            d(a.position).total_cmp(&d(b.position))
        })
        .map(|o| o.actor.id)
}

/// Prison camp C west of the town (Rescue POWs C): a tractor breaks its chain-link
/// fence and drives in, and the prisoners join (If In Vicinity Team C).
fn gla04_free_camp_c(w: &World) -> Vec<Message> {
    if ran(w, "If In Vicinity Team C") {
        return vec![];
    }
    let core = w.core();
    let Some(&tractor) = gla04_kind(w, false).first() else {
        return vec![];
    };
    if !idle(w, tractor) {
        return vec![];
    }
    let fence = core
        .objects()
        .filter(|o| o.actor.health > 0.0 && core.templates()[o.template].name == "ChainLinkFence03")
        .find(|o| hypot(o.position[0] - 997.0, o.position[1] - 2867.0) < 10.0)
        .map(|o| o.actor.id);
    let order = match fence {
        Some(fence) => json!({"type": "do_attack_object", "target": fence}),
        None => json!({"type": "do_move_to", "position": [997.0, 2840.0, 0.0]}),
    };
    vec![select(&[tractor]), message(order)]
}

/// The checkpoint's Patriot and bunker, still standing.
fn gla04_checkpoint(w: &World) -> (Option<u32>, Option<u32>) {
    let at = |name: &str, p: [f32; 2]| {
        gla04_nearest(w, name, p).filter(|&id| gla04_within(w, id, p, 30.0))
    };
    (
        at("AmericaPatriotBattery", [1398.0, 3311.0]),
        at("CivilianBunker01", [1369.0, 3345.0]).filter(|&b| !w.core().riders(b).is_empty()),
    )
}

/// Through the drained reservoir, the infantry crews the unmanned toxin tractors and
/// the Paladin (snipered by the setup Kells); the rest gathers by the tractors.
fn gla04_tractors(w: &World) -> Vec<Message> {
    let core = w.core();
    // The terrorists wait at the prison camp for the airfield and the Patriot.
    let keep = gla04_kind(w, true);
    let force: Vec<u32> = gla04_force(w)
        .into_iter()
        .filter(|&id| idle(w, id) && !keep.contains(&id))
        .collect();
    let (infantry, others): (Vec<u32>, Vec<u32>) = force.into_iter().partition(|&id| {
        core.templates()[core.object(id).unwrap().template].is_kind_of("INFANTRY")
    });
    let mut m = crew(w, &infantry, &unmanned_near(w, [1750.0, 2300.0], 600.0));
    if !others.is_empty() {
        m.push(select(&others));
        m.push(message(
            json!({"type": "do_move_to", "position": [1700.0, 2050.0, 0.0]}),
        ));
    }
    m
}

/// Every tractor in the reservoir has its crew, or no Hijacker or Rebel is left on
/// foot to crew another.
fn gla04_crewed(w: &World) -> bool {
    let core = w.core();
    unmanned_near(w, [1750.0, 2300.0], 600.0).is_empty()
        || gla04_force(w).iter().all(|&id| {
            let name = &core.templates()[core.object(id).unwrap().template].name;
            name != "GLAInfantryHijacker" && name != "GLAInfantryRebel"
        })
}

/// America's base runs short of power (If Killed Power), which shuts its Patriots.
fn gla04_power_down(w: &World) -> bool {
    ran(w, "If Killed Power")
}

/// The west team boards the ferry (RailedTransportContain), which then runs its rail
/// to the beach (MSG_EXECUTE_RAILED_TRANSPORT), where everyone gets off.
fn gla04_ferry(w: &World) -> Vec<Message> {
    let Some(ferry) = named(w, "Auto Ferry") else {
        return vec![];
    };
    let core = w.core();
    let f = core.object(ferry).unwrap().position;
    let riders = core.riders(ferry);
    let at_start = hypot(f[0] - 433.0, f[1] - 1195.0) < 60.0;
    let boarding: Vec<u32> = gla04_units(w)
        .into_iter()
        .filter(|&id| id != ferry && in_area(w, "Top_Half", core.object(id).unwrap().position))
        .filter(|&id| {
            let p = core.object(id).unwrap().position;
            hypot(p[0] - f[0], p[1] - f[1]) < 500.0
        })
        .collect();
    // The ferry's RailedTransportContain holds 10 slots: infantry board first, and
    // what no longer fits stays ashore once the rest are aboard.
    let slots = |id: u32| core.templates()[core.object(id).unwrap().template].transport_slots;
    let mut free = 10 - riders.iter().map(|&id| slots(id)).sum::<i32>();
    let mut fitting: Vec<u32> = vec![];
    let mut queue = boarding;
    queue.sort_by_key(|&id| slots(id));
    for id in queue {
        if slots(id) <= free {
            free -= slots(id);
            fitting.push(id);
        }
    }
    if at_start && !fitting.is_empty() {
        let idle: Vec<u32> = fitting.into_iter().filter(|&id| idle(w, id)).collect();
        if idle.is_empty() {
            return vec![];
        }
        return vec![
            select(&idle),
            message(json!({"type": "dock", "target": ferry})),
        ];
    }
    if !idle(w, ferry) || riders.is_empty() {
        return vec![];
    }
    let kind = if at_start {
        "execute_railed_transport"
    } else {
        "evacuate"
    };
    vec![select(&[ferry]), message(json!({"type": kind}))]
}

/// md_gla04 from its objectives to its victory: Jarmen Kell's team steals the road
/// guards' vehicles and takes the ferry, the beach team frees prison camp B while team
/// B takes the Radar Van with the sympathizers, stolen Tomahawks shell the bridge
/// Patriots from the pocket, and a rebel garrisons the Valve Station. Past the drained
/// reservoir a Rebel captures the airfield, the tractors empty the guard towers and
/// free camp C, the force storms the Patriot checkpoint, cuts America's power, empties
/// the Missile Defender bunkers on the trucks' road and over the docks and captures the
/// toxin facility; its Quads and Tunnel Defenders hunt the Comanches and its terrorists
/// the lone tanks until the trucks have delivered all twenty loads (If Got Enough
/// Toxins), and md_gla05 starts.
#[test]
fn gla04_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_gla04/md_gla04.map", "easy") else {
        return;
    };
    let steps = [
        Step {
            name: "crew the vehicles and take the ferry",
            repeat: Some(150),
            ready: |w| flag(w, "INTRO_DONE"),
            orders: |w| {
                let core = w.core();
                let (b, a): (Vec<u32>, Vec<u32>) = gla04_units(w)
                    .into_iter()
                    .partition(|&id| in_area(w, "Bottom_Half", core.object(id).unwrap().position));
                let idle_b: Vec<u32> = b.into_iter().filter(|&id| idle(w, id)).collect();
                let mut m = crew(w, &idle_b, &unmanned_near(w, [2000.0, 450.0], 300.0));
                m.extend(gla04_team_a(w, &a));
                m
            },
        },
        Step {
            name: "ride the ferry to the beach",
            repeat: Some(60),
            ready: |w| {
                named(w, "Auto Ferry")
                    .is_some_and(|f| w.core().object(f).unwrap().actor.player == human(w))
            },
            orders: |w| gla04_ferry(w),
        },
        Step {
            name: "take the Radar Van and join the sympathizers; the beach team frees the prison camp",
            repeat: Some(30),
            ready: |w| ran(w, "If On Beach"),
            orders: gla04_before_drain,
        },
        Step {
            name: "steal the Tomahawks and take the artillery platform; team B gathers at the west bridge",
            repeat: Some(30),
            ready: |w| ran(w, "If In Vicinity Team B") && ran(w, "If In Vicinity Sympathizer"),
            orders: gla04_before_drain,
        },
        Step {
            name: "shell the bridge guards from the Tomahawk pocket",
            repeat: Some(30),
            ready: |w| gla04_owned_tomahawks(w).len() == 2,
            orders: gla04_before_drain,
        },
        Step {
            name: "garrison the Valve Station",
            repeat: Some(30),
            ready: |w| gone(w, "Bridge_Battery1") && gone(w, "Bridge_Battery2"),
            orders: gla04_before_drain,
        },
        Step {
            name: "capture the airfield",
            repeat: Some(90),
            ready: |w| flag(w, "Reservoir_Drained"),
            orders: |w| {
                // A camouflaged Rebel slips past the guard towers and captures it (If
                // Killed Airfield also counts an airfield the player owns), which ends
                // its Raptors; the rest wait north of the reservoir, out of their reach.
                let core = w.core();
                let force = gla04_force(w);
                let rebel = force.iter().copied().find(|&id| {
                    idle(w, id)
                        && core.templates()[core.object(id).unwrap().template].name
                            == "GLAInfantryRebel"
                });
                let mut m = vec![];
                if let (Some(airfield), Some(rebel)) = (named(w, "AF_TomahawkAttack"), rebel) {
                    m.push(select(&[rebel]));
                    m.push(message(json!({"type": "do_special_power_at_object", "power": "SpecialAbilityRebelCaptureBuilding", "target": airfield, "source": null})));
                }
                let away: Vec<u32> = force
                    .into_iter()
                    .filter(|&id| {
                        Some(id) != rebel && idle(w, id) && !gla04_within(w, id, GLA04_HOLD, 150.0)
                    })
                    .collect();
                if !away.is_empty() {
                    m.push(select(&away));
                    m.push(message(json!({"type": "do_move_to", "position": [GLA04_HOLD[0], GLA04_HOLD[1], 0.0]})));
                }
                m
            },
        },
        Step {
            name: "crew the toxin tractors and the Paladin",
            repeat: Some(90),
            ready: |w| gone(w, "AF_TomahawkAttack") || owned(w, "AF_TomahawkAttack"),
            orders: |w| gla04_tractors(w),
        },
        Step {
            name: "gather in the town north of the Patriot checkpoint",
            repeat: Some(90),
            ready: |w| owned(w, "Free_Paladin") || gone(w, "Free_Paladin"),
            orders: |w| {
                // Until every tractor has its crew the tractors wait; then together they
                // empty the guard towers over the road south (their Rangers make short
                // work of a lone tractor), and only then free camp C.
                let towers =
                    gla04_guard(w, &[[2147.0, 2460.0], [1947.0, 2663.0]], [2005.0, 2200.0]);
                let unmanned = unmanned_near(w, [1750.0, 2300.0], 600.0);
                let mut m = vec![];
                if gla04_crewed(w) {
                    if towers.is_some() {
                        m.extend(gla04_strike(w, false, towers));
                    } else {
                        m.extend(gla04_free_camp_c(w));
                    }
                }
                // The freed prisoners crew the tractors still unmanned in the reservoir;
                // the Tunnel Defenders stay on foot for the helicopters.
                let core = w.core();
                let crews: Vec<u32> = gla04_force(w)
                    .into_iter()
                    .filter(|&id| {
                        let name = &core.templates()[core.object(id).unwrap().template].name;
                        idle(w, id) && (name == "GLAInfantryHijacker" || name == "GLAInfantryRebel")
                    })
                    .collect();
                m.extend(crew(w, &crews, &unmanned));
                // The town's shop is garrisoned: the tractors' toxin empties it while
                // the rest waits north of it.
                let shop = gla04_guard(w, &[[1575.0, 2871.0]], GLA04_TOWN);
                let (gather, tractors) = match shop {
                    Some(_) => (GLA04_STAGING, gla04_kind(w, false)),
                    None => (GLA04_TOWN, vec![]),
                };
                if gla04_crewed(w) && towers.is_none() && ran(w, "If In Vicinity Team C") {
                    m.extend(gla04_strike(w, false, shop));
                }
                let far: Vec<u32> = gla04_force(w)
                    .into_iter()
                    .filter(|&id| {
                        !gla04_within(w, id, gather, 120.0)
                            && !tractors.contains(&id)
                            && !crews.iter().take(unmanned.len()).any(|&c| c == id)
                    })
                    .collect();
                m.extend(gla04_follow(w, &far, &[gather]));
                m
            },
        },
        Step {
            name: "storm the checkpoint's Patriot and bunker",
            repeat: Some(20),
            ready: |w| {
                ran(w, "If In Vicinity Team C")
                    && gla04_crewed(w)
                    && gla04_guard(w, &[[1575.0, 2871.0]], GLA04_TOWN).is_none()
                    && gla04_force(w)
                        .iter()
                        .all(|&id| gla04_within(w, id, GLA04_TOWN, 250.0))
            },
            orders: |w| {
                let (patriot, bunker) = gla04_checkpoint(w);
                // Three tractors' toxin streams kill the bunker's garrison
                // (GarrisonHitKill), the rest waiting in the town for the bunkers on the
                // trucks' road; then the tractors fall back out of the Patriot's reach
                // (225; their poison barely scratches it) and the infantry takes it.
                let mut m = gla04_strike(w, true, patriot);
                let core = w.core();
                let (mut tractors, infantry): (Vec<u32>, Vec<u32>) =
                    gla04_force(w).into_iter().partition(|&id| {
                        core.templates()[core.object(id).unwrap().template].is_kind_of("VEHICLE")
                    });
                if let Some(bunker) = bunker {
                    tractors.sort_by_key(|&id| -(core.object(id).unwrap().actor.health as i32));
                    let strike: Vec<u32> = tractors
                        .into_iter()
                        .take(3)
                        .filter(|&id| idle(w, id))
                        .collect();
                    if !strike.is_empty() {
                        m.push(select(&strike));
                        m.push(message(
                            json!({"type": "do_attack_object", "target": bunker}),
                        ));
                    }
                    return m;
                }
                let near = |id: &u32| idle(w, *id) && gla04_within(w, *id, [1398.0, 3311.0], 300.0);
                let back: Vec<u32> = tractors.into_iter().filter(near).collect();
                if !back.is_empty() {
                    m.push(select(&back));
                    m.push(message(json!({"type": "do_move_to", "position": [GLA04_TOWN[0], GLA04_TOWN[1], 0.0]})));
                }
                let infantry: Vec<u32> = infantry.into_iter().filter(|&id| idle(w, id)).collect();
                if let Some(patriot) = patriot
                    && !infantry.is_empty()
                {
                    m.push(select(&infantry));
                    m.push(message(
                        json!({"type": "do_attack_object", "target": patriot}),
                    ));
                }
                m
            },
        },
        Step {
            name: "cut America's power",
            repeat: Some(60),
            ready: |w| gla04_checkpoint(w) == (None, None),
            orders: |w| {
                // The terrorists and the tractors wait short of the plants: the blasts
                // would take the tractors along, and their toxin sets off the barrels
                // by the plants.
                let terrorists: Vec<u32> = gla04_kind(w, true)
                    .into_iter()
                    .chain(gla04_kind(w, false))
                    .collect();
                let force: Vec<u32> = gla04_force(w)
                    .into_iter()
                    .filter(|id| !terrorists.contains(id))
                    .collect();
                let (there, on_way): (Vec<u32>, Vec<u32>) = force.into_iter().partition(|&id| {
                    let p = w.core().object(id).unwrap().position;
                    p[0] > 2440.0 && p[1] > 2200.0 && p[1] < 2700.0
                });
                let mut m = gla04_follow(w, &on_way, &GLA04_SOUTH_LANE);
                m.extend(gla04_follow(w, &terrorists, &GLA04_SOUTH_LANE[..8]));
                let plant = gla04_weakest_plant(w);
                if let Some(plant) = plant {
                    let idle_there: Vec<u32> =
                        there.into_iter().filter(|&id| idle(w, id)).collect();
                    if !idle_there.is_empty() {
                        m.push(select(&idle_there));
                        m.push(message(
                            json!({"type": "do_attack_object", "target": plant}),
                        ));
                    }
                }
                m
            },
        },
        Step {
            name: "clear the bunkers on the toxin trucks' road west",
            repeat: Some(15),
            ready: gla04_power_down,
            orders: |w| {
                let (west, on_way): (Vec<u32>, Vec<u32>) = gla04_force(w)
                    .into_iter()
                    .partition(|&id| gla04_within(w, id, GLA04_ROAD_WEST, 250.0));
                let mut m = gla04_follow(w, &on_way, &GLA04_WEST_LANE);
                // Every tractor arrives before the first bunker is sprayed.
                if on_way.iter().all(|id| !gla04_kind(w, false).contains(id)) {
                    m.extend(gla04_clear(w, &west, &GLA04_BUNKERS[..2]).unwrap_or_default());
                }
                m
            },
        },
        Step {
            name: "capture the toxin facility",
            repeat: Some(15),
            ready: |w| {
                gla04_guard(w, &[[1865.0, 3919.0], [2192.0, 3765.0]], GLA04_ROAD_WEST).is_none()
            },
            orders: |w| {
                // The tractors empty the bunker over the trucks' docks while the rest
                // walks into the facility.
                let force = gla04_force(w);
                let tractors = gla04_kind(w, false);
                let rest: Vec<u32> = force
                    .iter()
                    .copied()
                    .filter(|id| !tractors.contains(id))
                    .collect();
                let lane = &GLA04_FACILITY_LANE[..];
                let mut m = gla04_follow(w, &rest, lane);
                m.extend(gla04_docks_tractors(w));
                // The Rebels crew the Quad Cannons whose drivers the setup Kells sniped
                // ("Spawn Kell Quad") by the facility.
                let core = w.core();
                let rebels: Vec<u32> = force
                    .into_iter()
                    .filter(|&id| {
                        core.templates()[core.object(id).unwrap().template].name
                            == "GLAInfantryRebel"
                    })
                    .collect();
                m.extend(crew(w, &rebels, &unmanned_near(w, GLA04_QUADS, 200.0)));
                m
            },
        },
        Step {
            name: "guard the toxin trucks",
            repeat: Some(15),
            ready: |w| flag(w, "Transporting Toxins"),
            orders: |w| {
                let mut m = gla04_docks_tractors(w);
                // The hijackers steal the attack waves' tanks and Humvees.
                let core = w.core();
                let hijackers: Vec<u32> = gla04_force(w)
                    .into_iter()
                    .filter(|&id| {
                        idle(w, id)
                            && core.templates()[core.object(id).unwrap().template].name
                                == "GLAInfantryHijacker"
                    })
                    .collect();
                let raiders: Vec<u32> = core
                    .objects()
                    .filter(|o| {
                        let t = &core.templates()[o.template];
                        o.actor.player == 1001
                            && o.actor.health > 0.0
                            && t.is_kind_of("VEHICLE")
                            && !t.is_kind_of("AIRCRAFT")
                            && hypot(
                                o.position[0] - GLA04_DOCKS[0],
                                o.position[1] - GLA04_DOCKS[1],
                            ) < 300.0
                    })
                    .map(|o| o.actor.id)
                    .collect();
                m.extend(crew(w, &hijackers, &raiders));
                // The rest holds the docks (the emptied bunker over them is within
                // reach of the one behind it).
                let terrorists = gla04_kind(w, true);
                let infantry: Vec<u32> = gla04_force(w)
                    .into_iter()
                    .filter(|&id| {
                        idle(w, id)
                            && !hijackers.contains(&id)
                            && !terrorists.contains(&id)
                            && core.templates()[core.object(id).unwrap().template]
                                .is_kind_of("INFANTRY")
                    })
                    .collect();
                // The terrorists wait apart from the rest (their blasts set each other
                // off and hurt the defenders) and run one at a time at a tank or
                // Humvee none of the defenders is next to.
                let views = w.ai_views().unwrap_or_default();
                let running = terrorists
                    .iter()
                    .any(|&t| views.iter().any(|a| a.id == t && a.goal_object.is_some()));
                let others: Vec<u32> = gla04_force(w)
                    .into_iter()
                    .filter(|id| !terrorists.contains(id))
                    .collect();
                let lone = raiders.iter().copied().find(|&r| {
                    others.iter().all(|&id| {
                        !gla04_within(
                            w,
                            id,
                            {
                                let p = core.object(r).unwrap().position;
                                [p[0], p[1]]
                            },
                            80.0,
                        )
                    })
                });
                if !running
                    && let Some(raider) = lone
                    && let Some(&t) = terrorists.iter().find(|&&t| idle(w, t))
                {
                    m.push(select(&[t]));
                    m.push(message(
                        json!({"type": "do_attack_object", "target": raider}),
                    ));
                }
                let wander: Vec<u32> = terrorists
                    .iter()
                    .copied()
                    .filter(|&id| idle(w, id) && !gla04_within(w, id, GLA04_TERROR_SPOT, 60.0))
                    .collect();
                if !wander.is_empty() {
                    m.push(select(&wander));
                    m.push(message(json!({"type": "do_move_to", "position": [GLA04_TERROR_SPOT[0], GLA04_TERROR_SPOT[1], 0.0]})));
                }
                let away: Vec<u32> = infantry
                    .into_iter()
                    .filter(|&id| !gla04_within(w, id, GLA04_DOCKS, 150.0))
                    .collect();
                if !away.is_empty() {
                    m.push(select(&away));
                    m.push(message(json!({"type": "do_move_to", "position": [GLA04_DOCKS[0], GLA04_DOCKS[1], 0.0]})));
                }
                // The Quad Cannons and Tunnel Defenders hunt the Comanches that hunt
                // the trucks down the road; otherwise the Quads hold the docks.
                let anti_air: Vec<u32> = gla04_force(w)
                    .into_iter()
                    .filter(|&id| {
                        let name = &core.templates()[core.object(id).unwrap().template].name;
                        name == "GLAVehicleQuadCannon" || name == "GLAInfantryTunnelDefender"
                    })
                    .collect();
                let goal = |id: u32| {
                    views
                        .iter()
                        .find(|a| a.id == id)
                        .and_then(|a| a.goal_object)
                };
                let comanche = core
                    .objects()
                    .filter(|o| {
                        o.actor.player == 1001
                            && o.actor.health > 0.0
                            && core.templates()[o.template].is_kind_of("AIRCRAFT")
                            && o.position[1] > 3500.0
                    })
                    .min_by(|a, b| {
                        let d = |p: [f32; 3]| hypot(p[0] - GLA04_DOCKS[0], p[1] - GLA04_DOCKS[1]);
                        d(a.position).total_cmp(&d(b.position))
                    })
                    .map(|o| o.actor.id);
                if let Some(comanche) = comanche {
                    let hunt: Vec<u32> = anti_air
                        .iter()
                        .copied()
                        .filter(|&id| goal(id) != Some(comanche))
                        .collect();
                    if !hunt.is_empty() {
                        m.push(select(&hunt));
                        m.push(message(
                            json!({"type": "do_attack_object", "target": comanche}),
                        ));
                    }
                }
                let quads: Vec<u32> = anti_air
                    .into_iter()
                    .filter(|&id| {
                        comanche.is_none()
                            && idle(w, id)
                            && !gla04_within(w, id, GLA04_DOCKS, 150.0)
                            && core.templates()[core.object(id).unwrap().template].name
                                == "GLAVehicleQuadCannon"
                    })
                    .collect();
                if !quads.is_empty() {
                    m.push(select(&quads));
                    m.push(message(json!({"type": "do_move_to", "position": [GLA04_DOCKS[0], GLA04_DOCKS[1], 0.0]})));
                }
                // Idle trucks are sent back to the facility: the supply center is beyond
                // their SupplyWarehouseScanDistance, but a player's dock order sticks
                // (SupplyTruckAIUpdate m_preferredDock).
                let trucks: Vec<u32> = core
                    .objects()
                    .filter(|o| {
                        o.actor.player == human(w)
                            && core.templates()[o.template].name == "ToxicSupplyTruck"
                    })
                    .map(|o| o.actor.id)
                    .filter(|&id| idle(w, id))
                    .collect();
                if let Some(facility) = named(w, "Toxin_Facilty")
                    && !trucks.is_empty()
                {
                    m.push(select(&trucks));
                    m.push(message(json!({"type": "dock", "target": facility})));
                }
                m
            },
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
        70_000,
    );
    eprintln!("{log:?}");
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
    next_mission_starts("maps/md_gla05/md_gla05.map");
}

/// Where the captured China base gathers its army.
const GLA05_BASE: [f32; 3] = [600.0, 700.0, 0.0];

/// Inside Jarmen_Squad_Area, where freed POWs activate Jarmen Kell's squad.
const GLA05_POW_RETURN: [f32; 3] = [2600.0, 1700.0, 0.0];

/// The China structures the captured base adds, in order (template, prerequisite,
/// near, cost).
const GLA05_PLAN: [(&str, Option<&str>, [f32; 2], u32); 5] = [
    ("ChinaWarFactory", None, [700.0, 650.0], 2000),
    ("ChinaBarracks", None, [450.0, 750.0], 500),
    ("ChinaPowerPlant", None, [250.0, 800.0], 1000),
    (
        "ChinaPropagandaCenter",
        Some("ChinaBarracks"),
        [800.0, 400.0],
        2000,
    ),
    ("ChinaWarFactory", None, [850.0, 850.0], 2000),
];

/// The China dozer resumes an unfinished structure, otherwise builds the first
/// missing structure of GLA05_PLAN once it can afford it.
fn gla05_build(w: &World) -> Vec<Message> {
    let core = w.core();
    let Some(dozer) = units_of(w, "ChinaVehicleDozer")
        .into_iter()
        .find(|&d| idle(w, d))
    else {
        return vec![];
    };
    if let Some(site) = core.objects().find(|o| {
        o.actor.player == human(w)
            && o.actor.health > 0.0
            && core.construction_percent(o.actor.id) >= 0.0
            && core.templates()[o.template].name.starts_with("China")
    }) {
        return vec![
            select(&[dozer]),
            message(json!({"type": "resume_construction", "target": site.actor.id})),
        ];
    }
    let count = |unit: &str| {
        core.objects()
            .filter(|o| {
                o.actor.player == human(w)
                    && o.actor.health > 0.0
                    && core.templates()[o.template].name == unit
            })
            .count()
    };
    let wanted = |i: usize| {
        GLA05_PLAN[..=i]
            .iter()
            .filter(|e| e.0 == GLA05_PLAN[i].0)
            .count()
            + if GLA05_PLAN[i].0 == "ChinaPowerPlant" {
                3
            } else {
                0
            }
    };
    let Some(i) = (0..GLA05_PLAN.len()).find(|&i| {
        let (unit, needs, _, _) = GLA05_PLAN[i];
        count(unit) < wanted(i) && needs.is_none_or(|n| built(w, n).is_some())
    }) else {
        return vec![];
    };
    let (unit, _, near, cost) = GLA05_PLAN[i];
    if money(w) < cost {
        return vec![];
    }
    match site(w, dozer, unit, near) {
        Some(p) => vec![
            select(&[dozer]),
            message(json!({"type": "dozer_construct", "unit": unit, "position": p, "angle": 0.0})),
        ],
        None => vec![],
    }
}

/// md_gla05's economy: the supply center keeps four trucks, idle trucks and workers
/// gather at the supply dock nearest it, the dozer (replaced when lost) builds
/// GLA05_PLAN, and the war
/// factories make Battlemasters with a Gattling tank for every two (against the
/// helicopters and jets), Overlords once the Propaganda Center stands.
fn gla05_economy(w: &World) -> Vec<Message> {
    let mut m = gla05_build(w);
    m.extend(keep_dozers(w, CHINA_DOZER, 1));
    let center = built(w, "ChinaSupplyCenter");
    let trucks = units_of(w, "ChinaVehicleSupplyTruck");
    if let Some(sc) = center
        && trucks.len() + queued(w, sc) < 4
        && queued(w, sc) == 0
        && money(w) >= 600
    {
        m.push(select(&[sc]));
        m.push(message(json!({"type": "queue_unit_create", "unit": "ChinaVehicleSupplyTruck", "production_id": w.tick()})));
    }
    let mut gatherers = trucks;
    gatherers.extend(units_of(w, "GLAInfantryWorker"));
    m.extend(gla_gather(w, center, gatherers));
    // Money for the next structure comes first.
    if !m.is_empty() && built(w, "ChinaWarFactory").is_none() {
        return m;
    }
    let mut cash = money(w);
    for (k, factory) in all_built(w, "ChinaWarFactory").into_iter().enumerate() {
        let tanks =
            units_of(w, "ChinaTankBattleMaster").len() + units_of(w, "ChinaTankOverlord").len();
        let (unit, cost) = if units_of(w, "ChinaTankGattling").len() * 2 < tanks {
            ("ChinaTankGattling", 800)
        } else if built(w, "ChinaPropagandaCenter").is_some() {
            ("ChinaTankOverlord", 2000)
        } else {
            ("ChinaTankBattleMaster", 800)
        };
        if queued(w, factory) < 2 && cash >= cost {
            cash -= cost;
            m.push(select(&[factory]));
            m.push(message(json!({"type": "queue_unit_create", "unit": unit, "production_id": w.tick() + 1 + k as u32})));
        }
    }
    m
}

/// The GLA bikes and buggies that collect md_gla05's cash crates.
const GLA05_COLLECTORS: [&str; 3] = [
    "GLAVehicleCombatBike",
    "GLAVehicleCombatBikeRocket",
    "GLAVehicleRocketBuggy",
];

/// The human's fighting units (the POWs and the crate collectors aside).
fn gla05_army(w: &World) -> Vec<u32> {
    let mut aside: Vec<u32> = ["JarmenPOW1", "JarmenPOW2", "JarmenPOW3"]
        .iter()
        .filter_map(|n| named(w, n))
        .collect();
    aside.extend(GLA05_COLLECTORS.iter().flat_map(|n| units_of(w, n)));
    strike_force(w)
        .into_iter()
        .filter(|id| !aside.contains(id))
        .collect()
}

/// Each idle collector drives to the cash crate nearest it that lies over 700 from
/// every living America structure.
fn gla05_crates(w: &World) -> Vec<Message> {
    let core = w.core();
    let enemy: Vec<[f32; 3]> = core
        .objects()
        .filter(|o| {
            (o.actor.player == 1003 || o.actor.player == 1006)
                && o.actor.health > 0.0
                && core.templates()[o.template].is_kind_of("STRUCTURE")
        })
        .map(|o| o.position)
        .collect();
    let crates: Vec<[f32; 3]> = core
        .objects()
        .filter(|o| core.templates()[o.template].name.ends_with("DollarCrate"))
        .map(|o| o.position)
        .filter(|p| {
            enemy
                .iter()
                .all(|e| hypot(e[0] - p[0], e[1] - p[1]) > 700.0)
        })
        .collect();
    let mut m = vec![];
    for id in GLA05_COLLECTORS.iter().flat_map(|n| units_of(w, n)) {
        if !idle(w, id) {
            continue;
        }
        let at = core.object(id).unwrap().position;
        let d = |p: &[f32; 3]| hypot(p[0] - at[0], p[1] - at[1]);
        if let Some(p) = crates.iter().min_by(|a, b| d(a).total_cmp(&d(b))) {
            m.push(select(&[id]));
            m.push(message(json!({"type": "do_move_to", "position": p})));
        }
    }
    m
}

/// `player`'s living object nearest `from`, structures first.
fn gla05_target(w: &World, player: u32, from: [f32; 3]) -> Option<u32> {
    let core = w.core();
    let d = |p: [f32; 3]| hypot(p[0] - from[0], p[1] - from[1]);
    let alive = |o: &&rsage_sim::objects::Object| {
        let t = &core.templates()[o.template];
        o.actor.player == player
            && o.actor.health > 0.0
            && !t.is_kind_of("PROJECTILE")
            && !t.is_kind_of("INERT")
            && !t.is_kind_of("MINE")
            && core.contained_by(o.actor.id).is_none()
    };
    core.objects()
        .filter(alive)
        .filter(|o| core.templates()[o.template].is_kind_of("STRUCTURE"))
        .min_by(|a, b| d(a.position).total_cmp(&d(b.position)))
        .or_else(|| {
            core.objects()
                .filter(alive)
                .min_by(|a, b| d(a.position).total_cmp(&d(b.position)))
        })
        .map(|o| o.actor.id)
}

/// The army attack-moves on `player`'s nearest object and attacks it once within 400;
/// without one it holds the base.
fn gla05_assault(w: &World, player: Option<u32>) -> Vec<Message> {
    let mut m = gla05_economy(w);
    m.extend(gla05_crates(w));
    let pows: Vec<u32> = ["JarmenPOW1", "JarmenPOW2", "JarmenPOW3"]
        .iter()
        .filter_map(|n| named(w, n))
        .filter(|&id| {
            w.core()
                .object(id)
                .is_some_and(|o| o.actor.player == human(w))
                && idle(w, id)
        })
        .collect();
    if !pows.is_empty() {
        m.push(select(&pows));
        m.push(message(
            json!({"type": "do_move_to", "position": GLA05_POW_RETURN}),
        ));
    }
    let units = gla05_army(w);
    if units.is_empty() {
        return m;
    }
    let from = center(w, &units);
    // AIOpponent's base is only attacked in strength.
    let strong = player != Some(1003) || units.len() >= 20;
    let Some(target) = player
        .filter(|_| strong)
        .and_then(|p| gla05_target(w, p, from))
    else {
        if !strong {
            // Too few to press on: the survivors fall back and regroup.
            let far: Vec<u32> = units
                .iter()
                .copied()
                .filter(|&id| {
                    let p = w.core().object(id).unwrap().position;
                    hypot(p[0] - GLA05_BASE[0], p[1] - GLA05_BASE[1]) > 600.0
                })
                .collect();
            if !far.is_empty() {
                m.push(select(&far));
                m.push(message(
                    json!({"type": "do_move_to", "position": GLA05_BASE}),
                ));
            }
            return m;
        }
        let at = damaged_building(w).unwrap_or(GLA05_BASE);
        let away: Vec<u32> = units.into_iter().filter(|&id| idle(w, id)).collect();
        if !away.is_empty() {
            m.push(select(&away));
            m.push(message(
                json!({"type": "do_attack_move_to", "position": at}),
            ));
        }
        return m;
    };
    let p = w.core().object(target).unwrap().position;
    m.push(select(&units));
    if hypot(p[0] - from[0], p[1] - from[1]) < 400.0 {
        m.push(message(
            json!({"type": "do_attack_object", "target": target}),
        ));
    } else {
        m.push(message(json!({"type": "do_attack_move_to", "position": p})));
    }
    m
}

/// Source-derived walkthrough of the fifth GLA mission (md_gla05, Easy): the captured
/// China base builds war factories and an army while the bikes and buggies collect the
/// Easy cash crates, destroys America's support base and walks Jarmen Kell's freed POWs
/// into Jarmen_Squad_Area, whose squad then builds up and attacks beside the player;
/// the army strikes AIOpponent's base in strength until every object is destroyed
/// (Win Condition, PLAYER_ALL_DESTROYED).
#[test]
fn gla05_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_gla05/md_gla05.map", "easy") else {
        return;
    };
    let steps = [
        Step {
            name: "build up the captured China base",
            repeat: Some(150),
            ready: |w| flag(w, "IntroDone"),
            orders: |w| gla05_assault(w, None),
        },
        Step {
            name: "destroy America's support base",
            repeat: Some(150),
            ready: |w| {
                units_of(w, "ChinaTankBattleMaster").len() + units_of(w, "ChinaTankOverlord").len()
                    >= 12
            },
            orders: |w| gla05_assault(w, Some(1006)),
        },
        Step {
            name: "destroy AIOpponent",
            repeat: Some(150),
            ready: |w| gla05_target(w, 1006, GLA05_BASE).is_none(),
            orders: |w| gla05_assault(w, Some(1003)),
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
        180_000,
    );
    eprintln!("{log:?}");
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
}

/// Where md_chi01's China base gathers its army.
const CHI01_BASE: [f32; 3] = [650.0, 550.0, 0.0];

/// md_chi01's base: power, a supply center by the supply dock, barracks and war
/// factories.
const CHI01_PLAN: [(&str, Option<&str>, [f32; 2], u32); 6] = [
    ("ChinaPowerPlant", None, [750.0, 400.0], 1000),
    (
        "ChinaSupplyCenter",
        Some("ChinaPowerPlant"),
        [850.0, 250.0],
        1500,
    ),
    (
        "ChinaBarracks",
        Some("ChinaPowerPlant"),
        [350.0, 450.0],
        500,
    ),
    (
        "ChinaWarFactory",
        Some("ChinaSupplyCenter"),
        [700.0, 650.0],
        2000,
    ),
    ("ChinaPowerPlant", None, [300.0, 300.0], 1000),
    (
        "ChinaWarFactory",
        Some("ChinaSupplyCenter"),
        [950.0, 550.0],
        2000,
    ),
];

/// A China base's economy: the dozers build `plan`, the supply center keeps three
/// trucks gathering, and the war factories make Battlemasters (or, with `overlords`,
/// Overlords while the factory can make them) with a Gattling tank for every two,
/// from the money above `reserve` (md_chi01's data leaves Overlords unbuildable and
/// md_chi02 removes their button).
fn china_economy(w: &World, plan: &Plan, reserve: u32, overlords: bool) -> Vec<Message> {
    let mut m = build_base(w, plan);
    let center = built(w, "ChinaSupplyCenter");
    let trucks = units_of(w, "ChinaVehicleSupplyTruck");
    if let Some(sc) = center
        && trucks.len() + queued(w, sc) < 3
        && queued(w, sc) == 0
        && money(w) >= 600
    {
        m.push(select(&[sc]));
        m.push(message(json!({"type": "queue_unit_create", "unit": "ChinaVehicleSupplyTruck", "production_id": w.tick()})));
    }
    m.extend(gla_gather(w, center, trucks));
    let mut cash = money(w).saturating_sub(reserve);
    for (k, factory) in all_built(w, "ChinaWarFactory").into_iter().enumerate() {
        let tanks = units_of(w, "ChinaTankBattleMaster").len()
            + if overlords {
                units_of(w, "ChinaTankOverlord").len()
            } else {
                0
            };
        let (unit, cost) = if units_of(w, "ChinaTankGattling").len() * 2 < tanks {
            ("ChinaTankGattling", 800)
        } else if overlords
            && w.core().can_make_unit(factory, "ChinaTankOverlord")
                == rsage_sim::command::CanMake::Ok
        {
            ("ChinaTankOverlord", 2000)
        } else {
            ("ChinaTankBattleMaster", 800)
        };
        if queued(w, factory) < 2 && cash >= cost {
            cash -= cost;
            m.push(select(&[factory]));
            m.push(message(json!({"type": "queue_unit_create", "unit": unit, "production_id": w.tick() + 1 + k as u32})));
        }
    }
    m
}

/// China's command center and dozer.
const CHINA_DOZER: (&str, &str) = ("ChinaCommandCenter", "ChinaVehicleDozer");

/// The command center `cc` replaces lost `dozer`s until `keep` stand.
fn keep_dozers(w: &World, (cc, dozer): (&str, &str), keep: usize) -> Vec<Message> {
    match built(w, cc) {
        Some(cc)
            if units_of(w, dozer).len() + queued(w, cc) < keep
                && queued(w, cc) == 0
                && money(w) >= 1000 =>
        {
            vec![
                select(&[cc]),
                message(
                    json!({"type": "queue_unit_create", "unit": dozer, "production_id": w.tick() + 7}),
                ),
            ]
        }
        _ => vec![],
    }
}

/// The army holds CHI01_BASE until thirty stand, then attacks GLA_Enemy's base
/// buildings while eight or more remain away from home.
fn chi01_command(w: &World) -> Vec<Message> {
    let mut m = china_economy(w, &CHI01_PLAN, 0, false);
    let force = strike_force(w);
    let away = !force.is_empty() && {
        let c = center(w, &force);
        hypot(c[0] - CHI01_BASE[0], c[1] - CHI01_BASE[1]) > 1000.0
    };
    if force.len() >= 30 || (away && force.len() >= 8) {
        m.extend(attack_buildings(w, &force, player_named(w, "GLA_Enemy")));
    } else if !force.is_empty() {
        let at = damaged_building(w).unwrap_or(CHI01_BASE);
        let idle_ones: Vec<u32> = force.into_iter().filter(|&id| idle(w, id)).collect();
        if !idle_ones.is_empty() {
            m.push(select(&idle_ones));
            m.push(message(
                json!({"type": "do_attack_move_to", "position": at}),
            ));
        }
    }
    m
}

/// Source-derived walkthrough of the first China mission (md_chi01, Easy): once the
/// intro hands over the base the dozers build power, a supply center, barracks and
/// war factories; the army gathers at home until thirty tanks
/// stand, then destroys GLA_Enemy's base buildings (Win Condition,
/// PLAYER_ALL_BUILDFACILITIES_DESTROYED).
#[test]
fn chi01_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_chi01/md_chi01.map", "easy") else {
        return;
    };
    let steps = [Step {
        name: "build the base and destroy GLA_Enemy's buildings",
        repeat: Some(150),
        ready: |w| flag(w, "INTRO_DONE"),
        orders: chi01_command,
    }];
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
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
    next_mission_starts("maps/md_chi02/md_chi02.map");
}

/// Where md_chi02's base gathers its army.
const CHI02_BASE: [f32; 3] = [1850.0, 1650.0, 0.0];

/// md_chi02's base additions once the reinforcement dozers land: war factories and
/// the power for them.
const CHI02_PLAN: [(&str, Option<&str>, [f32; 2], u32); 3] = [
    ("ChinaWarFactory", None, [1550.0, 1800.0], 2000),
    ("ChinaPowerPlant", None, [2150.0, 1850.0], 1000),
    ("ChinaWarFactory", None, [2100.0, 2050.0], 2000),
];

/// md_chi02's "Factory List": the structures each GLA general must lose (Win Start).
const CHI02_FACTORIES: [&str; 9] = [
    "ChinaAirfield",
    "ChinaBarracks",
    "ChinaCommandCenter",
    "ChinaSupplyCenter",
    "ChinaWarFactory",
    "GLAArmsDealer",
    "GLABarracks",
    "GLACommandCenter",
    "GLASupplyStash",
];

/// The human's vehicles and aircraft able to fight; the infantry holds the base.
fn chi02_army(w: &World) -> Vec<u32> {
    let core = w.core();
    strike_force(w)
        .into_iter()
        .filter(|&id| !core.templates()[core.object(id).unwrap().template].is_kind_of("INFANTRY"))
        .collect()
}

/// The BG1 to BG4 Factory List structure nearest `from`.
fn chi02_target(w: &World, from: [f32; 3]) -> Option<(u32, [f32; 3])> {
    let core = w.core();
    let generals: Vec<u32> = ["BG1", "BG2", "BG3", "BG4"]
        .iter()
        .map(|n| player_named(w, n))
        .collect();
    let d = |p: [f32; 3]| hypot(p[0] - from[0], p[1] - from[1]);
    core.objects()
        .filter(|o| {
            generals.contains(&o.actor.player)
                && o.actor.health > 0.0
                && CHI02_FACTORIES.contains(&core.templates()[o.template].name.as_str())
        })
        .min_by(|a, b| d(a.position).total_cmp(&d(b.position)))
        .map(|o| (o.actor.id, o.position))
}

/// The vehicles hold CHI02_BASE until fifteen stand, then destroy the GLA generals'
/// Factory List structures nearest them while six or more remain away from home.
fn chi02_command(w: &World) -> Vec<Message> {
    let mut m = china_economy(w, &CHI02_PLAN, 0, false);
    let force = chi02_army(w);
    if force.is_empty() {
        return m;
    }
    let from = center(w, &force);
    let away = hypot(from[0] - CHI02_BASE[0], from[1] - CHI02_BASE[1]) > 800.0;
    let target = chi02_target(w, from);
    match target {
        Some((id, p)) if force.len() >= 15 || (away && force.len() >= 6) => {
            m.push(select(&force));
            if hypot(p[0] - from[0], p[1] - from[1]) < 400.0 {
                m.push(message(json!({"type": "do_attack_object", "target": id})));
            } else {
                m.push(message(json!({"type": "do_attack_move_to", "position": p})));
            }
        }
        _ => {
            let at = damaged_building(w).unwrap_or(CHI02_BASE);
            let idle_ones: Vec<u32> = force.into_iter().filter(|&id| idle(w, id)).collect();
            if !idle_ones.is_empty() {
                m.push(select(&idle_ones));
                m.push(message(
                    json!({"type": "do_attack_move_to", "position": at}),
                ));
            }
        }
    }
    m
}

/// Source-derived walkthrough of the second China mission (md_chi02, Easy): the
/// besieged base holds out with its bunkers, infantry and Nuke Cannons until the
/// reinforcements (dozers, Battlemasters, Helixes) arrive; the dozers add war
/// factories, and once fifteen vehicles stand they destroy the GLA generals' Factory
/// List structures, nearest first, until Win Start fires.
#[test]
fn chi02_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_chi02/md_chi02.map", "easy") else {
        return;
    };
    let steps = [Step {
        name: "hold the base, then destroy the four GLA bases",
        repeat: Some(150),
        ready: |w| flag(w, "INTRO_DONE"),
        orders: chi02_command,
    }];
    let log = walk(
        &mut w,
        &steps,
        |w| {
            matches!(
                w.core().script_engine().unwrap().ending.window,
                Some((rsage_sim::scripts::Outcome::Victory, _))
            )
        },
        90_000,
    );
    eprintln!("{log:?}");
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
    next_mission_starts("maps/md_chi03/md_chi03.map");
}

/// md_chi03's base: power, a supply center by the supply piles and war factories.
const CHI03_PLAN: [(&str, Option<&str>, [f32; 2], u32); 5] = [
    ("ChinaPowerPlant", None, [450.0, 200.0], 1000),
    (
        "ChinaSupplyCenter",
        Some("ChinaPowerPlant"),
        [650.0, 300.0],
        1500,
    ),
    (
        "ChinaWarFactory",
        Some("ChinaSupplyCenter"),
        [350.0, 600.0],
        2000,
    ),
    ("ChinaPowerPlant", None, [200.0, 500.0], 1000),
    (
        "ChinaWarFactory",
        Some("ChinaSupplyCenter"),
        [650.0, 600.0],
        2000,
    ),
];

/// Where md_chi03's tanks guard the base.
const CHI03_BASE: [f32; 3] = [550.0, 650.0, 0.0];

/// The GLA victory statues the Victory Condition counts.
const CHI03_STATUES: [&str; 6] = [
    "STATUE-00",
    "STATUE-01",
    "STATUE-02",
    "STATUE-03",
    "STATUE-04",
    "STATUE-05",
];

/// The Hackers hack the internet while the tanks topple the standing statue nearest
/// them, attack-moving to it and force-firing once within 350; the one in
/// AIOpponent's base waits for twenty, and until then the tanks guard the base.
/// Enemy vehicles raiding the base are attacked first.
fn chi03_command(w: &World) -> Vec<Message> {
    let mut m = china_economy(w, &CHI03_PLAN, 0, false);
    // The command center replaces lost dozers, and idle dozers ring the base with
    // Gattling Cannons once the game lets them.
    m.extend(keep_dozers(w, CHINA_DOZER, 2));
    let cannons = all_built(w, "ChinaGattlingCannon").len();
    if m.is_empty()
        && cannons < 4
        && army(w, "DOZER").iter().any(|&d| {
            idle(w, d)
                && w.core().can_make_unit(d, "ChinaGattlingCannon")
                    == rsage_sim::command::CanMake::Ok
        })
    {
        let spots = [
            [600.0, 500.0],
            [350.0, 750.0],
            [750.0, 750.0],
            [200.0, 650.0],
        ];
        m.extend(construct(w, "ChinaGattlingCannon", spots[cannons]));
    }
    // The Hackers earn on the internet from home.
    let hackers: Vec<u32> = units_of(w, "ChinaInfantryHacker")
        .into_iter()
        .filter(|&id| idle(w, id))
        .collect();
    if !hackers.is_empty() {
        m.push(select(&hackers));
        m.push(message(json!({"type": "internet_hack"})));
    }
    let force = chi02_army(w);
    if force.is_empty() {
        return m;
    }
    // A raid on the base comes first: the tanks attack its nearest vehicle.
    if let Some((raider, _)) = raider_near(w, CHI03_BASE, 900.0) {
        order(
            &mut m,
            &force,
            json!({"type": "do_attack_object", "target": raider}),
        );
        return m;
    }
    let from = center(w, &force);
    let core = w.core();
    let d = |p: [f32; 3]| hypot(p[0] - from[0], p[1] - from[1]);
    let statue = CHI03_STATUES
        .iter()
        .filter(|&&n| n != "STATUE-05" || force.len() >= 20)
        .filter_map(|n| named(w, n))
        .filter_map(|id| core.object(id).filter(|o| o.actor.health > 0.0))
        .min_by(|a, b| d(a.position).total_cmp(&d(b.position)));
    match statue {
        Some(o) => {
            m.push(select(&force));
            if d(o.position) < 350.0 {
                m.push(message(
                    json!({"type": "do_force_attack_object", "target": o.actor.id}),
                ));
            } else {
                m.push(message(
                    json!({"type": "do_attack_move_to", "position": o.position}),
                ));
            }
        }
        None => {
            // Too few for the last statue: the tanks guard the base.
            let at = damaged_building(w).unwrap_or(CHI03_BASE);
            let idle_ones: Vec<u32> = force.into_iter().filter(|&id| idle(w, id)).collect();
            if !idle_ones.is_empty() {
                m.push(select(&idle_ones));
                m.push(message(
                    json!({"type": "do_attack_move_to", "position": at}),
                ));
            }
        }
    }
    m
}

/// Source-derived walkthrough of the third China mission (md_chi03, Easy): the tank
/// column topples the GLA victory statues across the city, nearest first, before
/// the falling International Opinion counter reaches zero, while the dozers build
/// war factories whose Battlemasters and Gattlings join it; with twenty it takes the
/// last statue in AIOpponent's base, and the Victory Condition's six statues run
/// SUB-Victory!.
#[test]
fn chi03_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_chi03/md_chi03.map", "easy") else {
        return;
    };
    let steps = [Step {
        name: "topple the six statues",
        repeat: Some(150),
        ready: |w| flag(w, "INTRO_DONE"),
        orders: chi03_command,
    }];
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
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
    next_mission_starts("maps/md_chi04/md_chi04.map");
}

/// md_chi04's base once the command center's dozer stands: a war factory, the
/// power for it and a Gattling Cannon at each exit (Paths 2, 4 and 5, Path 3,
/// Path 1).
const CHI04_PLAN: [(&str, Option<&str>, [f32; 2], u32); 8] = [
    ("ChinaWarFactory", None, [750.0, 3250.0], 2000),
    // The base starts with two power plants; two more follow.
    ("ChinaPowerPlant", None, [250.0, 3350.0], 1000),
    ("ChinaPowerPlant", None, [250.0, 3350.0], 1000),
    ("ChinaPowerPlant", None, [250.0, 3350.0], 1000),
    ("ChinaPowerPlant", None, [150.0, 3200.0], 1000),
    ("ChinaGattlingCannon", None, [3150.0, 2800.0], 1200),
    ("ChinaGattlingCannon", None, [3150.0, 1250.0], 1200),
    ("ChinaGattlingCannon", None, [2050.0, 3500.0], 1200),
];

/// Where md_chi04's guard groups wait: in position on Path 1 past the base and on
/// its last stretch, and on the last stretch of Paths 2, 4 and 5 and of Path 3,
/// short of the scripted fire area.
const CHI04_POSTS: [[f32; 3]; 4] = [
    [1000.0, 2500.0, 0.0],
    [1898.0, 3278.0, 0.0],
    [2807.0, 2452.0, 0.0],
    [2550.0, 1000.0, 0.0],
];

/// The command center keeps a dozer and the Troop Crawlers unload their Red Guards.
/// A post is active while visible GLA wave units
/// are within 900 of it; each unit joins the active post nearest it and fights
/// there (suicide vehicles, Terrorists and Toxin Trucks first), or holds its own
/// post while none is active.
fn chi04_command(w: &World) -> Vec<Message> {
    // The war factories leave the money for the exit cannons still missing.
    let cannons = units_of(w, "ChinaGattlingCannon").len() as u32;
    let mut m = china_economy(w, &CHI04_PLAN, 1200 * 3u32.saturating_sub(cannons), false);
    m.extend(keep_dozers(w, CHINA_DOZER, 1));
    // The Troop Crawlers' Red Guards get out and fight.
    let crawlers: Vec<u32> = units_of(w, "ChinaVehicleTroopCrawler")
        .into_iter()
        .filter(|&id| !w.core().riders(id).is_empty())
        .collect();
    if !crawlers.is_empty() {
        m.push(select(&crawlers));
        m.push(message(json!({"type": "evacuate"})));
    }
    // The Helixes (transports) fight with their guns too.
    let mut force = strike_force(w);
    force.extend(units_of(w, "ChinaVehicleHelix"));
    force.sort_unstable();
    let core = w.core();
    let gla = player_named(w, "GLA_Enemy");
    let enemies: Vec<&rsage_sim::objects::Object> = core
        .objects()
        .filter(|o| {
            o.actor.player == gla
                && o.actor.health > 0.0
                && !core.templates()[o.template].is_kind_of("STRUCTURE")
                && core.contained_by(o.actor.id).is_none()
                && !core.stealthed_undetected(o.actor.id)
        })
        .collect();
    const FIRST: [&str; 4] = [
        "GLAVehicleBombTruck",
        "GLAInfantryTerrorist",
        "GLAVehicleCombatBikeTerrorist",
        "GLAVehicleToxinTruck",
    ];
    let dist = |a: [f32; 3], b: [f32; 3]| hypot(a[0] - b[0], a[1] - b[1]);
    let active: Vec<usize> = (0..CHI04_POSTS.len())
        .filter(|&g| {
            enemies
                .iter()
                .any(|o| dist(o.position, CHI04_POSTS[g]) < 900.0)
        })
        .collect();
    let mut groups: [Vec<u32>; 4] = Default::default();
    for (k, &id) in force.iter().enumerate() {
        let at = core.object(id).unwrap().position;
        let g = active
            .iter()
            .copied()
            .min_by(|&a, &b| dist(at, CHI04_POSTS[a]).total_cmp(&dist(at, CHI04_POSTS[b])))
            .unwrap_or(k % CHI04_POSTS.len());
        groups[g].push(id);
    }
    for (g, group) in groups.iter().enumerate() {
        if group.is_empty() {
            continue;
        }
        let post = CHI04_POSTS[g];
        let target = enemies
            .iter()
            .filter(|o| dist(o.position, post) < 900.0)
            .min_by(|a, b| {
                let rank = |o: &&&rsage_sim::objects::Object| {
                    !FIRST.contains(&core.templates()[o.template].name.as_str())
                };
                rank(a)
                    .cmp(&rank(b))
                    .then(dist(a.position, post).total_cmp(&dist(b.position, post)))
            });
        m.push(select(group));
        match target {
            Some(t) => m.push(message(
                json!({"type": "do_attack_object", "target": t.actor.id}),
            )),
            None => m.push(message(
                json!({"type": "do_attack_move_to", "position": post}),
            )),
        }
    }
    m
}

/// Source-derived walkthrough of the fourth China mission (md_chi04, Easy): once
/// INTRO_Done gives the money, the command center's dozer adds war factories, and
/// the army (Overlords, Gattlings, Helixes, Nuke Cannons and the factories'
/// Battlemasters) splits into three groups guarding the last stretch of each escape
/// route, stopping each GLA wave there through all six waves, until Wave 6 Complete
/// starts the Win Condition.
#[test]
fn chi04_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_chi04/md_chi04.map", "easy") else {
        return;
    };
    let steps = [Step {
        name: "stop the six waves",
        repeat: Some(150),
        ready: |w| flag(w, "INTRO_Done"),
        orders: chi04_command,
    }];
    let log = walk(
        &mut w,
        &steps,
        |w| {
            matches!(
                w.core().script_engine().unwrap().ending.window,
                Some((rsage_sim::scripts::Outcome::Victory, _))
            )
        },
        70_000,
    );
    eprintln!("{log:?}");
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
    next_mission_starts("maps/md_chi05/md_chi05.map");
}

/// Where md_chi05's army gathers, before the base.
const CHI05_BASE: [f32; 3] = [3000.0, 2900.0, 0.0];

/// md_chi05's base additions: enough power for a second war factory, a Nuke Silo
/// (whose countdown pauses while the base is underpowered) and six Gattling Cannons
/// against the US Comanche and jet raids.
const CHI05_PLAN: [(&str, Option<&str>, [f32; 2], u32); 20] = [
    // The base starts with two power plants, a war factory and two Gattling Cannons;
    // a lost supply center, barracks or propaganda center (the war factory's,
    // propaganda center's and Overlord's prerequisites) is rebuilt.
    ("ChinaSupplyCenter", None, [3367.0, 3481.0], 1500),
    ("ChinaBarracks", None, [3203.0, 3033.0], 500),
    ("ChinaPropagandaCenter", None, [3265.0, 3253.0], 1000),
    ("ChinaPowerPlant", None, [3750.0, 3050.0], 1000),
    ("ChinaPowerPlant", None, [3750.0, 3050.0], 1000),
    ("ChinaPowerPlant", None, [3750.0, 3050.0], 1000),
    ("ChinaPowerPlant", None, [3750.0, 3050.0], 1000),
    ("ChinaPowerPlant", None, [3750.0, 3050.0], 1000),
    ("ChinaPowerPlant", None, [3750.0, 3050.0], 1000),
    ("ChinaWarFactory", None, [3300.0, 2750.0], 2000),
    ("ChinaWarFactory", None, [3300.0, 2750.0], 2000),
    ("ChinaNuclearMissileLauncher", None, [3700.0, 2650.0], 5000),
    ("ChinaGattlingCannon", None, [3050.0, 3000.0], 1200),
    ("ChinaGattlingCannon", None, [3050.0, 3000.0], 1200),
    ("ChinaGattlingCannon", None, [3050.0, 3000.0], 1200),
    ("ChinaGattlingCannon", None, [3150.0, 2650.0], 1200),
    ("ChinaGattlingCannon", None, [3100.0, 3350.0], 1200),
    ("ChinaGattlingCannon", None, [3500.0, 2800.0], 1200),
    ("ChinaGattlingCannon", None, [3450.0, 3550.0], 1200),
    ("ChinaGattlingCannon", None, [3650.0, 2950.0], 1200),
];

/// The structures GLA_Base_Status_Monitor_Stuff counts for ENEMY_GLA.
const CHI05_GLA: [&str; 12] = [
    "GLAArmsDealer",
    "FakeGLAArmsDealer",
    "GLABarracks",
    "FakeGLABarracks",
    "GLABlackMarket",
    "FakeGLABlackMarket",
    "GLACommandCenter",
    "FakeGLACommandCenter",
    "GLAPalace",
    "GLAScudStorm",
    "GLASupplyStash",
    "FakeGLASupplyStash",
];

/// The structures US_Base_Status_Monitor_Stuff counts for ENEMY_USA (its named
/// barracks and war factories may belong to either enemy).
const CHI05_USA: [&str; 9] = [
    "AmericaAirfield",
    "AmericaBarracks",
    "AmericaCommandCenter",
    "AmericaSupplyDropZone",
    "AmericaParticleCannonUplink",
    "AmericaPowerPlant",
    "AmericaStrategyCenter",
    "AmericaSupplyCenter",
    "AmericaWarFactory",
];

/// The md_chi05 base monitor structure nearest `from`: ENEMY_USA's airfields first
/// (they send the Comanche raids), then its Particle Cannon, the rest of its base,
/// and then ENEMY_GLA's.
fn chi05_target(w: &World, from: [f32; 3]) -> Option<(u32, [f32; 3])> {
    let core = w.core();
    let gla = player_named(w, "ENEMY_GLA");
    let usa = player_named(w, "ENEMY_USA");
    let d = |p: [f32; 3]| hypot(p[0] - from[0], p[1] - from[1]);
    let pick = |players: &[u32], list: &[&str]| {
        core.objects()
            .filter(|o| {
                o.actor.health > 0.0
                    && players.contains(&o.actor.player)
                    && list.contains(&core.templates()[o.template].name.as_str())
                    && o.position[0] > 0.0
            })
            .min_by(|a, b| d(a.position).total_cmp(&d(b.position)))
            .map(|o| (o.actor.id, o.position))
    };
    pick(&[usa], &["AmericaAirfield"])
        .or_else(|| pick(&[usa], &["AmericaParticleCannonUplink"]))
        .or_else(|| pick(&[usa, gla], &CHI05_USA))
        .or_else(|| pick(&[gla], &CHI05_GLA))
}

/// The md_chi05 base monitor structure with the most others within 300 of it.
fn chi05_nuke_target(w: &World) -> Option<[f32; 3]> {
    let core = w.core();
    let gla = player_named(w, "ENEMY_GLA");
    let usa = player_named(w, "ENEMY_USA");
    let monitored: Vec<[f32; 3]> = core
        .objects()
        .filter(|o| {
            let name = core.templates()[o.template].name.as_str();
            o.actor.health > 0.0
                && ((o.actor.player == gla && CHI05_GLA.contains(&name))
                    || ((o.actor.player == gla || o.actor.player == usa)
                        && CHI05_USA.contains(&name)))
        })
        .map(|o| o.position)
        .collect();
    let near = |p: [f32; 3]| {
        monitored
            .iter()
            .filter(|q| hypot(q[0] - p[0], q[1] - p[1]) < 300.0)
            .count()
    };
    monitored.iter().copied().max_by_key(|&p| near(p))
}

/// The civilian oil derricks beside md_chi05's base the human does not own yet.
fn chi05_derricks(w: &World) -> Vec<u32> {
    let core = w.core();
    core.objects()
        .filter(|o| {
            core.templates()[o.template].name == "TechOilDerrick"
                && o.actor.player != human(w)
                && hypot(o.position[0] - 3650.0, o.position[1] - 3520.0) < 300.0
        })
        .map(|o| o.actor.id)
        .collect()
}

/// The command center keeps two dozers, the barracks researches
/// Upgrade_InfantryCaptureBuilding, the Red Guards capture the derricks beside the
/// base, the Nuke Silo fires on the densest cluster of base monitor structures, and
/// the Gattling tanks guard the base against air raids while the US base stands. The rest gathers 1300 short of the base
/// monitors' structure nearest the base (US airfields first, then the Particle
/// Cannon) and attacks it once sixteen stand there; units already at it keep on
/// while five or more of them remain, otherwise they fall back to gather again.
fn chi05_command(w: &World) -> Vec<Message> {
    let core = w.core();
    let mut m = china_economy(w, &CHI05_PLAN, 0, true);
    m.extend(keep_dozers(w, CHINA_DOZER, 2));
    let state = core.upgrades_of(human(w));
    let have =
        |set: fn(&rsage_sim::upgrade::PlayerState) -> &std::collections::BTreeSet<String>| {
            state.is_some_and(|s| set(s).contains("Upgrade_InfantryCaptureBuilding"))
        };
    if let Some(barracks) = built(w, "ChinaBarracks")
        && !have(|s| &s.completed)
        && !have(|s| &s.in_production)
        && money(w) >= 1000
    {
        m.push(select(&[barracks]));
        m.push(message(
            json!({"type": "queue_upgrade", "upgrade": "Upgrade_InfantryCaptureBuilding"}),
        ));
    }
    if have(|s| &s.completed) {
        m.extend(capture_with(
            w,
            "ChinaInfantryRedguard",
            "SpecialAbilityRedGuardCaptureBuilding",
            &chi05_derricks(w),
        ));
    }
    m.extend(fire_superweapon(
        w,
        "ChinaNuclearMissileLauncher",
        "SuperweaponNeutronMissile",
        chi05_nuke_target(w),
    ));
    let name = |id: u32| {
        core.object(id)
            .map(|o| core.templates()[o.template].name.as_str())
    };
    let at = damaged_building(w).unwrap_or(CHI05_BASE);
    let units: Vec<u32> = strike_force(w)
        .into_iter()
        .filter(|&id| name(id) != Some("ChinaInfantryRedguard"))
        .collect();
    let raids = flag(w, "MDCHI05_USABase_Alive");
    let (guard, force): (Vec<u32>, Vec<u32>) = units
        .into_iter()
        .partition(|&id| raids && name(id) == Some("ChinaTankGattling"));
    let idle_guard: Vec<u32> = guard.into_iter().filter(|&id| idle(w, id)).collect();
    order(
        &mut m,
        &idle_guard,
        json!({"type": "do_attack_move_to", "position": at}),
    );
    m.extend(staged_assault(
        w,
        CHI05_BASE,
        force,
        chi05_target(w, CHI05_BASE),
        16,
    ));
    m
}

/// `ids`, if any, are selected and given `order`.
fn order(m: &mut Vec<Message>, ids: &[u32], order: serde_json::Value) {
    if !ids.is_empty() {
        m.push(select(ids));
        m.push(message(order));
    }
}

/// `force` gathers at a staging point 1300 short of `target` on the way from `base`
/// and attacks it once `wave` stand there; units already at it keep on while five or
/// more of them remain, otherwise they fall back to gather again.
fn staged_assault(
    w: &World,
    base: [f32; 3],
    force: Vec<u32>,
    target: Option<(u32, [f32; 3])>,
    wave: usize,
) -> Vec<Message> {
    let core = w.core();
    let mut m = vec![];
    let Some((target, p)) = target else {
        return m;
    };
    let gap = hypot(base[0] - p[0], base[1] - p[1]).max(1.0);
    let k = (1300.0 / gap).min(1.0);
    let stage = [
        p[0] + (base[0] - p[0]) * k,
        p[1] + (base[1] - p[1]) * k,
        0.0,
    ];
    let dist = |id: u32, to: [f32; 3]| {
        let q = core.object(id).unwrap().position;
        hypot(q[0] - to[0], q[1] - to[1])
    };
    let (staged, rest): (Vec<u32>, Vec<u32>) =
        force.into_iter().partition(|&id| dist(id, stage) < 600.0);
    let (engaged, travelling): (Vec<u32>, Vec<u32>) =
        rest.into_iter().partition(|&id| dist(id, p) < 1300.0);
    let attack = |m: &mut Vec<Message>, group: &[u32]| {
        let (near, far): (Vec<u32>, Vec<u32>) = group.iter().partition(|&&id| dist(id, p) < 400.0);
        order(
            m,
            &near,
            json!({"type": "do_attack_object", "target": target}),
        );
        order(m, &far, json!({"type": "do_attack_move_to", "position": p}));
    };
    let mut to_stage: Vec<u32> = travelling.into_iter().filter(|&id| idle(w, id)).collect();
    if engaged.len() >= 5 {
        attack(&mut m, &engaged);
    } else {
        to_stage.extend(engaged.into_iter().filter(|&id| idle(w, id)));
    }
    if staged.len() >= wave {
        attack(&mut m, &staged);
    } else {
        to_stage.extend(staged.into_iter().filter(|&id| idle(w, id)));
    }
    order(
        &mut m,
        &to_stage,
        json!({"type": "do_attack_move_to", "position": stage}),
    );
    m
}

/// The human's `building` fires its ready `power` at `target`.
fn fire_superweapon(
    w: &World,
    building: &str,
    power: &str,
    target: Option<[f32; 3]>,
) -> Vec<Message> {
    match (built(w, building), target) {
        (Some(b), Some(p))
            if w.core()
                .special_power_status(b, power)
                .is_some_and(|(ready, _)| ready) =>
        {
            vec![
                select(&[b]),
                message(
                    json!({"type": "do_special_power_at_location", "power": power, "position": p, "angle": 0.0, "source": b}),
                ),
            ]
        }
        _ => vec![],
    }
}

/// Source-derived walkthrough of the fifth China mission (md_chi05, Easy): the base
/// adds power, a war factory, a Nuke Silo and Gattling Cannons, its Red Guards
/// capture the oil derricks beside it, and the silo's neutron missiles and waves of
/// twenty Overlords and starting units destroy every structure
/// US_Base_Status_Monitor_Stuff counts, then every one GLA_Base_Status_Monitor_Stuff
/// counts, so CINE_ENDSetup plays the parade and CINE_ENDVictory ends the campaign.
#[test]
fn chi05_walkthrough_reaches_victory() {
    let Some(mut w) = mission("maps/md_chi05/md_chi05.map", "easy") else {
        return;
    };
    let steps = [Step {
        name: "destroy the US base, then the GLA base",
        repeat: Some(150),
        ready: |w| flag(w, "IFINTRO_DONE"),
        orders: chi05_command,
    }];
    let log = walk(
        &mut w,
        &steps,
        |w| {
            matches!(
                w.core().script_engine().unwrap().ending.window,
                Some((rsage_sim::scripts::Outcome::Victory, _))
            )
        },
        180_000,
    );
    eprintln!("{log:?}");
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
}

/// A Generals' Challenge mission: the persona's `template` in the one human slot on
/// the map's own sides (TheChallengeGameInfo).
fn challenge(map: &str, template: &str, difficulty: &str) -> Option<World> {
    let vfs = vfs()?;
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": 1_000_000,
        "terrain": {"map": map, "active_boundary": 0},
        "map_objects": true, "map_sides": true, "difficulty": difficulty,
        "challenge": {"template": template},
        "objects": [], "messages": [],
    });
    Some(rsage_scenario::load_value(vfs, scenario).unwrap().initial)
}

/// Where the Air Force General's army gathers, before its base.
const GC_AIRF_BASE: [f32; 3] = [700.0, 700.0, 0.0];

/// A GC_AIRF_PLAN position for this map: as given for a Command Center in the
/// west, mirrored east-west about it for one starting in the east (GC_Stealth).
fn gc_at(w: &World, p: [f32; 2]) -> [f32; 2] {
    let core = w.core();
    let me = human(w);
    let cc = core
        .objects()
        .find(|o| o.actor.player == me && core.templates()[o.template].is_kind_of("COMMANDCENTER"));
    match cc.map(|o| o.position) {
        Some(c) if c[0] > 1500.0 => [c[0] + 450.0 - p[0], c[1] - 330.0 + p[1]],
        _ => p,
    }
}

/// GC_AIRF_BASE on this map (gc_at).
fn gc_base(w: &World) -> [f32; 3] {
    let p = gc_at(w, [GC_AIRF_BASE[0], GC_AIRF_BASE[1]]);
    [p[0], p[1], 0.0]
}

/// The Air Force General's base from its Command Center, built in order: power, the
/// supply center by the dock, a barracks, a war factory, a strategy center, two
/// supply drop zones (six 250 crates every two minutes each), an airfield, a
/// Particle Cannon Uplink and Patriots toward the enemy.
const GC_AIRF_PLAN: [(&str, Option<&str>, [f32; 2], u32); 19] = [
    ("AirF_AmericaPowerPlant", None, [600.0, 200.0], 800),
    ("AirF_AmericaSupplyCenter", None, [400.0, 120.0], 2000),
    ("AirF_AmericaBarracks", None, [550.0, 450.0], 600),
    ("AirF_AmericaWarFactory", None, [700.0, 450.0], 2000),
    ("AirF_AmericaPowerPlant", None, [800.0, 200.0], 800),
    ("AirF_AmericaStrategyCenter", None, [900.0, 650.0], 2500),
    ("AirF_AmericaSupplyDropZone", None, [250.0, 450.0], 2500),
    ("AirF_AmericaPowerPlant", None, [1000.0, 200.0], 800),
    ("AirF_AmericaSupplyDropZone", None, [1100.0, 700.0], 2500),
    ("AirF_AmericaPowerPlant", None, [1000.0, 350.0], 800),
    ("AirF_AmericaAirfield", None, [450.0, 700.0], 800),
    ("AirF_AmericaPowerPlant", None, [200.0, 600.0], 800),
    (
        "AirF_AmericaParticleCannonUplink",
        None,
        [200.0, 850.0],
        5000,
    ),
    ("AirF_AmericaPowerPlant", None, [350.0, 400.0], 800),
    ("AirF_AmericaPowerPlant", None, [1100.0, 200.0], 800),
    ("AirF_AmericaAirfield", None, [450.0, 700.0], 800),
    ("AirF_AmericaPatriotBattery", None, [650.0, 750.0], 1000),
    ("AirF_AmericaPatriotBattery", None, [950.0, 850.0], 1000),
    ("AirF_AmericaPatriotBattery", None, [1150.0, 500.0], 1000),
];

/// GC_AIRF_PLAN with the Patriots before the Particle Cannon: the Air Force
/// General's Comanche and Raptor waves reach the Superweapon General's base before
/// the uplink is paid for.
const GC_SUPW_PLAN: [(&str, Option<&str>, [f32; 2], u32); 19] = [
    ("AirF_AmericaPowerPlant", None, [600.0, 200.0], 800),
    ("AirF_AmericaSupplyCenter", None, [400.0, 120.0], 2000),
    ("AirF_AmericaBarracks", None, [550.0, 450.0], 600),
    ("AirF_AmericaWarFactory", None, [700.0, 450.0], 2000),
    ("AirF_AmericaPowerPlant", None, [800.0, 200.0], 800),
    ("AirF_AmericaStrategyCenter", None, [900.0, 650.0], 2500),
    ("AirF_AmericaSupplyDropZone", None, [250.0, 450.0], 2500),
    ("AirF_AmericaPowerPlant", None, [1000.0, 200.0], 800),
    ("AirF_AmericaSupplyDropZone", None, [1100.0, 700.0], 2500),
    ("AirF_AmericaPowerPlant", None, [1000.0, 350.0], 800),
    ("AirF_AmericaAirfield", None, [450.0, 700.0], 800),
    ("AirF_AmericaPowerPlant", None, [200.0, 600.0], 800),
    ("AirF_AmericaPatriotBattery", None, [650.0, 750.0], 1000),
    ("AirF_AmericaPatriotBattery", None, [950.0, 850.0], 1000),
    ("AirF_AmericaPatriotBattery", None, [1150.0, 500.0], 1000),
    (
        "AirF_AmericaParticleCannonUplink",
        None,
        [200.0, 850.0],
        5000,
    ),
    ("AirF_AmericaPowerPlant", None, [350.0, 400.0], 800),
    ("AirF_AmericaPowerPlant", None, [1100.0, 200.0], 800),
    ("AirF_AmericaAirfield", None, [450.0, 700.0], 800),
];

/// Whether `template` is one the enemy must lose: one of `goal`, or with none
/// given, a build facility (Player::hasAnyBuildFacility).
fn gc_goal(w: &World, template: usize, goal: &[&str]) -> bool {
    let core = w.core();
    if goal.is_empty() {
        core.is_build_facility(template)
    } else {
        goal.contains(&core.templates()[template].name.as_str())
    }
}

/// The `enemies`' goal object (gc_goal) nearest `from`.
fn gc_target(w: &World, enemies: &[u32], goal: &[&str], from: [f32; 3]) -> Option<(u32, [f32; 3])> {
    let core = w.core();
    core.objects()
        .filter(|o| {
            enemies.contains(&o.actor.player)
                && o.actor.health > 0.0
                && gc_goal(w, o.template, goal)
        })
        .min_by(|a, b| {
            let d = |p: [f32; 3]| hypot(p[0] - from[0], p[1] - from[1]);
            d(a.position).total_cmp(&d(b.position))
        })
        .map(|o| (o.actor.id, o.position))
}

/// Whether a living structure of a player hostile to the human stands within
/// `range` of `at`.
fn hostile_near(w: &World, at: [f32; 3], range: f32) -> bool {
    let core = w.core();
    let me = human(w);
    core.objects().any(|o| {
        o.actor.player != me
            && o.actor.health > 0.0
            && core.templates()[o.template].is_kind_of("STRUCTURE")
            && core.player_relationship(me, o.actor.player)
                == rsage_sim::players::Relationship::Enemies
            && hypot(o.position[0] - at[0], o.position[1] - at[1]) < range
    })
}

/// One of the `enemies`' dozers.
fn gc_dozer_target(w: &World, enemies: &[u32]) -> Option<u32> {
    let core = w.core();
    core.objects()
        .find(|o| {
            enemies.contains(&o.actor.player)
                && o.actor.health > 0.0
                && core.templates()[o.template].is_kind_of("DOZER")
        })
        .map(|o| o.actor.id)
}

/// The enemy units and defenses that shoot down Auroras.
const GC_ANTI_AIR: [&str; 6] = [
    "Gattling",
    "TankHunter",
    "Stinger",
    "QuadCannon",
    "Patriot",
    "Avenger",
];

/// The `enemies`' goal object (gc_goal) with the fewest anti-air objects within 450,
/// nearest the base among equals.
fn gc_bomb_target(w: &World, enemies: &[u32], goal: &[&str]) -> Option<u32> {
    let core = w.core();
    let d = |a: [f32; 3], b: [f32; 3]| hypot(a[0] - b[0], a[1] - b[1]);
    let anti_air: Vec<[f32; 3]> = core
        .objects()
        .filter(|o| {
            let name = core.templates()[o.template].name.as_str();
            enemies.contains(&o.actor.player)
                && o.actor.health > 0.0
                && GC_ANTI_AIR.iter().any(|n| name.contains(n))
        })
        .map(|o| o.position)
        .collect();
    core.objects()
        .filter(|o| {
            enemies.contains(&o.actor.player)
                && o.actor.health > 0.0
                && gc_goal(w, o.template, goal)
        })
        .min_by_key(|o| {
            let guards = anti_air
                .iter()
                .filter(|&&p| d(p, o.position) < 450.0)
                .count();
            (guards, d(o.position, gc_base(w)) as i32)
        })
        .map(|o| o.actor.id)
}

/// The sciences the Air Force General buys with its rank points, in order.
const GC_AIRF_SCIENCES: [&str; 6] = [
    "SCIENCE_AirF_CarpetBomb",
    "AirF_SCIENCE_A10ThunderboltMissileStrike1",
    "SCIENCE_SpectreGunship1",
    "AirF_SCIENCE_A10ThunderboltMissileStrike2",
    "AirF_SCIENCE_A10ThunderboltMissileStrike3",
    "SCIENCE_SpectreGunship2",
];

/// A USA general playing the challenges with the Air Force General's plan: its
/// templates' prefix and the sciences its rank buys in order.
struct GcGeneral {
    prefix: &'static str,
    sciences: &'static [&'static str],
    /// The base, built in order, and where the army gathers (gc_at positions).
    plan: &'static Plan,
    base: [f32; 2],
    /// The war factory's main tank, if the general builds one.
    tank: Option<&'static str>,
    /// What the enemy must lose to end the mission; none for every build facility.
    goal: &'static [&'static str],
    /// Enemy templates struck before the goal, in order.
    first: &'static [&'static str],
}

const GC_AIRF: GcGeneral = GcGeneral {
    prefix: "AirF_",
    sciences: &GC_AIRF_SCIENCES,
    plan: &GC_AIRF_PLAN,
    base: [GC_AIRF_BASE[0], GC_AIRF_BASE[1]],
    tank: None,
    goal: &[],
    first: &[],
};

/// The Superweapon General (ChallengeMode.ini GeneralPersona3) on the same plan.
const GC_SUPW: GcGeneral = GcGeneral {
    prefix: "SupW_",
    sciences: &[],
    plan: &GC_SUPW_PLAN,
    base: [GC_AIRF_BASE[0], GC_AIRF_BASE[1]],
    tank: None,
    goal: &[],
    first: &[],
};

/// The Superweapon General against the China Boss: its start plateau leaves the
/// map only by the bridge east of the Command Center, so the base keeps the way to
/// it clear, the army holds the bridgehead, and the war factory builds Paladins
/// once the general buys them.
const GC_SUPW_BOSS: GcGeneral = GcGeneral {
    sciences: &["SCIENCE_PaladinTank"],
    plan: &GC_BOSS_PLAN,
    base: [700.0, 210.0],
    tank: Some("SupW_AmericaTankPaladin"),
    // GC_ChinaBoss's "Boss is defeated" (PLAYER_HAS_OBJECT_COMPARISON of each).
    goal: &[
        "Boss_Airfield",
        "Boss_Barracks",
        "Boss_WarFactory",
        "Boss_CommandCenter",
        "Boss_VehicleDozer",
    ],
    ..GC_SUPW
};

const GC_BOSS_PLAN: [(&str, Option<&str>, [f32; 2], u32); 17] = [
    ("AirF_AmericaPowerPlant", None, [60.0, 60.0], 800),
    ("AirF_AmericaSupplyCenter", None, [150.0, 470.0], 2000),
    ("AirF_AmericaBarracks", None, [560.0, 70.0], 600),
    ("AirF_AmericaWarFactory", None, [690.0, 320.0], 2000),
    ("AirF_AmericaPowerPlant", None, [60.0, 160.0], 800),
    ("AirF_AmericaStrategyCenter", None, [760.0, 70.0], 2500),
    ("AirF_AmericaSupplyDropZone", None, [520.0, 330.0], 2500),
    ("AirF_AmericaPowerPlant", None, [60.0, 260.0], 800),
    ("AirF_AmericaSupplyDropZone", None, [150.0, 240.0], 2500),
    ("AirF_AmericaPowerPlant", None, [60.0, 360.0], 800),
    ("AirF_AmericaAirfield", None, [330.0, 90.0], 800),
    ("AirF_AmericaPowerPlant", None, [150.0, 360.0], 800),
    (
        "AirF_AmericaParticleCannonUplink",
        None,
        [300.0, 480.0],
        5000,
    ),
    ("AirF_AmericaPowerPlant", None, [440.0, 440.0], 800),
    ("AirF_AmericaPatriotBattery", None, [820.0, 330.0], 1000),
    ("AirF_AmericaPatriotBattery", None, [600.0, 130.0], 1000),
    ("AirF_AmericaPatriotBattery", None, [820.0, 110.0], 1000),
];

/// The Superweapon General against the Laser General, who rebuilds whatever falls
/// with money the map's scripts keep topping up: a compact base north of the
/// Command Center, Paladins, and strikes on its dozers and then its Command Center
/// before the rest of its base.
const GC_SUPW_LASER: GcGeneral = GcGeneral {
    sciences: &["SCIENCE_PaladinTank"],
    plan: &GC_LASER_PLAN,
    base: [700.0, 600.0],
    tank: Some("SupW_AmericaTankPaladin"),
    first: &["Lazr_AmericaVehicleDozer", "Lazr_AmericaCommandCenter"],
    ..GC_SUPW
};

const GC_LASER_PLAN: [(&str, Option<&str>, [f32; 2], u32); 17] = [
    ("AirF_AmericaPowerPlant", None, [179.0, 67.0], 800),
    ("AirF_AmericaSupplyCenter", None, [269.0, 477.0], 2000),
    ("AirF_AmericaBarracks", None, [679.0, 77.0], 600),
    ("AirF_AmericaWarFactory", None, [809.0, 327.0], 2000),
    ("AirF_AmericaPowerPlant", None, [179.0, 167.0], 800),
    ("AirF_AmericaStrategyCenter", None, [879.0, 77.0], 2500),
    ("AirF_AmericaSupplyDropZone", None, [639.0, 337.0], 2500),
    ("AirF_AmericaPowerPlant", None, [179.0, 267.0], 800),
    ("AirF_AmericaSupplyDropZone", None, [269.0, 247.0], 2500),
    ("AirF_AmericaPowerPlant", None, [179.0, 367.0], 800),
    ("AirF_AmericaAirfield", None, [449.0, 97.0], 800),
    ("AirF_AmericaPowerPlant", None, [269.0, 367.0], 800),
    (
        "AirF_AmericaParticleCannonUplink",
        None,
        [419.0, 487.0],
        5000,
    ),
    ("AirF_AmericaPowerPlant", None, [559.0, 447.0], 800),
    ("AirF_AmericaPatriotBattery", None, [939.0, 337.0], 1000),
    ("AirF_AmericaPatriotBattery", None, [719.0, 137.0], 1000),
    ("AirF_AmericaPatriotBattery", None, [939.0, 117.0], 1000),
];

/// `name` (an `AirF_` template) for the general whose templates start `prefix`.
fn gc_name(prefix: &str, name: &'static str) -> &'static str {
    if prefix == "AirF_" {
        return name;
    }
    static NAMES: std::sync::Mutex<std::collections::BTreeMap<String, &'static str>> =
        std::sync::Mutex::new(std::collections::BTreeMap::new());
    let renamed = name.replacen("AirF_", prefix, 1);
    let mut names = NAMES.lock().unwrap();
    names
        .entry(renamed.clone())
        .or_insert_with(|| Box::leak(renamed.into_boxed_str()))
}

/// The Air Force General keeps two dozers building GC_AIRF_PLAN and three supply
/// Chinooks, and two Rangers capture the oil derricks near the base. Leaving 5000 for the base
/// until its Particle Cannon stands, each airfield keeps four Auroras and the war
/// factory up to twelve Humvees and Tomahawks with an Avenger for every four, which
/// guard the base. The Particle Cannon and the idle Auroras strike the enemy build
/// facility nearest the base.
fn gc_airf_command(w: &World, enemies: &[&str], general: &GcGeneral) -> Vec<Message> {
    let core = w.core();
    let n = |name: &'static str| gc_name(general.prefix, name);
    let jet = n("AirF_AmericaJetAurora");
    let base = {
        let p = gc_at(w, general.base);
        [p[0], p[1], 0.0]
    };
    let me = human(w);
    // The plan goes in order: nothing later is built before the first missing entry.
    let mut plan: Vec<_> = vec![];
    for &(unit, needs, p, cost) in general.plan {
        let unit = n(unit);
        plan.push((unit, needs, gc_at(w, p), cost));
        if all_built(w, unit).len() < plan.iter().filter(|e| e.0 == unit).count() {
            break;
        }
    }
    let mut m = build_base(w, &plan);
    m.extend(keep_dozers(
        w,
        (
            n("AirF_AmericaCommandCenter"),
            n("AirF_AmericaVehicleDozer"),
        ),
        2,
    ));
    let count = |unit: &str| units_of(w, unit).len();
    let chinooks = count(n("AirF_AmericaVehicleChinook"));
    if let Some(center) = built(w, n("AirF_AmericaSupplyCenter"))
        && chinooks + queued(w, center) < 3
        && queued(w, center) == 0
        && money(w) >= 1200
        && built(w, n("AirF_AmericaWarFactory")).is_some()
    {
        m.push(select(&[center]));
        m.push(message(json!({"type": "queue_unit_create", "unit": n("AirF_AmericaVehicleChinook"), "production_id": w.tick()})));
    }
    // Idle Chinooks fly past their 700 scan distance (ChinookAIUpdate
    // SupplyWarehouseScanDistance) to the stocked warehouse nearest the supply center
    // that no enemy structure guards.
    if let Some(center) = built(w, n("AirF_AmericaSupplyCenter")) {
        let from = core.object(center).unwrap().position;
        let warehouse = core
            .objects()
            .filter(|o| {
                let name = core.templates()[o.template].name.as_str();
                (name.contains("SupplyDock") || name.contains("SupplyPile"))
                    && core.warehouse_boxes(o.actor.id).is_some_and(|b| b > 0)
                    && !hostile_near(w, o.position, 600.0)
            })
            .min_by(|a, b| {
                let d = |p: [f32; 3]| hypot(p[0] - from[0], p[1] - from[1]);
                d(a.position).total_cmp(&d(b.position))
            });
        let idle_chinooks: Vec<u32> = units_of(w, n("AirF_AmericaVehicleChinook"))
            .into_iter()
            .chain(units_of(w, "AFG_AmericaVehicleChinook"))
            .filter(|&id| idle(w, id))
            .collect();
        if let Some(warehouse) = warehouse {
            order(
                &mut m,
                &idle_chinooks,
                json!({"type": "dock", "target": warehouse.actor.id}),
            );
        }
    }
    // The barracks researches capturing buildings and trains Rangers to take the
    // oil derricks near the base while any remain.
    let derricks = derricks_near(w, gc_at(w, [300.0, 300.0]), 700.0);
    if let Some(barracks) = built(w, n("AirF_AmericaBarracks"))
        && !derricks.is_empty()
    {
        let state = core.upgrades_of(me);
        let have =
            |set: fn(&rsage_sim::upgrade::PlayerState) -> &std::collections::BTreeSet<String>| {
                state.is_some_and(|s| set(s).contains("Upgrade_InfantryCaptureBuilding"))
            };
        if !have(|s| &s.completed) && !have(|s| &s.in_production) && money(w) >= 1000 {
            m.push(select(&[barracks]));
            m.push(message(
                json!({"type": "queue_upgrade", "upgrade": "Upgrade_InfantryCaptureBuilding"}),
            ));
        } else if count(n("AirF_AmericaInfantryRanger")) + queued(w, barracks) < 2
            && queued(w, barracks) == 0
            && money(w) >= 225
        {
            m.push(select(&[barracks]));
            m.push(message(json!({"type": "queue_unit_create", "unit": n("AirF_AmericaInfantryRanger"), "production_id": w.tick() + 3})));
        }
        if have(|s| &s.completed) {
            m.extend(capture_with(
                w,
                n("AirF_AmericaInfantryRanger"),
                "SpecialAbilityRangerCaptureBuilding",
                &derricks,
            ));
        }
    }
    // The factory leaves the base's next structures their money until the
    // Particle Cannon stands.
    let reserve = if built(w, n("AirF_AmericaParticleCannonUplink")).is_some() {
        0
    } else {
        5000
    };
    let mut cash = money(w).saturating_sub(reserve);
    let jet_cost = core
        .templates()
        .iter()
        .position(|t| t.name == jet)
        .map_or(0, |t| core.build_cost_of(me, t).max(0) as u32);
    for (k, airfield) in all_built(w, n("AirF_AmericaAirfield"))
        .into_iter()
        .enumerate()
    {
        if count(jet) + queued(w, airfield) < 4 * (k + 1)
            && queued(w, airfield) == 0
            && cash >= jet_cost
            && core.can_make_unit(airfield, jet) == rsage_sim::command::CanMake::Ok
        {
            cash -= jet_cost;
            m.push(select(&[airfield]));
            m.push(message(json!({"type": "queue_unit_create", "unit": jet, "production_id": w.tick() + 11 + k as u32})));
        }
    }
    let ground = count(n("AirF_AmericaVehicleHumvee"))
        + count(n("AirF_AmericaVehicleTomahawk"))
        + count(n("AirF_AmericaTankAvenger"))
        + general.tank.map_or(0, count);
    for (k, factory) in all_built(w, n("AirF_AmericaWarFactory"))
        .into_iter()
        .enumerate()
    {
        let makes =
            |unit: &str| core.can_make_unit(factory, unit) == rsage_sim::command::CanMake::Ok;
        let others = count(n("AirF_AmericaVehicleHumvee"))
            + count(n("AirF_AmericaVehicleTomahawk"))
            + general.tank.map_or(0, count);
        let unit = if count(n("AirF_AmericaTankAvenger")) * 4 < others
            && makes(n("AirF_AmericaTankAvenger"))
        {
            n("AirF_AmericaTankAvenger")
        } else if let Some(tank) = general.tank.filter(|&t| makes(t)) {
            tank
        } else if count(n("AirF_AmericaVehicleTomahawk")) < count(n("AirF_AmericaVehicleHumvee"))
            && makes(n("AirF_AmericaVehicleTomahawk"))
        {
            n("AirF_AmericaVehicleTomahawk")
        } else {
            n("AirF_AmericaVehicleHumvee")
        };
        let cost = core
            .templates()
            .iter()
            .position(|t| t.name == unit)
            .map_or(0, |t| core.build_cost_of(me, t).max(0) as u32);
        if ground < 12 && queued(w, factory) < 2 && cash >= cost {
            cash -= cost;
            m.push(select(&[factory]));
            m.push(message(json!({"type": "queue_unit_create", "unit": unit, "production_id": w.tick() + 1 + k as u32})));
        }
    }
    let enemy: Vec<u32> = enemies.iter().map(|n| player_named(w, n)).collect();
    // The general's first targets go before the goal, in order; with no goal object
    // left but dozers, the enemy's dozers are the last targets.
    let dozer_id = general
        .first
        .iter()
        .find_map(|&t| gc_target(w, &enemy, &[t], base).map(|t| t.0))
        .or_else(|| {
            gc_target(w, &enemy, general.goal, base)
                .is_none()
                .then(|| gc_dozer_target(w, &enemy))
                .flatten()
        });
    let dozer_at = dozer_id.map(|id| core.object(id).unwrap().position);
    m.extend(fire_superweapon(
        w,
        n("AirF_AmericaParticleCannonUplink"),
        "SuperweaponParticleUplinkCannon",
        dozer_at.or(gc_target(w, &enemy, general.goal, base).map(|t| t.1)),
    ));
    // Humvees and Tomahawks are transports (KindOf TRANSPORT), so the army is every
    // ground vehicle but the dozers and supply carriers; it guards the base.
    let force: Vec<u32> = core
        .objects()
        .filter(|o| {
            let t = &core.templates()[o.template];
            o.actor.player == me
                && o.actor.health > 0.0
                && t.is_kind_of("SELECTABLE")
                && t.is_kind_of("VEHICLE")
                && !t.is_kind_of("AIRCRAFT")
                && !t.is_kind_of("DOZER")
                && !t.is_kind_of("HARVESTER")
                && idle(w, o.actor.id)
        })
        .map(|o| o.actor.id)
        .collect();
    let at = damaged_building(w)
        .or_else(|| raider_near(w, base, 800.0).map(|r| r.1))
        .unwrap_or(base);
    order(
        &mut m,
        &force,
        json!({"type": "do_attack_move_to", "position": at}),
    );
    // Rank points buy the Carpet Bomb, A-10 strikes and the Spectre Gunship, which
    // strike the build facility with the least anti-air around it.
    let bomb_at = dozer_at
        .or(gc_bomb_target(w, &enemy, general.goal).map(|id| core.object(id).unwrap().position));
    if let Some(rank) = core.rank_of(me)
        && rank.purchase_points > 0
        && let Some(science) = general.sciences.iter().find(|s| !rank.has(s))
    {
        m.push(message(
            json!({"type": "purchase_science", "science": science}),
        ));
    }
    for (building, power) in [
        (
            n("AirF_AmericaStrategyCenter"),
            "AirF_SuperweaponCarpetBomb",
        ),
        (
            n("AirF_AmericaCommandCenter"),
            "AirF_SuperweaponA10ThunderboltMissileStrike",
        ),
        (
            n("AirF_AmericaCommandCenter"),
            "AirF_SuperweaponSpectreGunship",
        ),
    ] {
        m.extend(fire_superweapon(w, building, power, bomb_at));
    }
    // Idle Auroras bomb the build facility with the least anti-air around it.
    let auroras: Vec<u32> = units_of(w, jet)
        .into_iter()
        .filter(|&id| idle(w, id))
        .collect();
    if let Some(target) = dozer_id.or(gc_bomb_target(w, &enemy, general.goal)) {
        order(
            &mut m,
            &auroras,
            json!({"type": "do_attack_object", "target": target}),
        );
    }
    m
}

/// The Air Force General plays the challenge `map` with `orders` until victory, and
/// CHALLENGE_0's `next` mission then starts as a challenge without a boundary.
fn gc_airf_walkthrough(map: &str, orders: fn(&World) -> Vec<Message>, next: &str) {
    gc_walkthrough("FactionAmericaAirForceGeneral", map, orders, Some(next));
}

/// The player playing `faction` plays the challenge `map` with `orders` until
/// victory, and its campaign's `next` mission then starts as a challenge without a
/// boundary.
fn gc_walkthrough(
    faction: &str,
    map: &str,
    orders: fn(&World) -> Vec<Message>,
    next: Option<&str>,
) {
    let Some(mut w) = challenge(map, faction, "easy") else {
        return;
    };
    let steps = [Step {
        name: "destroy the enemy's build facilities",
        repeat: Some(150),
        ready: |_| true,
        orders,
    }];
    let log = walk(
        &mut w,
        &steps,
        |w| {
            matches!(
                w.core().script_engine().unwrap().ending.window,
                Some((rsage_sim::scripts::Outcome::Victory, _))
            )
        },
        180_000,
    );
    eprintln!("{log:?}");
    assert!(
        w.core().boundaries().is_empty(),
        "{:?}",
        w.core().boundaries()
    );
    let Some(next) = next else {
        return;
    };
    let mut next = challenge(next, faction, "easy").unwrap();
    while next.tick() < 30 {
        next.step(|_| {});
    }
    assert!(
        next.core().boundaries().is_empty(),
        "{:?}",
        next.core().boundaries()
    );
}

/// Source-derived walkthrough of the Generals' Challenge's first mission for the
/// Air Force General (Campaign.ini CHALLENGE_0 Mission01, GC_ChemGeneral, Easy):
/// the player's base grows from its Command Center, its ground army holds the base,
/// and its Auroras and Particle Cannon destroy every SkirmishGLA build facility,
/// so END_Start_USA's PLAYER_ALL_BUILDFACILITIES_DESTROYED ends the mission in
/// victory and GC_NukeGeneral starts.
#[test]
fn gc_chem_walkthrough_reaches_victory() {
    gc_airf_walkthrough(
        "maps/GC_ChemGeneral/GC_ChemGeneral.map",
        |w| gc_airf_command(w, &["SkirmishGLA"], &GC_AIRF),
        "maps/GC_NukeGeneral/GC_NukeGeneral.map",
    );
}

/// Source-derived walkthrough of the Air Force General's second challenge
/// (CHALLENGE_0 Mission02, GC_NukeGeneral, Easy): the same base and strikes destroy
/// every AIOpponent build facility, its eighteen power plants included, so
/// END_Start_USA wins and GC_SuperWeaponsGeneral starts.
#[test]
fn gc_nuke_walkthrough_reaches_victory() {
    gc_airf_walkthrough(
        "maps/GC_NukeGeneral/GC_NukeGeneral.map",
        |w| gc_airf_command(w, &["AIOpponent"], &GC_AIRF),
        "maps/GC_SuperWeaponsGeneral/GC_SuperWeaponsGeneral.map",
    );
}

/// Source-derived walkthrough of the Air Force General's third challenge
/// (CHALLENGE_0 Mission03, GC_SuperWeaponsGeneral, Easy): the same base and strikes
/// destroy every AIOpponent build facility, so END_Start_USA wins and GC_TankGeneral
/// starts.
#[test]
fn gc_superweapons_walkthrough_reaches_victory() {
    gc_airf_walkthrough(
        "maps/GC_SuperWeaponsGeneral/GC_SuperWeaponsGeneral.map",
        |w| gc_airf_command(w, &["AIOpponent"], &GC_AIRF),
        "maps/GC_TankGeneral/GC_TankGeneral.map",
    );
}

/// Source-derived walkthrough of the Air Force General's fourth challenge
/// (CHALLENGE_0 Mission04, GC_TankGeneral, Easy): the Chinooks fly to the farther
/// supply piles once the dock runs dry, kills raise the general's rank for the
/// Carpet Bomb, A-10 strikes and Spectre Gunship, and every AIOpponent build
/// facility falls, so END_Start_USA wins and GC_Stealth starts.
#[test]
fn gc_tank_walkthrough_reaches_victory() {
    gc_airf_walkthrough(
        "maps/GC_TankGeneral/GC_TankGeneral.map",
        |w| gc_airf_command(w, &["AIOpponent"], &GC_AIRF),
        "maps/GC_Stealth/GC_Stealth.map",
    );
}

/// Source-derived walkthrough of the Air Force General's fifth challenge
/// (CHALLENGE_0 Mission05, GC_Stealth, Easy): the base is laid out mirrored about
/// the Command Center in the map's east, and both GLA sides (AIOpponent and
/// AIOpponent2) lose every build facility, so END_Start_USA wins and
/// GC_LaserGeneral starts.
#[test]
fn gc_stealth_walkthrough_reaches_victory() {
    gc_airf_walkthrough(
        "maps/GC_Stealth/GC_Stealth.map",
        |w| gc_airf_command(w, &["AIOpponent", "AIOpponent2"], &GC_AIRF),
        "maps/GC_LaserGeneral/GC_LaserGeneral.map",
    );
}

/// Source-derived walkthrough of the Superweapon General's second challenge
/// (ChallengeMode.ini GeneralPersona3, Campaign.ini CHALLENGE_3 Mission02,
/// GC_AirGeneral, Easy): the Air Force General's plan built from the SupW_
/// templates destroys every AirGen_Grainger build facility, so END_Start_USA wins
/// and GC_ChemGeneral starts.
#[test]
fn gc_air_walkthrough_reaches_victory() {
    gc_walkthrough(
        "FactionAmericaSuperWeaponGeneral",
        "maps/GC_AirGeneral/GC_AirGeneral.map",
        |w| gc_airf_command(w, &["AirGen_Grainger"], &GC_SUPW),
        Some("maps/GC_ChemGeneral/GC_ChemGeneral.map"),
    );
}

/// Source-derived walkthrough of the Superweapon General's last challenge
/// (CHALLENGE_3 Mission07, GC_ChinaBoss, Easy): the base keeps the way to its
/// plateau's only bridge clear, buys Paladins, and its strikes take every Boss
/// airfield, barracks, war factory, command center and dozer, so "Boss is
/// defeated" sets GAME IS OVER and "Win (USA)" ends the campaign in victory.
#[test]
fn gc_boss_walkthrough_reaches_victory() {
    gc_walkthrough(
        "FactionAmericaSuperWeaponGeneral",
        "maps/GC_ChinaBoss/GC_ChinaBoss.map",
        |w| gc_airf_command(w, &["PlyrBossGeneral"], &GC_SUPW_BOSS),
        None,
    );
}

/// Source-derived walkthrough of the Superweapon General's fourth challenge
/// (CHALLENGE_3 Mission04, GC_LaserGeneral, Easy): its strikes take the Laser
/// General's dozers and Command Center first, so nothing it loses comes back, and
/// then every build facility, so END_Start_USA's PLAYER_ALL_BUILDFACILITIES_DESTROYED
/// wins and GC_Stealth starts.
#[test]
fn gc_laser_walkthrough_reaches_victory() {
    gc_walkthrough(
        "FactionAmericaSuperWeaponGeneral",
        "maps/GC_LaserGeneral/GC_LaserGeneral.map",
        |w| gc_airf_command(w, &["PlyrAmericaLaserGeneral"], &GC_SUPW_LASER),
        Some("maps/GC_Stealth/GC_Stealth.map"),
    );
}
