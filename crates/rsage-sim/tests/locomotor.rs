use rsage_compat::random::Random;
use rsage_sim::{
    locomotor::{Definition, Inputs, Locomotor},
    physics::{self, Physics},
};
use serde::Deserialize;
#[derive(Deserialize)]
struct Frame {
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
    })
    .unwrap()
}
#[test]
fn whole_original_legs_controller_and_physics_match_every_float_bit() {
    let vectors: Vectors = serde_json::from_str(include_str!(
        "../../../tools/reference/locomotor_vectors.json"
    ))
    .unwrap();
    for (i, c) in vectors.cases.into_iter().enumerate() {
        let mut rng = Random::new(c.seed);
        let mut d = definition(c.width);
        d.downhill_only = c.variant == 4;
        d.allow_airborne_motive = c.variant == 5;
        let mut loco = Locomotor::new(d, &mut rng).unwrap();
        assert_eq!(rng.state(), c.expected.rng, "constructor draws case {i}");
        let mut p = physics();
        let mut position = c.position;
        let mut angle = c.angle;
        for tick in 0..c.steps {
            let mut blocked = c.variant == 2 && tick > 20 && tick < 40;
            if c.variant == 2 && tick == 20 {
                p.apply_force([40.0, -80.0, 0.0], [angle.cos(), angle.sin()], tick)
                    .unwrap();
            }
            let goal = if c.variant == 2 && tick > 20 && tick < 40 {
                [-20.0, 140.0, 0.0]
            } else {
                c.goal
            };
            if c.variant == 3 && tick > 60 {
                loco.maintain(tick, &mut p);
            } else {
                let r = loco.step(
                    tick,
                    position,
                    angle,
                    &mut p,
                    0.0,
                    Inputs {
                        goal,
                        path_distance: c.path_distance,
                        desired_speed: c.desired_speed,
                        damaged: c.variant == 1,
                        blocked,
                        stunned: c.variant == 8 && tick < 20,
                        no_slow_down: c.variant == 7,
                    },
                );
                position = r.position;
                angle = r.angle;
                blocked = r.blocked;
            }
            position = p
                .step(
                    tick,
                    position,
                    [angle.cos(), angle.sin()],
                    physics::Inputs {
                        braking: p.locomotor_braking(),
                        ..Default::default()
                    },
                    |_, _| 0.0,
                )
                .position;
            let s = loco.snapshot();
            let ps = p.snapshot();
            let e = &c.expected.frames[tick as usize];
            let bits: Vec<_> = position
                .into_iter()
                .chain([angle])
                .chain(ps.velocity)
                .chain(ps.previous_acceleration)
                .chain([s.angle_offset, s.offset_increment])
                .map(f32::to_bits)
                .collect();
            assert_eq!(bits, e.bits, "case {i} tick {tick}");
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
