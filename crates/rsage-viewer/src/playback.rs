//! Host-only pacing/controls. Every accepted tick calls the authoritative World.
use rsage_scenario::Prepared;
use rsage_sim::{Event, Scenario, World};
use std::time::Duration;

const SPEEDS: [(u32, u32); 6] = [(1, 4), (1, 2), (1, 1), (2, 1), (4, 1), (8, 1)];

pub struct Playback {
    pub world: World,
    pub scenario: Scenario,
    pub paused: bool,
    pub recent: Vec<Event>,
    pub checksums: Option<Vec<u32>>,
    initial: World,
    credit: u128,
    speed: usize,
}
impl Playback {
    pub fn new(prepared: Prepared, verify: bool) -> Self {
        Self {
            world: prepared.initial.clone(),
            initial: prepared.initial,
            scenario: prepared.scenario,
            paused: false,
            recent: vec![],
            checksums: verify.then(Vec::new),
            credit: 0,
            speed: 2,
        }
    }
    pub fn finished(&self) -> bool {
        self.world.tick() >= self.scenario.tick_limit
    }
    pub fn passed(&self) -> bool {
        self.finished()
            && self
                .scenario
                .assertions
                .iter()
                .all(|a| self.world.check_assertion(a))
    }
    pub fn speed_label(&self) -> &'static str {
        ["0.25X", "0.5X", "1X", "2X", "4X", "8X"][self.speed]
    }
    pub fn faster(&mut self) {
        self.speed = (self.speed + 1).min(SPEEDS.len() - 1);
        self.credit = 0;
    }
    pub fn slower(&mut self) {
        self.speed = self.speed.saturating_sub(1);
        self.credit = 0;
    }
    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        self.credit = 0;
    }
    pub fn restart(&mut self) {
        self.world = self.initial.clone();
        self.credit = 0;
        self.recent.clear();
        if let Some(checksums) = &mut self.checksums {
            checksums.clear();
        }
    }
    pub fn single_step(&mut self) {
        self.paused = true;
        self.credit = 0;
        self.tick();
    }
    pub fn advance(&mut self, elapsed: Duration) {
        if self.paused || self.finished() {
            return;
        }
        let (numerator, denominator) = SPEEDS[self.speed];
        // A stalled window slows playback. It never skips simulation ticks.
        self.credit +=
            elapsed.min(Duration::from_millis(250)).as_nanos() * 30 * u128::from(numerator);
        let threshold = 1_000_000_000 * u128::from(denominator);
        while self.credit >= threshold && !self.finished() {
            self.credit -= threshold;
            self.tick();
        }
    }
    fn tick(&mut self) {
        if self.finished() {
            return;
        }
        self.world.step(|event| self.recent.push(event));
        // Presentation history only; no event feeds back into the world.
        if self.recent.len() > 12 {
            self.recent.drain(..self.recent.len() - 12);
        }
        if let Some(checksums) = &mut self.checksums {
            checksums.push(self.world.checksum());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsage_sim::{Definitions, SCHEDULED_SCOPE};

    fn playback() -> Playback {
        let mut scenario: Scenario = serde_json::from_str(include_str!(
            "../../../scenarios/ranger-scheduled-duel.json"
        ))
        .unwrap();
        scenario.content_fingerprint = "synthetic".into();
        assert_eq!(scenario.scope, SCHEDULED_SCOPE);
        let definitions = Definitions {
            unit: "AmericaInfantryRanger".into(),
            weapon: "synthetic".into(),
            armor: "synthetic".into(),
            max_health: 180.0,
            initial_health: 180.0,
            damage: 5.0,
            small_arms_coefficient: 1.0,
            delay_frames: 3,
            reload_frames: 21,
            clip_size: 3,
            excluded_modules: vec![],
        };
        let initial = World::new(&scenario, definitions, "synthetic").unwrap();
        Playback::new(
            Prepared {
                scenario,
                initial,
                fingerprint: "synthetic".into(),
            },
            true,
        )
    }
    #[test]
    fn pacing_pause_step_speed_restart_and_presentation_match_every_headless_tick() {
        let mut player = playback();
        let mut headless = player.world.clone();
        let mut expected = vec![];
        for _ in 0..player.scenario.tick_limit {
            headless.step(|_| {});
            expected.push(headless.checksum());
        }
        player.toggle_pause();
        player.advance(Duration::from_secs(10));
        assert_eq!(player.world.tick(), 0);
        player.single_step();
        assert_eq!(player.world.checksum(), expected[0]);
        player.toggle_pause();
        let mut frame = 0;
        while !player.finished() {
            player.advance(Duration::from_millis([7, 33, 250, 2, 48][frame % 5]));
            player.faster();
            if frame % 3 == 0 {
                player.slower();
            }
            // Presentation reads do not change authoritative state.
            let _ = player.world.attack_states();
            let _ = player.world.scheduler().unwrap().heap();
            frame += 1;
        }
        assert!(player.passed());
        assert_eq!(player.checksums.as_ref().unwrap(), &expected);
        player.single_step();
        assert_eq!(player.checksums.as_ref().unwrap().len(), 400);
        player.restart();
        assert!(player.checksums.as_ref().unwrap().is_empty());
        assert!(player.recent.is_empty());
        while !player.finished() {
            player.single_step();
        }
        assert_eq!(player.checksums.as_ref().unwrap(), &expected);
    }
}
