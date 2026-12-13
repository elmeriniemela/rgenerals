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

/// The mission's human player.
fn human(w: &World) -> u32 {
    w.core().local_player().unwrap()
}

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
fn site(w: &World, dozer: u32, unit: &str, near: [f32; 2]) -> [f32; 3] {
    for r in 0..12 {
        for k in 0..(8 * r).max(1) {
            let a = k as f32 * std::f32::consts::TAU / (8 * r).max(1) as f32;
            let p = [
                near[0] + 40.0 * r as f32 * rsage_compat::numeric::cos(a),
                near[1] + 40.0 * r as f32 * rsage_compat::numeric::sin(a),
                0.0,
            ];
            if w.core().placement_legal(dozer, unit, p, 0.0) {
                return p;
            }
        }
    }
    panic!("no site for {unit} near {near:?}");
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

/// The human's dozer builds `unit` at a legal site near `near`.
fn construct(w: &World, unit: &str, near: [f32; 2]) -> Vec<Message> {
    let Some(&dozer) = army(w, "DOZER").first() else {
        return vec![];
    };
    vec![
        select(&[dozer]),
        message(
            json!({"type": "dozer_construct", "unit": unit, "position": site(w, dozer, unit, near), "angle": 0.0}),
        ),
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
/// plant, supply center and war factory; once twenty Crusaders stand they destroy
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
                        json!({"type": "do_attack_move_to", "position": [2100.0, 2150.0, 11.0]}),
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
                    (20, 8),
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
        80_000,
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
        count(unit) < wanted(i) && needs.is_none_or(|n| built(w, n).is_some()) && money(w) >= cost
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
        m.push(select(&[burton]));
        m.push(message(json!({"type": "do_special_power_at_object", "power": "SpecialAbilityColonelBurtonTimedCharges", "target": target, "source": null})));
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

/// Each captured vehicle gets the nearest free infantryman sent into it
/// (canEnterObject's unmanned case makes him its driver).
fn crew_captured_vehicles(w: &World) -> Vec<Message> {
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
/// and tunnel (POW1 Base Cleared frees the prisoners); Pathfinders crew POW Camp 02's
/// unmanned captured tanks (Unman POW02 Vehicles), the squad clears the school, and
/// Burton then reaches the School Area once
/// PEnemy has left it (Spawn School Reinforcers), which opens the whole map
/// (SUB-Secret Lab Objective Inform); the squad then clears the GLA's final defenses until Burton, stealthed, reaches the End Game Mountain Area
/// (Burton Reaches Lab), whose ending dialog and avalanche cinematic reach VICTORY.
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
            name: "race to the lab",
            repeat: Some(300),
            ready: |w| flag(w, "BOOL-RescuedSchool"),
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

/// md_usa04's base by the supply piles, with a second war factory.
fn usa04_plan() -> Vec<(&'static str, Option<&'static str>, [f32; 2], u32)> {
    let mut plan = usa_plan([2050.0, 250.0], [1760.0, 250.0], [2150.0, 450.0]).to_vec();
    plan.push((
        "AmericaWarFactory",
        Some("AmericaSupplyCenter"),
        [2350.0, 350.0],
        2000,
    ));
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
/// a dozer builds a power plant, supply center and two war factories by the supply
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
                let mut m = command_base(w, army, BASE, &usa04_plan(), 1001, (30, 10));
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
    let core = w.core();
    let mut rangers: Vec<u32> = units_of(w, "AmericaInfantryRanger")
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
        m.push(message(json!({"type": "do_special_power_at_object", "power": "SpecialAbilityRangerCaptureBuilding", "target": target, "source": null})));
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
/// Rangers follow it; once the player sees no enemy within 350 of the structure, the Rangers
/// capture it.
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
    } else if !rangers.is_empty() && !army.is_empty() {
        m.push(select(&rangers));
        m.push(message(
            json!({"type": "do_attack_move_to", "position": center(w, &army)}),
        ));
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
                let army = strike_force(w)
                    .into_iter()
                    .filter(|&id| {
                        let core = w.core();
                        core.templates()[core.object(id).unwrap().template].name
                            != "AmericaInfantryRanger"
                    })
                    .collect();
                let mut m = command_base(
                    w,
                    army,
                    BASE,
                    &usa05_plan(),
                    enemy,
                    (usize::MAX, usize::MAX),
                );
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
                    >= 20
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
    let core = w.core();
    let from = cc.map_or([0.0; 3], |id| core.object(id).unwrap().position);
    let dock = core
        .objects()
        .filter(|o| core.templates()[o.template].name == "SupplyDock")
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
    for (k, (producer, unit, cost)) in [
        ("GLAArmsDealer", "GLATankScorpion", 600),
        ("GLABarracks", "GLAInfantryTunnelDefender", 300),
    ]
    .into_iter()
    .enumerate()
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
