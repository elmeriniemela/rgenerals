use rgenerals_sim::physics::{Definition, Inputs, Physics};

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
        shock: rgenerals_sim::physics::DEFAULT_SHOCK,
        center_of_mass_offset: 0.0,
        ground_stiffness: 0.5,
        no_collide_force: false,
    };
    let mut invalid = d.clone();
    invalid.mass = 0.0;
    assert!(Physics::new(invalid).is_err());
    // getForwardFriction clamps at use, so a mod's negative ForwardFriction loads.
    let mut negative = d.clone();
    negative.forward_friction = -0.5 / 30.0;
    assert!(Physics::new(negative).is_ok());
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

/// Source-derived: ALLOW_TO_FALL and IS_IN_FREEFALL each override ground sticking;
/// the first landing clears both flags.
#[test]
fn fall_flags_override_ground_sticking_and_clear_on_landing() {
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
        shock: rgenerals_sim::physics::DEFAULT_SHOCK,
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
    for freefall in [false, true] {
        let mut falling = Physics::new(d.clone()).unwrap();
        falling.set_allow_to_fall(!freefall);
        falling.set_in_freefall(freefall);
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
        assert!(!falling.snapshot().in_freefall);
    }
}

/// Source-derived PhysicsBehavior overlap bookkeeping: a collision's addOverlap sets
/// the current overlap, each update shifts it to the previous one (for the client's
/// tread xform), and an object only sleeps once neither is set.
#[test]
fn overlaps_shift_each_update_and_keep_the_object_awake() {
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
        shock: rgenerals_sim::physics::DEFAULT_SHOCK,
        center_of_mass_offset: 0.0,
        ground_stiffness: 0.5,
        no_collide_force: false,
    };
    let mut p = Physics::new(d).unwrap();
    let still = |p: &mut Physics, now| {
        p.step(now, [0.0; 3], [1.0, 0.0], Inputs::default(), |_, _| 0.0)
            .sleep
    };
    assert_eq!(still(&mut p, 1), rgenerals_sim::scheduler::SLEEP_FOREVER);
    p.add_overlap(7);
    assert_eq!(p.snapshot().current_overlap, Some(7));
    assert_ne!(still(&mut p, 2), rgenerals_sim::scheduler::SLEEP_FOREVER);
    assert_eq!(p.snapshot().current_overlap, None);
    assert_eq!(p.snapshot().previous_overlap, Some(7));
    assert_eq!(still(&mut p, 3), rgenerals_sim::scheduler::SLEEP_FOREVER);
    assert_eq!(p.snapshot().previous_overlap, None);
}
