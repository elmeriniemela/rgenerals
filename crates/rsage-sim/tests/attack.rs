use rsage_sim::{
    attack::{Attack, Inputs, WeaponStatus},
    state_machine::DONE,
};
use serde_json::{Value, json};

#[test]
fn selected_original_attack_branches_match_every_tick_state_flags_and_weapon_cadence() {
    let vectors: Value =
        serde_json::from_str(include_str!("../../../tools/reference/attack_vectors.json")).unwrap();
    for c in vectors["cases"].as_array().unwrap() {
        let mut attack = Attack::default();
        let input = Inputs {
            victim_alive: true,
            relative_angle: c["angle"].as_f64().unwrap() as f32,
            aim_delta: c["aim_delta"].as_f64().unwrap() as f32,
            preventing_aim: c["preventing"].as_bool().unwrap(),
            orientation: None,
            weapon_status: WeaponStatus::Ready,
        };
        attack.start(0, input);
        let mut ammo = 3;
        let mut ready = 0;
        let mut actual = vec![];
        for tick in 0..c["ticks"].as_u64().unwrap() as u32 {
            let shot = attack.update(
                tick,
                Inputs {
                    orientation: None,
                    weapon_status: if tick >= ready {
                        WeaponStatus::Ready
                    } else {
                        WeaponStatus::NotReady
                    },
                    ..input
                },
            );
            if shot {
                ammo -= 1;
                if ammo == 0 {
                    ammo = 3;
                    ready = tick + c["reload"].as_u64().unwrap() as u32;
                } else {
                    ready = tick + c["delay"].as_u64().unwrap() as u32;
                }
            }
            let s = attack.snapshot();
            actual.push(json!([
                tick,
                s.machine.current.unwrap_or(DONE),
                u32::from(s.aiming) + 2 * u32::from(s.firing),
                u32::from(shot),
                ammo,
                ready
            ]));
        }
        assert_eq!(json!(actual), c["expected"], "{c}");
    }
}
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
