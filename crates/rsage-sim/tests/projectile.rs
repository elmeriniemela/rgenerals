//! Source-derived projectile arithmetic: Bezier curves, the turret launch transform and
//! DumbProjectileBehavior's flight, against the extracted original routines.
use rsage_sim::bezier::Segment;
use rsage_sim::matrix::Matrix;
use rsage_sim::partition::{Partition, Shape};
use rsage_sim::projectile::{self, Data, Flight, LaunchSpec, Update, Weapon};
use serde_json::Value;

fn vectors() -> Value {
    serde_json::from_str(include_str!("../../../tools/projectile_vectors.json")).unwrap()
}
fn f(v: &Value) -> f32 {
    v.as_f64().unwrap() as f32
}
fn p3(v: &Value) -> [f32; 3] {
    [f(&v[0]), f(&v[1]), f(&v[2])]
}
fn bits(v: [f32; 3]) -> Vec<u64> {
    v.iter().map(|x| u64::from(x.to_bits())).collect()
}
fn expected(v: &Value) -> Vec<u64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_u64().unwrap())
        .collect()
}
/// The oracle's synthetic ground (`groundHeight`), in the same float operations.
fn ground(x: f32, y: f32) -> f32 {
    40.0f32
        + 0.03f32 * x
        + 0.05f32 * y
        + 12.0f32 * (((x / 60.0f32) as i32 + (y / 45.0f32) as i32) % 3) as f32
}
fn partition(size: f32, extent: [f32; 4]) -> Partition {
    let mut partition =
        Partition::new([extent[0], extent[1]], [extent[2], extent[3]], size).unwrap();
    partition.cache_terrain(ground);
    partition
}
fn shape(v: &Value) -> (Shape, f32, f32, f32) {
    let kind = match v[0].as_i64().unwrap() {
        0 => Shape::Sphere,
        1 => Shape::Cylinder,
        _ => Shape::Box,
    };
    // GeometryInfo::set normalizes the radii and height of spheres and cylinders.
    let (height, major, minor) = (f(&v[2]), f(&v[3]), f(&v[4]));
    match kind {
        Shape::Sphere => (kind, major, major, major),
        Shape::Cylinder => (kind, major, major, height),
        Shape::Box => (kind, major, minor, height),
    }
}
fn bounds_of(v: &Value) -> projectile::Bounds {
    let (kind, major, minor, height) = shape(v);
    projectile::bounds(kind, major, minor, height)
}
fn matrix(v: &Value) -> Matrix {
    let mut m = [[0.0; 4]; 3];
    for (r, row) in m.iter_mut().enumerate() {
        for (c, x) in row.iter_mut().enumerate() {
            *x = f(&v[r][c]);
        }
    }
    Matrix(m)
}

#[test]
fn bezier_curves_match_the_extracted_original_bit_for_bit() {
    let mut checked = 0;
    for case in vectors()["cases"].as_array().unwrap() {
        let (i, e) = (&case["inputs"], &case["expected"]);
        if i["kind"] != "bezier" {
            continue;
        }
        let points = i["points"].as_array().unwrap();
        let curve = Segment([
            p3(&points[0]),
            p3(&points[1]),
            p3(&points[2]),
            p3(&points[3]),
        ]);
        let steps = i["steps"].as_i64().unwrap() as i32;
        let got = curve.points(steps);
        let want = e["points"].as_array().unwrap();
        assert_eq!(got.len(), want.len());
        for (g, w) in got.iter().zip(want) {
            assert_eq!(bits(*g), expected(w));
        }
        assert_eq!(
            u64::from(curve.approximate_length(f(&i["tolerance"])).to_bits()),
            e["length"].as_u64().unwrap()
        );
        assert_eq!(bits(curve.evaluate(f(&i["t"]))), expected(&e["at"]));
        checked += 1;
    }
    assert_eq!(checked, 24);
}

#[test]
fn launch_transforms_match_the_extracted_original() {
    let mut checked = 0;
    for case in vectors()["cases"].as_array().unwrap() {
        let (i, e) = (&case["inputs"], &case["expected"]);
        if i["kind"] != "launch" {
            continue;
        }
        let spec = LaunchSpec {
            bone: matrix(&i["bone"]),
            turret_position: p3(&i["turret"]),
            pitch_position: p3(&i["pitch_bone"]),
            art_angle: f(&i["art_angle"]),
            art_pitch: f(&i["art_pitch"]),
        };
        let world = projectile::launch_transform(
            &matrix(&i["object"]),
            &spec,
            f(&i["turret_angle"]),
            f(&i["turret_pitch"]),
        );
        // Portable trig differs from the recording host's `sinf`/`cosf` by an ULP.
        let close = world
            .0
            .iter()
            .flatten()
            .zip(expected(&e["world"]))
            .all(|(&a, b)| {
                let b = f32::from_bits(b as u32);
                (a - b).abs() <= 1e-4 * b.abs().max(1.0)
            });
        assert!(close, "case {checked}: {world:?}");
        checked += 1;
    }
    assert_eq!(checked, 24);
}

