use rgenerals_compat::random::Random;
use rgenerals_sim::{
    locomotor::{Definition, Locomotor},
    physics::{self, Physics},
};
fn definition(width: f32) -> Definition {
    Definition {
        speed: 2.0,
        wheels: None,
        treads: false,
        climber: false,
        tread_pivot: None,
        damaged_speed: 1.0,
        turn_rate: 0.2,
        damaged_turn_rate: 0.1,
        acceleration: 0.1,
        damaged_acceleration: 0.05,
        braking: 0.1,
        wander_width: width,
        wander_length: 1.0,
        wander_about_point_radius: 0.0,
        downhill_only: false,
        allow_airborne_motive: false,
        stick_to_ground: false,
        airborne_friction: false,
        extra_2d_friction: 0.0,
        works_when_dead: false,
        slide_into_place: 0.0,
        airborne_targeting_height: rgenerals_sim::locomotor::never_airborne(),
        air: None,
        thrust: None,
        ground_hover: None,
        sway: Default::default(),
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
        shock: rgenerals_sim::physics::DEFAULT_SHOCK,
        center_of_mass_offset: 0.0,
        ground_stiffness: 0.5,
        no_collide_force: false,
    })
    .unwrap()
}
/// Source-derived: a mover clipping an impassable cliff is pushed back toward
/// legal terrain; a mover already escaping keeps its normal controller.
#[test]
fn invalid_cliff_position_pushes_back_without_impeding_escape() {
    use rgenerals_sim::locomotor::fix_invalid_position;
    let mut p = physics();
    p.add_velocity([1.0, 0.0, 0.0]);
    assert!(fix_invalid_position(0, [0.0; 3], 0.0, &mut p, |at| at[0] < 0.0));
    p.step(0, [0.0; 3], [1.0, 0.0], Default::default(), |_, _| 0.0);
    assert!(
        p.snapshot().velocity[0] < 0.0,
        "recover toward the legal side"
    );
    let mut p = physics();
    p.add_velocity([-1.0, 0.0, 0.0]);
    assert!(!fix_invalid_position(0, [0.0; 3], 0.0, &mut p, |at| at[0] < 0.0));
    assert_eq!(p.snapshot().velocity[0], -1.0);
    assert!(!fix_invalid_position(0, [0.0; 3], 0.0, &mut p, |_| false));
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
