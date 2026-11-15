use rsage_sim::physics::{Definition, Inputs, Physics};
use serde::Deserialize;
#[derive(Deserialize)]
struct Expected {
    bits: Vec<u32>,
    sleep: u32,
    landed: bool,
    motive_expires: u32,
    airborne: bool,
    kills: u32,
    bounce: bool,
    rotation: Vec<u32>,
    rates: Vec<u32>,
}
#[derive(Deserialize)]
struct Extra {
    track: u32,
    yaw: f32,
    roll: f32,
    pitch: f32,
    extra_friction: f32,
}
#[derive(Deserialize)]
struct Case {
    position: [f32; 3],
    angle: f32,
    definition: Definition,
    inputs: Inputs,
    plane: [f32; 3],
    force: [f32; 3],
    motive: bool,
    steps: u32,
    extra: Extra,
    expected: Vec<Expected>,
}
#[derive(Deserialize)]
struct Vectors {
    cases: Vec<Case>,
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
#[test]
fn whole_original_force_friction_translation_and_sleep_match_the_original() {
    let vectors: Vectors =
        serde_json::from_str(include_str!("../../../tools/physics_vectors.json")).unwrap();
    for (i, c) in vectors.cases.into_iter().enumerate() {
        let mut physics = Physics::new(c.definition).unwrap();
        physics.set_extra_friction(c.extra.extra_friction);
        physics.set_rates(c.extra.yaw, c.extra.roll, c.extra.pitch);
        let mut position = c.position;
        let mut angle = c.angle;
        let mut direction = [
            rsage_compat::numeric::cos(angle),
            rsage_compat::numeric::sin(angle),
        ];
        let mut kills = 0;
        for tick in 0..c.steps {
            if [0, 30, 75].contains(&tick) {
                if c.motive {
                    physics
                        .apply_motive_force(c.force, direction, tick)
                        .unwrap();
                } else {
                    physics.apply_force(c.force, direction, tick).unwrap();
                }
            }
            let r = physics.step(tick, position, direction, c.inputs, |x, y| {
                c.plane[0] + x * c.plane[1] + y * c.plane[2]
            });
            position = r.position;
            kills += u32::from(r.kill);
            if c.extra.track == 1 {
                // Thing::setTransformMatrix caches Get_Z_Rotation; the direction follows.
                angle = r.orientation.unwrap_or_else(|| {
                    rsage_compat::numeric::atan2(
                        rsage_compat::numeric::sin(angle),
                        rsage_compat::numeric::cos(angle),
                    )
                });
                direction = [
                    rsage_compat::numeric::cos(angle),
                    rsage_compat::numeric::sin(angle),
                ];
            }
            let s = physics.snapshot();
            let e = &c.expected[tick as usize];
            let bits: Vec<_> = position
                .into_iter()
                .chain(s.velocity)
                .chain(s.acceleration)
                .chain(s.previous_acceleration)
                .chain([r.falling_damage])
                .collect();
            assert!(close(&bits, &e.bits), "case {i} tick {tick}: {bits:?}");
            assert_eq!(r.sleep, e.sleep, "case {i} tick {tick} sleep");
            assert_eq!(r.landed, e.landed, "case {i} tick {tick} landing");
            assert_eq!(s.motive_expires, e.motive_expires);
            assert_eq!(s.was_airborne, e.airborne);
            if c.extra.track == 1 {
                assert_eq!(kills, e.kills, "case {i} tick {tick} kills");
                assert_eq!(s.bounce, e.bounce, "case {i} tick {tick} bounce flag");
                assert!(close(&s.rates, &e.rates), "case {i} tick {tick} rates");
                let rotation: Vec<_> = match physics.rotation() {
                    Some(m) => m.0.iter().flat_map(|row| row[..3].to_vec()).collect(),
                    None => {
                        let (c, s) = (
                            rsage_compat::numeric::cos(angle),
                            rsage_compat::numeric::sin(angle),
                        );
                        vec![c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0]
                    }
                }
                .into_iter()
                .collect();
                assert!(
                    close(&rotation, &e.rotation),
                    "case {i} tick {tick} rotation"
                );
            }
        }
    }
}

#[test]
fn rejected_forces_preserve_motive_state_and_reset_keeps_source_expiry() {
    let d = Definition {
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
    };
    let mut invalid = d.clone();
    invalid.mass = 0.0;
    assert!(Physics::new(invalid).is_err());
    let mut p = Physics::new(d).unwrap();
    p.apply_motive_force([5.0, 0.0, 0.0], [1.0, 0.0], 20)
        .unwrap();
    let before = p.snapshot().clone();
    assert!(
        p.apply_motive_force([f32::NAN, 0.0, 0.0], [1.0, 0.0], 21)
            .is_err()
    );
    assert_eq!(p.snapshot(), &before);
    // Ordinary longitudinal force is projected away while motive is active.
    p.apply_force([10.0, 5.0, 0.0], [1.0, 0.0], 21).unwrap();
    assert_eq!(p.snapshot().acceleration, [1.0, 1.0, 0.0]);
    p.reset();
    assert_eq!(p.snapshot().motive_expires, 30);
    assert!(p.motive(29));
    assert!(!p.motive(30));
}

/// ALLOW_TO_FALL lets a ground-stuck object fall from where it was created, and the
/// first landing clears it.
#[test]
fn allow_to_fall_drops_a_ground_stuck_object_until_it_lands() {
    let d = Definition {
        mass: 5.0,
        gravity: -1.0,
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
    };
    let inputs = Inputs {
        stick_to_ground: true,
        ..Default::default()
    };
    let mut stuck = Physics::new(d.clone()).unwrap();
    let r = stuck.step(1, [0.0, 0.0, 20.0], [1.0, 0.0], inputs, |_, _| 0.0);
    assert_eq!(r.position[2], 0.0);
    let mut falling = Physics::new(d).unwrap();
    falling.set_allow_to_fall(true);
    let mut position = [0.0, 0.0, 20.0];
    let mut frames = 0;
    while position[2] > 0.0 {
        frames += 1;
        position = falling
            .step(frames, position, [1.0, 0.0], inputs, |_, _| 0.0)
            .position;
        assert!(frames < 100);
    }
    assert!(frames > 1);
    assert!(!falling.snapshot().allow_to_fall);
}