#[test]
fn dumb_projectile_flights_match_the_extracted_original_bit_for_bit() {
    let mut checked = 0;
    for case in vectors()["cases"].as_array().unwrap() {
        let (i, e) = (&case["inputs"], &case["expected"]);
        if i["kind"] != "flight" {
            continue;
        }
        let d = &i["data"];
        let data = Data {
            max_lifespan: d["max_lifespan"].as_u64().unwrap() as u32,
            detonate_calls_kill: false,
            orient_to_flight_path: d["orient"].as_bool().unwrap(),
            first_height: f(&d["first_height"]),
            second_height: f(&d["second_height"]),
            first_percent_indent: f(&d["first_indent"]),
            second_percent_indent: f(&d["second_indent"]),
            adjust_per_frame: f(&d["adjust"]),
            garrison_hit_kill: None,
        };
        let weapon = Weapon {
            template: "shell".into(),
            speed: f(&i["speed"]),
            scatter: 0.0,
            scatter_infantry: 0.0,
            primary_radius: 0.0,
            secondary_radius: 0.0,
            secondary_damage: 0.0,
            collide_mask: 0,
            affects: 0,
            pitch: None,
            detonation_ocl: None,
        };
        let frame0 = i["frame0"].as_u64().unwrap() as u32;
        let grid = partition(40.0, [0.0, 0.0, 1000.0, 1000.0]);
        let terrain = |a: [f32; 3], b: [f32; 3]| {
            grid.terrain_extremes_along_line([a[0], a[1]], [b[0], b[1]])
                .map(|e| e[1])
        };
        let victim = i["victim"].as_bool().unwrap().then_some(7);
        let launched = Flight::launch(
            &data,
            &weapon,
            1,
            victim,
            frame0 + data.max_lifespan,
            p3(&i["start"]),
            p3(&i["end"]),
            terrain,
        );
        assert_eq!(
            launched.is_some(),
            e["ok"].as_u64().unwrap() == 1,
            "case {checked}"
        );
        let Some(mut flight) = launched else {
            checked += 1;
            continue;
        };
        assert_eq!(i64::from(flight.segments), e["segments"].as_i64().unwrap());
        let path = e["path"].as_array().unwrap();
        assert_eq!(flight.path.len(), path.len());
        for (g, w) in flight.path.iter().zip(path) {
            assert_eq!(bits(*g), expected(w), "case {checked} path");
        }
        let z_delta = f(&i["z_delta"]);
        let mut position = [0.0f32; 3];
        let mut yaw = 0.0f32;
        let mut detonated = false;
        for (u, want) in e["updates"].as_array().unwrap().iter().enumerate() {
            let target = p3(&i["victim_positions"][u]);
            // The harness stores the base position and adds the geometry delta back.
            let center = [target[0], target[1], (target[2] - z_delta) + z_delta];
            let update = flight.update(frame0 + u as u32 + 1, &data, Some(center), terrain);
            let mut first = false;
            match update {
                Update::Detonate => {
                    first = !detonated;
                    detonated = true;
                }
                Update::Move { position: p, angle } => {
                    position = p;
                    if let Some(a) = angle {
                        yaw = a;
                    }
                }
            }
            assert_eq!(
                u64::from(first),
                want["detonated"].as_u64().unwrap(),
                "case {checked} update {u}"
            );
            assert_eq!(
                i64::from(flight.step),
                want["step"].as_i64().unwrap(),
                "case {checked} update {u}"
            );
            assert_eq!(
                bits(flight.end),
                expected(&want["end"]),
                "case {checked} update {u} end"
            );
            if !detonated {
                assert_eq!(
                    bits(position),
                    expected(&want["position"]),
                    "case {checked} update {u}"
                );
                assert_eq!(
                    u64::from(yaw.to_bits()),
                    want["yaw"].as_u64().unwrap(),
                    "case {checked} update {u} yaw"
                );
            }
        }
        checked += 1;
    }
    assert_eq!(checked, 48);
}

