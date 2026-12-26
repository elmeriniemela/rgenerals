use rgenerals_sim::attack::{Attack, Inputs, WeaponStatus};

#[test]
fn stop_dead_target_and_reengage_clear_attack_flags_without_firing_early() {
    let mut a = Attack::default();
    let input = Inputs {
        victim_alive: true,
        relative_angle: 0.0,
        aim_delta: 0.0,
        preventing_aim: false,
        orientation: None,
        weapon_status: WeaponStatus::Ready,
        slot: 0,
    };
    a.start(0, input);
    assert!(!a.update(0, input));
    assert!(a.snapshot().firing);
    a.stop(1, input);
    assert!(!a.snapshot().firing);
    assert!(!a.snapshot().aiming);
    assert!(!a.update(1, input));
    a.start(2, input);
    assert!(!a.update(2, input));
    assert!(a.update(3, input));
    assert!(!a.update(
        4,
        Inputs {
            victim_alive: false,
            ..input
        }
    ));
    assert!(!a.snapshot().aiming);
    a.start(
        5,
        Inputs {
            victim_alive: false,
            ..input
        },
    );
    assert!(a.snapshot().machine.current.is_none());
}
