//! Synthetic teamAttackCommonTarget sharing (Team::get/setTeamTargetObject): AIHuntState's
//! choice between the team's victim and the closest enemy, and AIGuardMachine's inner
//! scan taking the team's victim.
use rgenerals_compat::random::Random;
use rgenerals_sim::{
    ai::{self, Ai, CommandSource, GuardData, Mood, World},
    attack, motion,
    scheduler::SLEEP_FOREVER,
};
use std::cell::Cell;

/// Object 1 hunts; `found` is the closest enemy, `team` the team's stored victim.
struct View {
    now: u32,
    computer: bool,
    difficulty: rgenerals_sim::scripts::Difficulty,
    team: Option<u32>,
    valid: bool,
    found: Option<u32>,
    /// (team victim's priority, found victim's priority) with attack info.
    priorities: Option<(i32, i32)>,
    searches: Cell<u32>,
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
    fn ai_controlled(&self, _: u32) -> bool {
        self.computer
    }
    fn difficulty(&self, _: u32) -> rgenerals_sim::scripts::Difficulty {
        self.difficulty
    }
    fn hunt_target(&self, _: u32, _: Option<&motion::Ctx>) -> Option<u32> {
        self.searches.set(self.searches.get() + 1);
        self.found
    }
    fn guard_target(
        &self,
        _: u32,
        _: [f32; 3],
        _: f32,
        _: bool,
        _: Option<usize>,
        _: bool,
    ) -> Option<u32> {
        self.searches.set(self.searches.get() + 1);
        None
    }
    fn team_attacks_common_target(&self, _: u32) -> bool {
        true
    }
    fn team_target(&self, _: u32) -> Option<u32> {
        self.team
    }
    fn team_target_valid(&self, _: u32) -> bool {
        self.valid
    }
    fn attack_priority(&self, _: u32, target: u32) -> Option<i32> {
        let (team, found) = self.priorities?;
        Some(if Some(target) == self.team {
            team
        } else {
            found
        })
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
fn view(team: Option<u32>, found: Option<u32>, priorities: Option<(i32, i32)>) -> View {
    View {
        now: 1,
        computer: true,
        difficulty: Default::default(),
        team,
        valid: true,
        found,
        priorities,
        searches: Cell::new(0),
    }
}
/// Hunt from frame 1 and return the effects of the first enemy scan (by frame 31)
/// and how many closest-enemy searches it made.
fn hunt(mut view: View) -> (Option<Option<u32>>, u32) {
    let mut rng = Random::new(2);
    let mut ai = Ai::new(1);
    ai.on_object_created(&view, 1, &mut rng);
    let mut effects = ai::Effects::default();
    assert!(ai.hunt(
        &view,
        1,
        &mut rng,
        &mut effects,
        None,
        true,
        false,
        CommandSource::Ai
    ));
    view.now = 31;
    let mut effects = ai::Effects::default();
    ai.update(&view, 1, &mut rng, SLEEP_FOREVER, &mut effects, None);
    (effects.team_target, view.searches.get())
}

#[test]
fn hunting_teams_share_their_victim_by_attack_priority() {
    // The first hunter's victim becomes the team's.
    assert_eq!(hunt(view(None, Some(7), Some((1, 1)))), (Some(Some(7)), 1));
    // Without attack info the team's victim is taken without searching.
    assert_eq!(hunt(view(Some(9), Some(7), None)), (None, 0));
    // With attack info the team's victim stays unless the closest enemy outranks it.
    assert_eq!(
        hunt(view(Some(9), Some(7), Some((5, 5)))),
        (Some(Some(9)), 1)
    );
    assert_eq!(
        hunt(view(Some(9), Some(7), Some((5, 6)))),
        (Some(Some(7)), 1)
    );
    // Nothing found: the team's victim stays.
    assert_eq!(hunt(view(Some(9), None, Some((5, 6)))), (Some(Some(9)), 1));
    // A victim that is dead, contained, hidden or flying is cleared first.
    let mut stale = view(Some(9), Some(7), None);
    stale.valid = false;
    assert_eq!(hunt(stale), (Some(Some(7)), 1));
    // Team::setTeamTargetObject: Easy never stores a victim; Normal and Hard do.
    let mut easy = view(None, Some(7), Some((1, 1)));
    easy.difficulty = rgenerals_sim::scripts::Difficulty::Easy;
    assert_eq!(hunt(easy), (None, 1));
    let mut hard = view(None, Some(7), Some((1, 1)));
    hard.difficulty = rgenerals_sim::scripts::Difficulty::Hard;
    assert_eq!(hunt(hard), (Some(Some(7)), 1));
    // Only computer players share a victim.
    let mut human = view(None, Some(7), Some((1, 1)));
    human.computer = false;
    assert_eq!(hunt(human), (None, 1));
}

#[test]
fn guards_take_the_team_victim_before_scanning() {
    let guard = |team: Option<u32>| {
        let mut view = view(team, None, None);
        let mut rng = Random::new(3);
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
        ai.on_object_created(&view, 1, &mut rng);
        let mut effects = ai::Effects::default();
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
        // The machine starts in the inner state, whose exit clears the team's victim.
        assert_eq!(effects.team_target, Some(None));
        view.now = 40;
        let mut effects = ai::Effects::default();
        ai.update(&view, 1, &mut rng, SLEEP_FOREVER, &mut effects, None);
        view.searches.get()
    };
    assert_eq!(guard(None), 1);
    // A team victim set since then becomes the nemesis without a scan.
    assert_eq!(guard(Some(9)), 0);
}
