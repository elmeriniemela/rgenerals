use rsage_sim::{pathfinding::*, route::*, terrain::Terrain};
use serde_json::Value;
use std::sync::Arc;

fn f(v: &Value) -> f32 {
    v.as_f64().unwrap() as f32
}
fn point(v: &Value) -> [f32; 3] {
    [f(&v[0]), f(&v[1]), f(&v[2])]
}

#[test]
fn original_zones_hierarchical_pass_and_find_path() {
    let vectors: Value =
        serde_json::from_str(include_str!("../../../tools/route_vectors.json")).unwrap();
    for (index, case) in vectors["cases"].as_array().unwrap().iter().enumerate() {
        let m = &case["inputs"]["map"];
        let terrain = Arc::new(
            Terrain::new(
                m["width"].as_u64().unwrap() as u32,
                m["height"].as_u64().unwrap() as u32,
                m["border"].as_u64().unwrap() as u32,
                serde_json::from_value(m["heights"].clone()).unwrap(),
                serde_json::from_value(m["cliff"].clone()).unwrap(),
                serde_json::from_value(m["boundaries"].clone()).unwrap(),
                m["active_boundary"].as_u64().unwrap() as usize,
            )
            .unwrap(),
        );
        let water = Water::new(serde_json::from_value(m["polygons"].clone()).unwrap()).unwrap();
        let grid = GroundGrid::new(terrain, water).unwrap();
        let mut finder = Pathfinder::new(&grid).unwrap();
        let e = &case["expected"];
        let zones = finder.zone_report();
        assert_eq!(
            zones.max_zone as u64,
            e["max_zone"].as_u64().unwrap(),
            "map {index} max zone"
        );
        for (i, (c, z)) in e["cells"]
            .as_array()
            .unwrap()
            .iter()
            .zip(&zones.cell_zones)
            .enumerate()
        {
            assert_eq!(
                c[0].as_u64().unwrap() as u8,
                grid.cells()[i],
                "map {index} cell {i} type"
            );
            assert_eq!(
                c[1].as_u64().unwrap() as u16,
                *z,
                "map {index} cell {i} zone"
            );
        }
        let expected_zones: Vec<[u16; 6]> = serde_json::from_value(e["zones"].clone()).unwrap();
        assert_eq!(
            zones.zones, expected_zones,
            "map {index} zone equivalencies"
        );
        for (b, (expected, actual)) in e["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .zip(&zones.blocks)
            .enumerate()
        {
            let expected = expected.as_array().unwrap();
            assert_eq!(
                expected[0].as_u64().unwrap() as u16,
                actual.0,
                "map {index} block {b} first"
            );
            assert_eq!(
                expected[1].as_u64().unwrap() as u16,
                actual.1,
                "map {index} block {b} count"
            );
            let tables: Vec<[u16; 4]> = expected[2..]
                .iter()
                .map(|v| serde_json::from_value(v.clone()).unwrap())
                .collect();
            assert_eq!(tables, actual.2, "map {index} block {b} tables");
        }
        assert_eq!(zones.blocks.len(), e["blocks"].as_array().unwrap().len());
        for (q, (input, expected)) in case["inputs"]["queries"]
            .as_array()
            .unwrap()
            .iter()
            .zip(e["queries"].as_array().unwrap())
            .enumerate()
        {
            let o = &input["object"];
            let mover = Mover {
                id: o["id"].as_u64().unwrap() as u32,
                infantry: o["kinds"].as_u64().unwrap() & 1 != 0,
                vehicle: o["kinds"].as_u64().unwrap() & 4 != 0,
                dozer: false,
                harvester: false,
                no_collide: false,
                ignored_obstacle: 0,
                can_path_through_units: false,
                airborne: false,
                aircraft: false,
                adjusts_aircraft_destination: false,
                bounding_radius: f(&o["radius"]),
                crusher: o["crusher"].as_i64().unwrap() > 0,
                human: o["human"].as_bool().unwrap(),
                surfaces: input["surfaces"].as_u64().unwrap() as u32,
                downhill_only: input["downhill"].as_bool().unwrap(),
            };
            let (from, to) = (point(&input["from"]), point(&input["to"]));
            let label = format!("map {index} query {q} {mover:?} {from:?}->{to:?}");
            assert_eq!(
                finder.quick_does_path_exist(mover.surfaces, from, to),
                expected["exists"].as_u64().unwrap() != 0,
                "{label} exists"
            );
            let path = if input["search"].as_u64() == Some(1) {
                finder.find_ground_path(from, to, 6)
            } else if input["search"].as_u64() == Some(2) {
                finder.find_closest_path(&mover, &NoUnits, from, &mut to.clone(), 0.2)
            } else {
                finder.find_path(&mover, &NoUnits, from, to)
            };
            let passable: Vec<bool> = expected["passable"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64() == Some(1))
                .collect();
            assert_eq!(
                finder.passable_blocks(),
                passable,
                "{label} passable blocks"
            );
            assert_eq!(
                finder.free_cell_infos() as u64,
                expected["free"].as_u64().unwrap(),
                "{label} free infos"
            );
            assert_eq!(
                finder.cumulative_cells() as i64,
                expected["cumulative"].as_i64().unwrap(),
                "{label} cells"
            );
            let ep = &expected["path"];
            let Some(path) = path else {
                assert!(ep.is_null(), "{label}: expected a path");
                continue;
            };
            assert!(!ep.is_null(), "{label}: unexpected path {path:?}");
            assert_eq!(
                path.optimized,
                ep["optimized"].as_u64() == Some(1),
                "{label} optimized"
            );
            assert_eq!(
                path.blocked_by_ally,
                ep["blocked"].as_u64() == Some(1),
                "{label} blocked"
            );
            let nodes = ep["nodes"].as_array().unwrap();
            assert_eq!(path.nodes.len(), nodes.len(), "{label} node count {path:?}");
            for (n, (actual, e)) in path.nodes.iter().zip(nodes).enumerate() {
                let bits = |i: usize| e[i].as_u64().unwrap() as u32;
                let next = e[5].as_i64().unwrap();
                assert_eq!(
                    [
                        actual.pos[0].to_bits(),
                        actual.pos[1].to_bits(),
                        actual.pos[2].to_bits()
                    ],
                    [bits(0), bits(1), bits(2)],
                    "{label} node {n} position {path:?}"
                );
                assert_eq!(
                    actual.layer as u64,
                    e[3].as_u64().unwrap(),
                    "{label} node {n} layer"
                );
                assert_eq!(
                    actual.can_optimize as u64,
                    e[4].as_u64().unwrap(),
                    "{label} node {n} can optimize"
                );
                assert_eq!(
                    actual.next_optimized.map_or(-1, |v| v as i64),
                    next,
                    "{label} node {n} next optimized {path:?}"
                );
                assert_eq!(
                    [
                        actual.next_optimized_dist.to_bits(),
                        actual.next_optimized_dir[0].to_bits(),
                        actual.next_optimized_dir[1].to_bits()
                    ],
                    [bits(6), bits(7), bits(8)],
                    "{label} node {n} optimized segment"
                );
            }
        }
    }
}

struct Registry(Vec<(u32, i64, u64)>); // id, team, kinds
impl Units for Registry {
    fn exists(&self, id: u32) -> bool {
        self.0.iter().any(|o| o.0 == id)
    }
    fn allies(&self, a: u32, b: u32) -> bool {
        let team = |id| self.0.iter().find(|o| o.0 == id).map(|o| o.1);
        team(a) == team(b)
    }
    fn infantry(&self, id: u32) -> bool {
        self.0.iter().any(|o| o.0 == id && o.2 & 1 != 0)
    }
    fn has_ai(&self, id: u32) -> bool {
        self.exists(id)
    }
    fn can_crush_or_squish(&self, a: u32, b: u32) -> bool {
        // Every scripted object has crusher level 0.
        let _ = (a, b);
        false
    }
    fn idle(&self, id: u32) -> bool {
        self.exists(id)
    }
}

fn bits3(v: [f32; 3]) -> Value {
    serde_json::json!([v[0].to_bits(), v[1].to_bits(), v[2].to_bits()])
}

#[test]
fn original_occupancy_adjustment_cost_and_point_on_path() {
    let vectors: Value =
        serde_json::from_str(include_str!("../../../tools/route_vectors.json")).unwrap();
    for (index, case) in vectors["cases"].as_array().unwrap().iter().enumerate() {
        let m = &case["inputs"]["map"];
        let terrain = Arc::new(
            Terrain::new(
                m["width"].as_u64().unwrap() as u32,
                m["height"].as_u64().unwrap() as u32,
                m["border"].as_u64().unwrap() as u32,
                serde_json::from_value(m["heights"].clone()).unwrap(),
                serde_json::from_value(m["cliff"].clone()).unwrap(),
                serde_json::from_value(m["boundaries"].clone()).unwrap(),
                m["active_boundary"].as_u64().unwrap() as usize,
            )
            .unwrap(),
        );
        let water = Water::new(serde_json::from_value(m["polygons"].clone()).unwrap()).unwrap();
        let grid = GroundGrid::new(terrain, water).unwrap();
        let mut finder = Pathfinder::new(&grid).unwrap();
        let objects = case["inputs"]["objects"].as_array().unwrap();
        let movers: Vec<Mover> = objects
            .iter()
            .map(|o| Mover {
                id: o["id"].as_u64().unwrap() as u32,
                bounding_radius: f(&o["radius"]),
                crusher: o["crusher"].as_i64().unwrap() > 0,
                human: o["human"].as_bool().unwrap(),
                infantry: o["kinds"].as_u64().unwrap() & 1 != 0,
                vehicle: o["kinds"].as_u64().unwrap() & 4 != 0,
                dozer: false,
                harvester: false,
                no_collide: false,
                surfaces: o["surfaces"].as_u64().unwrap() as u32,
                downhill_only: false,
                ignored_obstacle: 0,
                can_path_through_units: false,
                airborne: false,
                aircraft: false,
                adjusts_aircraft_destination: false,
            })
            .collect();
        let units = Registry(
            objects
                .iter()
                .map(|o| {
                    (
                        o["id"].as_u64().unwrap() as u32,
                        o["team"].as_i64().unwrap(),
                        o["kinds"].as_u64().unwrap(),
                    )
                })
                .collect(),
        );
        let mut positions = vec![[0.0f32; 3]; movers.len()];
        for (q, (op, expected)) in case["inputs"]["ops"]
            .as_array()
            .unwrap()
            .iter()
            .zip(case["expected"]["ops"].as_array().unwrap())
            .enumerate()
        {
            let op = op.as_array().unwrap();
            let k = op[1].as_u64().unwrap() as usize;
            let mover = &movers[k];
            let p = |i: usize| [f(&op[i]), f(&op[i + 1]), 0.0];
            let label = format!("map {index} op {q} {op:?}");
            let result = match op[0].as_str().unwrap() {
                "pos" => {
                    positions[k] = p(2);
                    finder.update_pos(mover, positions[k]);
                    Value::Null
                }
                "goal" => {
                    finder.update_goal(mover, p(2), LAYER_GROUND);
                    Value::Null
                }
                "rmgoal" => {
                    finder.remove_goal(mover);
                    Value::Null
                }
                "rmpos" => {
                    finder.remove_pos(mover);
                    Value::Null
                }
                "adjust" => {
                    let mut dest = p(2);
                    let group = (op[4].as_u64().unwrap() != 0).then(|| p(5));
                    let ok =
                        finder.adjust_destination(mover, &units, positions[k], &mut dest, group);
                    serde_json::json!([ok as u64, bits3(dest)])
                }
                "possible" => {
                    let mut dest = p(2);
                    let ok = finder.adjust_to_possible_destination(
                        mover,
                        &units,
                        positions[k],
                        &mut dest,
                    );
                    serde_json::json!([ok as u64, bits3(dest)])
                }
                "snap" => bits3(finder.snap_closest_goal_position(mover, &units, p(2))),
                "snappos" => bits3(finder.snap_position(mover, p(2))),
                "goalpos" => {
                    let g = finder.goal_position(mover);
                    serde_json::json!([g.is_some() as u64, bits3(g.unwrap_or([0.0; 3]))])
                }
                "cost" => serde_json::json!(finder.path_cost(mover, &units, p(2), p(4))),
                "line" => serde_json::json!(finder.is_line_passable(
                    mover,
                    &units,
                    p(2),
                    p(4),
                    op[6].as_u64().unwrap() != 0,
                    op[7].as_u64().unwrap() != 0
                ) as u64),
                "find" | "closest" => {
                    let mut to = p(2);
                    let path = if op[0] == "closest" {
                        finder.find_closest_path(mover, &units, positions[k], &mut to, 0.2)
                    } else {
                        finder.find_path(mover, &units, positions[k], to)
                    };
                    match path {
                        None => Value::Null,
                        Some(mut path) => {
                            let n = op[4].as_u64().unwrap() as usize;
                            let points: Vec<Value> = (0..n)
                                .map(|i| {
                                    let probe = p(5 + 2 * i);
                                    let r = finder
                                        .compute_point_on_path(&mut path, mover, &units, probe);
                                    serde_json::json!([
                                        r.dist_along_path.to_bits(),
                                        bits3(r.pos_on_path),
                                        r.layer
                                    ])
                                })
                                .collect();
                            serde_json::json!({
                                "nodes": path.nodes.iter().map(|n| bits3(n.pos)).collect::<Vec<_>>(),
                                "blocked": path.blocked_by_ally as u64,
                                "points": points,
                            })
                        }
                    }
                }
                "struct" => {
                    let o = &objects[k];
                    let kinds = o["kinds"].as_u64().unwrap();
                    let fp = Footprint {
                        id: mover.id,
                        position: [f(&op[3]), f(&op[4]), 0.0],
                        angle: f(&op[5]),
                        shape: match o.get("geom").and_then(Value::as_u64).unwrap_or(1) {
                            0 => Shape::Sphere,
                            1 => Shape::Cylinder,
                            _ => Shape::Box,
                        },
                        major: f(&o["radius"]),
                        minor: o.get("minor").map_or(0.0, f),
                        small: o.get("small").and_then(Value::as_bool).unwrap_or(false),
                        structure: kinds & 16 != 0,
                        mobile: kinds & 16 == 0,
                        height_above_terrain: 0.0,
                        blast_crater: false,
                        mine: false,
                        projectile: false,
                        bridge_tower: false,
                        fence_width: 0.0,
                        walk_on_top_of_wall: false,
                        rubble: false,
                        transparent: kinds & 32 != 0,
                    };
                    positions[k] = [f(&op[3]), f(&op[4]), 0.0];
                    let insert = op[2].as_u64().unwrap() != 0;
                    finder
                        .classify_object_footprint(&fp, insert, op[6].as_u64().unwrap() as u32)
                        .unwrap();
                    Value::Null
                }
                "zones" => serde_json::json!(
                    finder
                        .recalculate_zones_if_needed(op[2].as_u64().unwrap() as u32)
                        .unwrap() as u64
                ),
                "attack" => {
                    let v = op[2].as_i64().unwrap();
                    let effective = |r: f32| (r - 2.5).max(0.0);
                    let victim = (v >= 0).then(|| {
                        let o = &objects[v as usize];
                        Victim {
                            id: o["id"].as_u64().unwrap() as u32,
                            position: positions[v as usize],
                            bounding_radius: f(&o["radius"]),
                            // The oracle's cylinder stub: center at half height.
                            center_offset: o.get("height").map_or(12.0, f) * 0.5,
                        }
                    });
                    let mut victim_pos = victim.map_or(p(3), |v| v.position);
                    victim_pos[2] = grid
                        .terrain()
                        .sample(victim_pos[0], victim_pos[1])
                        .unwrap()
                        .height;
                    let me = &objects[k];
                    let q = AttackQuery {
                        shooter: mover.id,
                        attack_range: effective(f(&op[5])),
                        minimum_range: effective(f(&op[6])),
                        shooter_radius: f(&me["radius"]),
                        shooter_height: me.get("height").map_or(12.0, f),
                        line_of_sight: me["kinds"].as_u64().unwrap() & 8 != 0,
                        victim,
                        victim_pos,
                        container: 0,
                    };
                    let blocked = finder.attack_view_blocked(&q, positions[k]);
                    let path = finder.find_attack_path(mover, &units, positions[k], &q);
                    serde_json::json!({
                        "blocked": blocked as u64,
                        "within": q.goal_within_range(positions[k]) as u64,
                        "distance": q.attack_distance().to_bits(),
                        "path": path.map(|p| p.nodes.iter().map(|n| bits3(n.pos)).collect::<Vec<_>>()),
                    })
                }
                other => panic!("unknown op {other}"),
            };
            assert_eq!(result, expected["result"], "{label} result");
            if matches!(op[0].as_str().unwrap(), "struct" | "zones") {
                let obstacles: Vec<Value> = finder
                    .obstacles()
                    .iter()
                    .map(|(c, id, state)| serde_json::json!([c[0], c[1], id, state]))
                    .collect();
                assert_eq!(
                    Value::from(obstacles),
                    expected["obstacles"],
                    "{label} obstacles"
                );
                let mut h = 2166136261u32;
                for z in finder.zone_report().cell_zones {
                    h ^= u32::from(z);
                    h = h.wrapping_mul(16777619);
                }
                assert_eq!(
                    u64::from(h),
                    expected["zone_hash"].as_u64().unwrap(),
                    "{label} zones"
                );
                assert_eq!(
                    u64::from(finder.next_zone_calculation()),
                    expected["next_zones"].as_u64().unwrap(),
                    "{label} next zones"
                );
            }
            let occupancy: Vec<Value> = finder
                .occupancy()
                .iter()
                .map(|o| {
                    serde_json::json!([o.cell[0], o.cell[1], o.flags, o.goal_unit, o.pos_unit])
                })
                .collect();
            assert_eq!(
                Value::from(occupancy),
                expected["occupancy"],
                "{label} occupancy"
            );
            assert_eq!(
                finder.free_cell_infos() as u64,
                expected["free"].as_u64().unwrap(),
                "{label} free"
            );
            assert_eq!(
                finder.uninitialized_reads() as u64,
                expected["uninit"].as_u64().unwrap(),
                "{label} uninit"
            );
            assert_eq!(
                finder.lists_dangling() as u64,
                expected["dangling"].as_u64().unwrap(),
                "{label} lists"
            );
        }
    }
}

/// Source-derived aircraft goal ownership: a flying drone may hover over a ground
/// unit, but two flying units reserve different destinations. Moving/removal frees
/// the previous aircraft cells without touching the ground unit's goal.
#[test]
fn aircraft_destinations_reserve_separately_from_ground_units() {
    let terrain =
        Arc::new(Terrain::new(32, 32, 0, vec![0; 1024], vec![0; 128], vec![[31, 31]], 0).unwrap());
    let grid = GroundGrid::new(terrain, Water::new(vec![]).unwrap()).unwrap();
    let mut finder = Pathfinder::new(&grid).unwrap();
    let ground = Mover {
        id: 1,
        bounding_radius: 7.0,
        crusher: false,
        human: true,
        infantry: true,
        vehicle: false,
        dozer: false,
        harvester: false,
        no_collide: false,
        surfaces: LOCOMOTORSURFACE_GROUND | LOCOMOTORSURFACE_RUBBLE,
        downhill_only: false,
        ignored_obstacle: 0,
        can_path_through_units: false,
        airborne: false,
        aircraft: false,
        adjusts_aircraft_destination: false,
    };
    let air = Mover {
        id: 2,
        bounding_radius: 5.0,
        infantry: false,
        surfaces: LOCOMOTORSURFACE_AIR,
        airborne: true,
        adjusts_aircraft_destination: true,
        ..ground
    };
    let other = Mover { id: 3, ..air };
    let units = Registry(vec![(1, 1, 1), (2, 1, 0), (3, 1, 0)]);
    let start = [40.0, 40.0, 50.0];
    let mut goal = [80.0, 80.0, 50.0];
    finder.update_goal(&ground, goal, 0);
    let ground_before = finder.goal_position(&ground);
    assert!(finder.adjust_destination(&air, &units, start, &mut goal, None));
    assert_eq!(goal[..2], [85.0, 85.0]);
    finder.update_goal(&air, goal, 0);
    let mut blocked = goal;
    assert!(finder.adjust_destination(&other, &units, start, &mut blocked, None));
    assert_ne!(blocked[..2], goal[..2]);
    finder.update_goal(&air, [125.0, 125.0, 50.0], 0);
    let mut freed = goal;
    assert!(finder.adjust_destination(&other, &units, start, &mut freed, None));
    assert_eq!(freed[..2], goal[..2]);
    finder.remove_goal(&air);
    assert_eq!(finder.goal_position(&ground), ground_before);
}