#[test]
fn geometry_bounds_distances_and_pitches_match_the_extracted_original() {
    let (mut geometry, mut distance, mut pitch) = (0, 0, 0);
    for case in vectors()["cases"].as_array().unwrap() {
        let (i, e) = (&case["inputs"], &case["expected"]);
        match i["kind"].as_str().unwrap() {
            "geometry" => {
                let b = bounds_of(&i["shape"]);
                assert_eq!(
                    [b.sphere, b.center, b.above, b.below]
                        .map(f32::to_bits)
                        .map(u64::from),
                    [&e["sphere"], &e["center"], &e["above"], &e["below"]]
                        .map(|v| v.as_u64().unwrap())
                );
                geometry += 1;
            }
            "distance" => {
                let b = bounds_of(&i["shape"]);
                let squared =
                    projectile::point_distance_squared(p3(&i["at"]), p3(&i["object"]), &b);
                let range = f(&i["range"]);
                assert_eq!(squared < range * range, e["inside"].as_u64().unwrap() == 1);
                assert_eq!(
                    u64::from(squared.to_bits()),
                    e["distance"].as_u64().unwrap()
                );
                distance += 1;
            }
            "pitch" => {
                let (a, b) = (bounds_of(&i["a_shape"]), bounds_of(&i["b_shape"]));
                let (lo, hi) = projectile::calc_pitches(p3(&i["a"]), &a, p3(&i["b"]), &b);
                assert_eq!(u64::from(lo.to_bits()), e["min"].as_u64().unwrap());
                assert_eq!(u64::from(hi.to_bits()), e["max"].as_u64().unwrap());
                let limits = [f(&i["limits"][0]), f(&i["limits"][1])];
                assert_eq!(
                    projectile::within_target_pitch(p3(&i["a"]), &a, p3(&i["b"]), &b, limits),
                    e["within"].as_u64().unwrap() == 1
                );
                pitch += 1;
            }
            _ => {}
        }
    }
    assert_eq!((geometry, distance, pitch), (6, 48, 48));
}

#[test]
fn cached_terrain_extremes_match_the_extracted_original() {
    let mut checked = 0;
    for case in vectors()["cases"].as_array().unwrap() {
        let (i, e) = (&case["inputs"], &case["expected"]);
        if i["kind"] != "terrain" {
            continue;
        }
        let extent = [0, 1, 2, 3].map(|k| f(&i["extent"][k]));
        let grid = partition(f(&i["size"]), extent);
        let line = [0, 1, 2, 3].map(|k| f(&i["line"][k]));
        let got = grid.terrain_extremes_along_line([line[0], line[1]], [line[2], line[3]]);
        assert_eq!(
            got.is_some(),
            e["valid"].as_u64().unwrap() == 1,
            "case {checked}"
        );
        if let Some([lo, hi]) = got {
            assert_eq!(
                u64::from(lo.to_bits()),
                e["lo"].as_u64().unwrap(),
                "case {checked}"
            );
            assert_eq!(
                u64::from(hi.to_bits()),
                e["hi"].as_u64().unwrap(),
                "case {checked}"
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 24);
}

fn collider(shape_value: &Value, position: &Value, angle: &Value) -> projectile::Collider {
    let (shape, major, minor, height) = shape(shape_value);
    projectile::Collider {
        position: p3(position),
        shape,
        major,
        minor,
        bounds: projectile::bounds(shape, major, minor, height),
        angle: f(angle),
    }
}

#[test]
fn collisions_match_the_extracted_narrow_phase() {
    let (mut checked, mut hits) = (0, 0);
    for case in vectors()["cases"].as_array().unwrap() {
        let (i, e) = (&case["inputs"], &case["expected"]);
        if i["kind"] != "collide" {
            continue;
        }
        let a = collider(&i["a_shape"], &i["a"], &i["angles"][0]);
        let b = collider(&i["b_shape"], &i["b"], &i["angles"][1]);
        let hit = projectile::collides(&a, &b).expect("every shape pair is ported");
        assert_eq!(hit, e["hit"].as_u64().unwrap() == 1, "case {checked}");
        hits += usize::from(hit);
        checked += 1;
    }
    assert_eq!((checked, hits), (480, 150));
}

#[test]
fn collision_masks_follow_should_projectile_collide_with() {
    use projectile::{COLLIDE_STRUCTURES, COLLIDE_WALLS, Other, should_collide};
    let mask = COLLIDE_STRUCTURES | COLLIDE_WALLS;
    let enemy_structure = Other {
        enemy: true,
        structure: true,
        ..Default::default()
    };
    assert!(should_collide(mask, &enemy_structure));
    // "Structures" excludes the shell controller's own; walls always count.
    let own = Other {
        ally: true,
        structure: true,
        controlled_by_shell_player: true,
        ..Default::default()
    };
    assert!(!should_collide(mask, &own));
    assert!(should_collide(mask, &Other { wall: true, ..own }));
    // Units never stop a structures/walls shell.
    assert!(!should_collide(
        mask,
        &Other {
            enemy: true,
            ..Default::default()
        }
    ));
}
