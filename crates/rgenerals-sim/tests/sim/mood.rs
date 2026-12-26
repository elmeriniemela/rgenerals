//! Synthetic integration of the source idle/mood timing and CMD_FROM_AI path.
use rgenerals_compat::random::Random;
use rgenerals_sim::{
    ai::{self, Ai, CommandSource, Mood, World},
    attack, motion,
    scheduler::SLEEP_FOREVER,
};
struct View {
    now: u32,
    target: Option<u32>,
    dead: bool,
    /// getMoodMatrixActionAdjustment applies (an AI-controlled unit).
    adjusts: bool,
}
impl World for View {
    fn now(&self) -> u32 {
        self.now
    }
    fn effectively_dead(&self, _: u32) -> bool {
        self.dead
    }
    fn exists(&self, _: u32) -> bool {
        true
    }
    fn can_attack(&self, _: u32) -> bool {
        true
    }
    fn mood_adjusts(&self, _: u32) -> bool {
        self.adjusts
    }
    fn closest_enemy(
        &self,
        _: u32,
        _: f32,
        _: ai::Qualifiers,
        _: Option<&motion::Ctx>,
    ) -> Option<u32> {
        self.target
    }
    fn attack_target(&self, _: u32, _: u32) -> Option<motion::AttackTarget> {
        None
    }
    fn attack_inputs(&self, _: u32, _: u32) -> attack::Inputs {
        attack::Inputs {
            victim_alive: true,
            relative_angle: 0.0,
            aim_delta: 0.0,
            preventing_aim: false,
            orientation: None,
            weapon_status: attack::WeaponStatus::Ready,
            slot: 0,
        }
    }
}
#[test]
fn idle_scan_waits_for_force_idle_draws_once_and_enters_attack_from_ai() {
    let mut view = View {
        now: 1,
        target: None,
        dead: false,
        adjusts: false,
    };
    let mut rng = Random::new(7);
    let mut expected = rng.clone();
    let mut ai = Ai::new(10);
    ai.set_mood(Some(Mood {
        idle: true,
        stealthed: false,
        auto_acquire: true,
        not_while_attacking: false,
        attack_buildings: false,
        check_rate: 60,
        vision_range: 150.0,
        ai_vision_range: 0.0,
        alert: 0.0,
        aggressive: 0.0,
        guard: Default::default(),
    }));
    ai.on_object_created(&view, 1, &mut rng);
    for _ in 0..ai::NESTED_IDLE_MACHINES {
        expected.int(0, 60); // nested attack-move machines enter their idle states
    }
    let offset = expected.int(0, 60) as u16;
    let mut effects = ai::Effects::default();
    assert_eq!(
        ai.update(&view, 1, &mut rng, SLEEP_FOREVER, &mut effects, None),
        10
    );
    assert_eq!(rng, expected);
    assert_eq!(ai.snapshot().idle_sleep_offset, offset);
    view.now = 11;
    let jitter = expected.int(-30, 30);
    ai.update(&view, 1, &mut rng, SLEEP_FOREVER, &mut effects, None);
    assert_eq!(rng, expected);
    assert_eq!(ai.snapshot().next_mood_check, (71i32 + jitter) as u32);
    assert!(!ai.snapshot().randomly_offset_mood);
    view.now = ai.snapshot().next_mood_check;
    view.target = Some(2);
    ai.update(&view, 1, &mut rng, SLEEP_FOREVER, &mut effects, None);
    assert_eq!(ai.state(), Some(ai::AI_ATTACK_OBJECT));
    assert_eq!(ai.snapshot().last_source, Some(CommandSource::Ai));
    assert_eq!(ai.victim(), Some(2));
    assert_eq!(rng, expected); // subsequent mood checks do not draw jitter
}
#[test]
fn disabled_auto_acquire_gate_preserves_random_draw_and_timer() {
    let view = View {
        now: 100,
        target: Some(2),
        dead: false,
        adjusts: false,
    };
    let mut rng = Random::new(9);
    let mut ai = Ai::new(1);
    ai.set_mood(Some(Mood {
        idle: false,
        stealthed: false,
        auto_acquire: false,
        not_while_attacking: false,
        attack_buildings: false,
        check_rate: 60,
        vision_range: 150.0,
        ai_vision_range: 0.0,
        alert: 0.0,
        aggressive: 0.0,
        guard: Default::default(),
    }));
    ai.on_object_created(&view, 1, &mut rng);
    let expected = rng.clone();
    let later = View { now: 200, ..view };
    ai.update(
        &later,
        1,
        &mut rng,
        SLEEP_FOREVER,
        &mut ai::Effects::default(),
        None,
    );
    assert_eq!(ai.state(), Some(ai::AI_IDLE));
    assert_eq!(ai.snapshot().next_mood_check, 101);
    assert!(ai.snapshot().randomly_offset_mood);
    assert_eq!(rng, expected);
}
#[test]
fn alert_temporary_move_attack_moves_to_its_own_goal_after_a_script_clears_the_machine() {
    let mut view = View {
        now: 1,
        target: None,
        dead: false,
        adjusts: true,
    };
    let mut rng = Random::new(4);
    let mut effects = ai::Effects::default();
    let mut ai = Ai::new(10);
    ai.on_object_created(&view, 1, &mut rng);
    ai.set_attitude(ai::AI_ALERT);
    let (far, home) = ([500.0, 600.0, 0.0], [300.0, 400.0, 0.0]);
    let script = CommandSource::Script;
    assert!(ai.attack_move_to_position(
        &view,
        1,
        &mut rng,
        &mut effects,
        None,
        far,
        true,
        false,
        script
    ));
    // A busy unit recruited by its AI player moves home in a temporary state.
    assert!(ai.move_to_position(
        &view,
        1,
        &mut rng,
        &mut effects,
        None,
        home,
        true,
        false,
        CommandSource::Ai
    ));
    assert_eq!(ai.temporary_state(), Some(ai::AI_MOVE_TO));
    // A script order's internalClear resets the machine's goal position.
    assert!(ai.idle(&view, 1, &mut rng, &mut effects, None, false, false, script));
    assert_eq!(ai.goal_position(), [0.0; 3]);
    view.now = 2;
    ai.update(&view, 1, &mut rng, SLEEP_FOREVER, &mut effects, None);
    // MAA_Action_To_AttackMove uses the move state's own m_goalPosition, not the map
    // corner; the temporary state stays.
    assert_eq!(ai.state(), Some(ai::AI_ATTACK_MOVE_TO));
    assert_eq!(ai.goal_position(), home);
    assert_eq!(ai.temporary_state(), Some(ai::AI_MOVE_TO));
}
