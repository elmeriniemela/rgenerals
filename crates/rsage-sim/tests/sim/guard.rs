//! Synthetic AIGuardMachine trigger-area branches: the objects-changed-areas scan gate,
//! area center/radius/polygon scan inputs, m_guardTargetType's two slots and the
//! owner-type/attitude vision ranges.
use rsage_compat::random::Random;
use rsage_sim::{
    ai::{self, Ai, CommandSource, GuardData, Mood, World},
    attack, motion,
    scheduler::SLEEP_FOREVER,
};
use std::cell::RefCell;

/// (center, range, area) of each lookForInnerTarget query.
type Scan = ([f32; 3], f32, Option<usize>);
struct View {
    now: u32,
    changed: u32,
    ai: bool,
    scans: RefCell<Vec<Scan>>,
}
impl World for View {
    fn now(&self) -> u32 {
        self.now
    }
    fn effectively_dead(&self, _: u32) -> bool {
        false
    }
    fn exists(&self, _: u32) -> bool {
        true
    }
    fn can_attack(&self, _: u32) -> bool {
        true
    }
    fn guard_target(
        &self,
        _: u32,
        c: [f32; 3],
        r: f32,
        _: bool,
        a: Option<usize>,
        _: bool,
    ) -> Option<u32> {
        self.scans.borrow_mut().push((c, r, a));
        None
    }
    fn ai_controlled(&self, _: u32) -> bool {
        self.ai
    }
    fn trigger_area(&self, area: usize) -> Option<([f32; 3], f32)> {
        (area == 4).then_some(([500.0, 600.0, 7.0], 1000.0))
    }
    fn triggers_changed(&self) -> u32 {
        self.changed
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
        }
    }
}
fn guard_ai(view: &View, rng: &mut Random) -> Ai {
    let mut ai = Ai::new(1);
    ai.set_mood(Some(Mood {
        idle: true,
        stealthed: false,
        auto_acquire: true,
        not_while_attacking: false,
        attack_buildings: false,
        check_rate: 60,
        vision_range: 220.0,
        ai_vision_range: 133.0,
        alert: 1.1,
        aggressive: 1.5,
        guard: GuardData {
            inner_range: 180.0,
            ai_inner_range: 110.0,
            scan_rate: 15,
            return_scan_rate: 30,
            chase_frames: 300,
        },
    }));
    ai.on_object_created(view, 1, rng);
    ai
}
/// Advance past the next return-state scan and return what it queried.
fn scan(ai: &mut Ai, view: &mut View, rng: &mut Random, now: u32) -> Vec<Scan> {
    view.now = now;
    view.scans.borrow_mut().clear();
    ai.update(
        &*view,
        1,
        rng,
        SLEEP_FOREVER,
        &mut ai::Effects::default(),
        None,
    );
    view.scans.borrow().clone()
}

#[test]
fn area_guard_scans_the_polygon_only_after_area_changes_and_a_later_guard_replaces_it() {
    let mut view = View {
        now: 1,
        changed: 0,
        ai: true,
        scans: RefCell::new(vec![]),
    };
    let mut rng = Random::new(3);
    let mut ai = guard_ai(&view, &mut rng);
    let mut effects = ai::Effects::default();
    // An immobile unit is refused without a command.
    assert!(!ai.guard_area(
        &view,
        1,
        &mut rng,
        &mut effects,
        None,
        4,
        [0.0; 3],
        0,
        false
    ));
    assert_eq!(ai.state(), Some(ai::AI_IDLE));
    assert!(ai.guard_area(
        &view,
        1,
        &mut rng,
        &mut effects,
        None,
        4,
        [500.0, 600.0, 7.0],
        0,
        true
    ));
    assert_eq!(ai.state(), Some(ai::AI_GUARD));
    // Nothing changed areas within GuardEnemyScanRate: the scan ends before querying.
    assert!(scan(&mut ai, &mut view, &mut rng, 100).is_empty());
    // Shortly after a change: the closest enemy inside the polygon, from its center
    // within its radius.
    view.changed = 125;
    assert_eq!(
        scan(&mut ai, &mut view, &mut rng, 130),
        [([500.0, 600.0, 7.0], 1000.0, Some(4))]
    );
    // A later position guard fills slot 0 first; leaving the current guard shifts
    // it into slot 1, so the new guard state guards the point.
    assert!(ai.guard_position(
        &view,
        1,
        &mut rng,
        &mut effects,
        None,
        [10.0, 10.0, 0.0],
        0,
        true,
        false,
        CommandSource::Ai,
    ));
    view.changed = 0;
    assert_eq!(
        scan(&mut ai, &mut view, &mut rng, 200),
        [([10.0, 10.0, 0.0], 110.0, None)]
    );
}

#[test]
fn position_guard_ranges_follow_owner_type_and_attitude() {
    let point = [10.0, 20.0, 0.0];
    let range = |ai_owned: bool, attitude: i8| {
        let mut view = View {
            now: 1,
            changed: 0,
            ai: ai_owned,
            scans: RefCell::new(vec![]),
        };
        let mut rng = Random::new(5);
        let mut ai = guard_ai(&view, &mut rng);
        ai.set_attitude(attitude);
        let mut effects = ai::Effects::default();
        ai.guard_position(
            &view,
            1,
            &mut rng,
            &mut effects,
            None,
            point,
            0,
            true,
            false,
            CommandSource::Player,
        );
        let scans = scan(&mut ai, &mut view, &mut rng, 40);
        assert_eq!((scans[0].0, scans[0].2), (point, None));
        scans[0].1
    };
    // GuardInnerModifierHuman ignores mood; AI units scale by attitude.
    assert_eq!(range(false, ai::AI_AGGRESSIVE), 180.0);
    assert_eq!(range(true, ai::AI_NORMAL), 110.0);
    assert_eq!(range(true, ai::AI_ALERT), 110.0 * 1.1);
    assert_eq!(range(true, ai::AI_AGGRESSIVE), 110.0 * 1.5);
    assert_eq!(range(true, ai::AI_SLEEP), 0.0);
}
