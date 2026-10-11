use rsage_sim::physics::{Definition, Inputs, Physics};
use serde::Deserialize;
#[derive(Deserialize)]
struct Expected {
    bits: Vec<u32>,
    sleep: u32,
    landed: bool,
    motive_expires: u32,
    airborne: bool,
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
    expected: Vec<Expected>,
}
#[derive(Deserialize)]
struct Vectors {
    cases: Vec<Case>,
}
#[test]
fn whole_original_force_friction_translation_and_sleep_match_every_float_bit() {
    let vectors: Vectors = serde_json::from_str(include_str!(
        "../../../tools/reference/physics_vectors.json"
    ))
    .unwrap();
    for (i, c) in vectors.cases.into_iter().enumerate() {
        let mut physics = Physics::new(c.definition).unwrap();
        let mut position = c.position;
        let direction = [c.angle.cos(), c.angle.sin()];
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
            let s = physics.snapshot();
            let e = &c.expected[tick as usize];
            let bits: Vec<_> = position
                .into_iter()
                .chain(s.velocity)
                .chain(s.acceleration)
                .chain(s.previous_acceleration)
                .chain([r.falling_damage])
                .map(f32::to_bits)
                .collect();
            assert_eq!(bits, e.bits, "case {i} tick {tick}");
            assert_eq!(r.sleep, e.sleep, "case {i} tick {tick} sleep");
            assert_eq!(r.landed, e.landed, "case {i} tick {tick} landing");
            assert_eq!(s.motive_expires, e.motive_expires);
            assert_eq!(s.was_airborne, e.airborne);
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
