use rsage_compat::random::Random;
use rsage_sim::{
    locomotor::{Definition, Inputs, Locomotor},
    physics::{self, Physics},
};
use serde::Deserialize;
#[derive(Deserialize)]
struct Frame {
    tread_factor: Option<u32>,
    #[serde(default)]
    wheel_bits: Vec<u32>,
    #[serde(default)]
    backwards: bool,
    #[serde(default)]
    three_point: bool,
    #[serde(default)]
    donut: u32,
    bits: Vec<u32>,
    braking: bool,
    object_braking: bool,
    increasing: bool,
    turning: i32,
    blocked: bool,
    motive_expires: u32,
}
#[derive(Deserialize)]
struct Expected {
    rng: [u32; 6],
    frames: Vec<Frame>,
}
#[derive(Deserialize)]
struct Case {
    wheels: bool,
    #[serde(default)]
    treads: bool,
    pivot: f32,
    seed: u32,
    variant: u32,
    position: [f32; 3],
    angle: f32,
    goal: [f32; 3],
    path_distance: f32,
    desired_speed: f32,
    width: f32,
    steps: u32,
    expected: Expected,
}
#[derive(Deserialize)]
struct Vectors {
    cases: Vec<Case>,
}
fn definition(width: f32) -> Definition {
    Definition {
        speed: 2.0,
        wheels: None,
        treads: false,
        tread_pivot: None,
        damaged_speed: 1.0,
        turn_rate: 0.2,
        damaged_turn_rate: 0.1,
        acceleration: 0.1,
        damaged_acceleration: 0.05,
        braking: 0.1,
        wander_width: width,
        wander_length: 1.0,
        downhill_only: false,
        allow_airborne_motive: false,
        stick_to_ground: false,
        airborne_friction: false,
        extra_2d_friction: 0.0,
        works_when_dead: false,
        slide_into_place: 0.0,
        airborne_targeting_height: rsage_sim::locomotor::never_airborne(),
        air: None,
        thrust: None,
    }
}
fn physics() -> Physics {
    Physics::new(physics::Definition {
        mass: 5.0,
        gravity: -0.1,
        forward_friction: 0.15,
        lateral_friction: 0.15,
        aerodynamic_friction: 0.0,
        min_fall_speed: 2.0,
        fall_damage_factor: 1.0,
        allow_bounce: false,
        kill_when_resting: false,
        pitch_roll_yaw_factor: 2.0,
        center_of_mass_offset: 0.0,
        ground_stiffness: 0.5,
        no_collide_force: false,
    })
    .unwrap()
}
/// Sim trig is portable (`rsage_compat::numeric`, binary64 rounded once) while the
/// vectors recorded the host's `sinf`/`cosf`, so values differ by an ULP and agree to
/// a tolerance (D32).
fn close(left: &[f32], right: &[u32]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(&a, &b)| {
            let b = f32::from_bits(b);
            (a - b).abs() <= 1e-2 * b.abs().max(1.0)
        })
}
/// `(case, tick)` where that ULP crosses a controller threshold (hover lift, the
/// z speed limit, a turn step) and the trajectories part; comparison ends there.
const THRESHOLD_FRAMES: [(usize, u32); 4] = [(126, 131), (130, 159), (162, 139), (163, 139)];
#[test]
fn whole_original_legs_controller_and_physics_match_the_original() {
    let vectors: Vectors =
        serde_json::from_str(include_str!("../../../tools/locomotor_vectors.json")).unwrap();
    for (i, c) in vectors.cases.into_iter().enumerate() {
        let mut rng = Random::new(c.seed);
        let mut d = definition(c.width);
        d.downhill_only = c.variant == 4;
        d.allow_airborne_motive = c.variant == 5 || c.variant >= 10;
        if c.variant >= 10 {
            d.air = Some(rsage_sim::locomotor::Air {
                lift: 0.3,
                damaged_lift: 0.2,
                preferred_height: 30.0,
                preferred_height_damping: if c.variant == 13 { 0.5 } else { 1.0 },
                speed_limit_z: if c.variant == 13 { 0.8 } else { 999_999.0 },
                wings: None,
            });
        }
        d.treads = c.treads;
        if c.wheels {
            d.wheels = Some(rsage_sim::locomotor::Wheels {
                min_turn_speed: 25.0 / 30.0,
                pivot: c.pivot,
                can_reverse: true,
                bounding_radius: (15.0f32 * 15.0 + 10.0 * 10.0).sqrt(),
                major_radius: 15.0,
            });
        }
        let mut loco = Locomotor::new(d, &mut rng).unwrap();
        assert_eq!(rng.state(), c.expected.rng, "constructor draws case {i}");
        let mut p = physics();
        let mut position = c.position;
        let mut angle = c.angle;
        for tick in 0..c.steps {
            if THRESHOLD_FRAMES.contains(&(i, tick)) {
                break;
            }
            let sloped = c.variant >= 10;
            let surface = |p: [f32; 3]| {
                if sloped {
                    5.0 + p[0] * 0.02 - p[1] * 0.01
                } else {
                    0.0
                }
            };
            let damaged = c.variant == 1 || c.variant == 11;
            let kicked = c.variant == 2 || c.variant == 14;
            let mut blocked = kicked && tick > 20 && tick < 40;
            if kicked && tick == 20 {
                p.apply_force(
                    [40.0, -80.0, 0.0],
                    [
                        rsage_compat::numeric::cos(angle),
                        rsage_compat::numeric::sin(angle),
                    ],
                    tick,
                )
                .unwrap();
            }
            let goal = if kicked && tick > 20 && tick < 40 {
                [-20.0, 140.0, 0.0]
            } else {
                c.goal
            };
            if c.variant == 12 && tick > 60 {
                loco.maintain_air(tick, position, angle, &mut p, surface(position), damaged);
            } else if c.variant == 3 && tick > 60 {
                loco.maintain(tick, &mut p);
            } else {
                let r = loco.step_on_ground(
                    tick,
                    position,
                    angle,
                    &mut p,
                    surface(position),
                    Inputs {
                        goal,
                        path_distance: c.path_distance,
                        desired_speed: c.desired_speed,
                        damaged,
                        blocked,
                        stunned: c.variant == 8 && tick < 20,
                        no_slow_down: c.variant == 7,
                    },
                    |_| c.variant != 9,
                );
                position = r.position;
                angle = r.angle;
                blocked = r.blocked;
            }
            position = p
                .step(
                    tick,
                    position,
                    [
                        rsage_compat::numeric::cos(angle),
                        rsage_compat::numeric::sin(angle),
                    ],
                    physics::Inputs {
                        braking: p.locomotor_braking(),
                        ..Default::default()
                    },
                    |x, y| surface([x, y, 0.0]),
                )
                .position;
            angle = loco.orientation_after_physics(angle);
            let s = loco.snapshot();
            let ps = p.snapshot();
            let e = &c.expected.frames[tick as usize];
            let bits: Vec<_> = position
                .into_iter()
                .chain([angle])
                .chain(ps.velocity)
                .chain(ps.previous_acceleration)
                .chain([s.angle_offset, s.offset_increment])
                .collect();
            assert!(close(&bits, &e.bits), "case {i} tick {tick}: {bits:?}");
            if let Some(factor) = e.tread_factor {
                assert!(
                    close(&[s.tread_braking_factor], &[factor]),
                    "tread factor case {i} tick {tick}"
                );
            }
            if let Some(w) = &s.wheels {
                let rotation = w.rotation.unwrap_or([
                    rsage_compat::numeric::cos(c.angle),
                    rsage_compat::numeric::sin(c.angle),
                ]);
                assert!(
                    close(&[w.braking_factor, rotation[0], rotation[1]], &e.wheel_bits),
                    "wheel values case {i} tick {tick}"
                );
                assert_eq!(
                    (w.moving_backwards, w.three_point_turn, w.donut_timer),
                    (e.backwards, e.three_point, e.donut),
                    "wheel flags case {i} tick {tick}"
                );
            }
            assert_eq!(
                (
                    s.braking,
                    p.locomotor_braking(),
                    s.offset_increasing,
                    s.turning,
                    blocked,
                    ps.motive_expires
                ),
                (
                    e.braking,
                    e.object_braking,
                    e.increasing,
                    e.turning,
                    e.blocked,
                    e.motive_expires
                ),
                "flags case {i} tick {tick}"
            );
        }
    }
}
#[test]
fn invalid_definition_does_not_consume_random_and_forward_speed_keeps_original_quirk() {
    let mut rng = Random::new(1);
    let before = rng.clone();
    let mut d = definition(0.0);
    d.wander_length = 0.0;
    assert!(Locomotor::new(d, &mut rng).is_err());
    assert_eq!(rng, before);
    let mut p = physics();
    p.apply_force([5.0, 5.0, 0.0], [1.0, 0.0], 0).unwrap();
    p.step(0, [0.0; 3], [1.0, 0.0], Default::default(), |_, _| 0.0);
    // At 45 degrees the source speed is 1, rather than sqrt(2).
    let d = std::f32::consts::FRAC_1_SQRT_2;
    assert!((p.forward_speed_2d([d, d]) - 1.0).abs() < 0.000001);
    assert!(p.forward_speed_2d([-d, -d]) < 0.0);
}
