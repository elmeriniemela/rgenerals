//! Host-only pacing/controls. Every accepted tick calls the authoritative World.
use rsage_scenario::{Prepared, World};
use rsage_sim::Event;
use std::time::Duration;

const SPEEDS: [(u32, u32); 6] = [(1, 4), (1, 2), (1, 1), (2, 1), (4, 1), (8, 1)];

pub struct Playback {
    pub world: World,
    pub tick_limit: u32,
    pub paused: bool,
    pub recent: Vec<Event>,
    pub rifle: Option<crate::rifle::Binding>,
    /// Animated non-primary templates: unit name and tracks.
    pub static_anim: Vec<(String, crate::rifle::Binding)>,
    pub templates: std::sync::Arc<[rsage_sim::objects::ThingTemplate]>,
    pub checksums: Option<Vec<u32>>,
    /// The human player: the first object's owner that is not a map player.
    pub local: Option<u32>,
    /// The local player's PlayerTemplate.
    pub local_template: Option<String>,
    pub control_bar: rsage_scenario::templates::ControlBar,
    /// Sound cues of the ticks since the host last took them (presentation only).
    pub cues: Vec<crate::audio::Cue>,
    /// Client particle systems, stepped after every logic frame (presentation only).
    pub particles: Option<crate::particles::Particles>,
    /// Terrain cloud animation follows the unfrozen client frame, outside World.
    pub clouds: crate::terrain::Clouds,
    /// The map's trees as units push and topple them (presentation only).
    pub forest: crate::tree::Forest,
    /// Tread and tire marks (presentation only).
    pub tracks: crate::tracks::Tracks,
    initial: World,
    credit: u128,
    speed: usize,
}
impl Playback {
    pub fn new(prepared: Prepared, verify: bool) -> Self {
        let local = prepared
            .initial
            .actors()
            .iter()
            .map(|a| a.player)
            .find(|&p| p < rsage_sim::objects::MAP_PLAYER_BASE);
        Self {
            local,
            local_template: prepared
                .player_templates
                .iter()
                .find(|(p, _)| Some(*p) == local)
                .map(|(_, t)| t.clone()),
            control_bar: prepared.control_bar,
            world: prepared.initial.clone(),
            initial: prepared.initial,
            tick_limit: prepared.tick_limit,
            paused: false,
            recent: vec![],
            cues: vec![],
            particles: None,
            clouds: Default::default(),
            forest: Default::default(),
            tracks: Default::default(),
            rifle: None,
            static_anim: vec![],
            templates: prepared.templates,
            checksums: verify.then(Vec::new),
            credit: 0,
            speed: 2,
        }
    }
    pub fn finished(&self) -> bool {
        self.world.tick() >= self.tick_limit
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
        self.cues.clear();
        self.clouds = Default::default();
        self.forest.reset();
        self.tracks.reset();
        if let Some(particles) = &mut self.particles {
            particles.reset();
        }
        if let Some(rifle) = &mut self.rifle {
            rifle.reset();
        }
        for (_, binding) in &mut self.static_anim {
            binding.reset();
        }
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
        let (start, before) = (self.world.tick(), crate::audio::seen(&self.world));
        self.world.step(|event| self.recent.push(event));
        self.clouds.step();
        let after = crate::audio::seen(&self.world);
        // The first tick's setup objects (startNewGame) are not new units.
        self.cues.extend(
            crate::audio::cues(&before, &after)
                .into_iter()
                .filter(|c| start > 0 || !matches!(c, crate::audio::Cue::Create(_))),
        );
        let tree_fx = self.forest.step(self.world.core(), self.local);
        self.tracks.step(self.world.core(), self.local);
        if let Some(particles) = &mut self.particles {
            let scene = crate::particles::Scene {
                core: self.world.core(),
                local: self.local,
                reveal: false,
            };
            for (fx, at) in &tree_fx {
                let mut m = rsage_sim::matrix::IDENTITY;
                crate::particles::set_translation(&mut m, *at);
                particles.fx_at(fx, *at, &m, &scene);
            }
            particles.step(&scene);
        }
        if let Some(rifle) = &mut self.rifle
            && let Some(conditions) = self.world.conditions()
        {
            let motion = crate::rifle::motion_inputs(&self.world);
            let core = self.world.core();
            let drawn = |a: &rsage_sim::Actor| {
                crate::presentation::presented(core, a)
                    && core
                        .object(a.id)
                        .is_none_or(|o| rifle.templates.contains(&o.template))
            };
            let keep: Vec<usize> = (0..conditions.len())
                .filter(|&i| drawn(&self.world.actors()[i]))
                .collect();
            let actors: Vec<_> = keep
                .iter()
                .map(|&i| self.world.actors()[i].clone())
                .collect();
            let conditions: Vec<_> = keep.iter().map(|&i| conditions[i].clone()).collect();
            let motion: Vec<_> = keep.iter().map(|&i| motion[i]).collect();
            rifle.step_conditions(&actors, &conditions, &motion);
        }
        if !self.static_anim.is_empty()
            && let Some(conditions) = self.world.conditions()
        {
            let motion = crate::rifle::motion_inputs(&self.world);
            let core = self.world.core();
            for (_, binding) in &mut self.static_anim {
                let keep: Vec<usize> = (0..conditions.len())
                    .filter(|&i| {
                        let a = &self.world.actors()[i];
                        core.object(a.id)
                            .is_some_and(|o| binding.templates.contains(&o.template))
                    })
                    .collect();
                let actors: Vec<_> = keep
                    .iter()
                    .map(|&i| self.world.actors()[i].clone())
                    .collect();
                let conditions: Vec<_> = keep.iter().map(|&i| conditions[i].clone()).collect();
                let motion: Vec<_> = keep.iter().map(|&i| motion[i]).collect();
                binding.step_conditions(&actors, &conditions, &motion);
            }
        }
        // Presentation history only; no event feeds back into the world.
        if self.recent.len() > 12 {
            self.recent.drain(..self.recent.len() - 12);
        }
        if self.cues.len() > 64 {
            self.cues.drain(..self.cues.len() - 64);
        }
        if let Some(checksums) = &mut self.checksums {
            checksums.push(self.world.checksum());
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rsage_sim::Definitions;

    /// Synthetic three-Ranger object world (no terrain): HUD and restart checks.
    const OBJECT_WORLD: &str = r#"{"schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "content_fingerprint": "synthetic", "seed": 1, "tick_limit": 400,
        "messages": [{"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [91]}},
                     {"tick": 0, "player": 1, "message": {"type": "do_attack_object", "target": 7}}],
        "objects": [
          {"id": 91, "player": 1, "unit": "AmericaInfantryRanger", "position": [950.0, 1350.0, 0.0], "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}, "module_tags": ["ModuleTag_03", "ModuleTag_06"]},
          {"id": 7, "player": 2, "unit": "AmericaInfantryRanger", "position": [1040.0, 1350.0, 0.0], "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}, "module_tags": ["ModuleTag_03", "ModuleTag_06"]},
          {"id": 42, "player": 2, "unit": "AmericaInfantryRanger", "position": [1200.0, 1350.0, 0.0], "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}, "module_tags": ["ModuleTag_03", "ModuleTag_06"]}]}"#;

    /// The synthetic object world with optional extra messages.
    fn object_playback(extra: Vec<rsage_sim::objects::MessageRecord>) -> Playback {
        use rsage_sim::{geometry::RangeDefinition, objects};
        let mut source: objects::Scenario = serde_json::from_str(OBJECT_WORLD).unwrap();
        source.messages.extend(extra);
        let definitions = Definitions {
            unit: "AmericaInfantryRanger".into(),
            weapon: "synthetic".into(),
            armor: "synthetic".into(),
            max_health: 180.0,
            initial_health: 180.0,
            damage: 5.0,
            damage_type: rsage_sim::damage_types::DamageType::SmallArms,
            armor_table: rsage_sim::armor::ArmorTable::default(),
            delay_frames: 3,
            reload_frames: 21,
            clip_size: 3,
            pre_attack_delay: 0,
            pre_attack_per_clip: false,
            pre_attack_per_attack: false,
            request_assist_range: 0.0,
            death_type: "NORMAL".into(),
            excluded_modules: vec![],
            auto_reload_when_idle: 0,
            aim_delta: 0.0,
            return_to_base: false,
            damage_status: None,
            extra_weapons: [None, None],
            weapon_lock_shared: false,
            reload_time_shared: false,
            attack_garrisoned: false,
            blast: None,
            blast_at_self: false,
            delay_max: 0,
            range: Some(RangeDefinition {
                attack_range: 100.0,
                minimum_range: 0.0,
                bounding_circle_radius: 7.0,
            }),
            weapon_slots: None,
            projectile: None,
            bonus: None,
            anti: rsage_sim::weapon_set::ANTI_GROUND,
        };
        let module = |data, interfaces| objects::ModuleSpec {
            data,
            interfaces,
            phase: rsage_sim::scheduler::Phase::Initial,
            construct: vec![],
            created: vec![],
            helper: false,
        };
        let templates: std::sync::Arc<[_]> = vec![objects::ThingTemplate {
            kind_of: vec!["SELECTABLE".into()],
            name: "AmericaInfantryRanger".into(),
            definitions: Some(definitions),
            modules: vec![
                module(
                    objects::ModuleData::ActiveBody {
                        tag: "ModuleTag_03".into(),
                        max_health: 180.0,
                        initial_health: 180.0,
                        hive: vec![],
                        subdual: None,
                        life: Default::default(),
                    },
                    objects::MODULEINTERFACE_BODY,
                ),
                module(
                    objects::ModuleData::AiUpdate {
                        tag: "ModuleTag_06".into(),
                        dozer_bored_frames: None,
                        dozer: None,
                        forbid_player_commands: false,
                        locomotor_sleep: rsage_sim::scheduler::SLEEP_FOREVER,
                        force_idle_frames: 1,
                        mood: None,
                        turret: None,
                        jet: None,
                        hack: None,
                        deploy: None,
                        assault: None,
                        wander: false,
                        chinook: None,
                    },
                    objects::MODULEINTERFACE_UPDATE,
                ),
            ],
            ..Default::default()
        }]
        .into();
        let core = objects::World::new(&source, templates.clone(), "synthetic").unwrap();
        Playback::new(
            Prepared {
                tick_limit: source.tick_limit,
                initial: core.into(),
                templates,
                fingerprint: "synthetic".into(),
                map: None,
                review: String::new(),
                expect: vec![],
                presented: vec![],
                map_objects: 0,
                control_bar: Default::default(),
                player_templates: vec![],
            },
            true,
        )
    }
    pub(crate) fn playback() -> Playback {
        object_playback(vec![])
    }
    /// Synthetic: the attacking Ranger's shots become Fire cues for the sound host,
    /// and restart drops pending cues.
    #[test]
    fn ticks_collect_shot_cues() {
        let mut player = playback();
        for _ in 0..60 {
            player.single_step();
        }
        let fired = |p: &Playback| {
            p.cues
                .iter()
                .any(|c| matches!(c, crate::audio::Cue::Fire(s) if s.id == 91))
        };
        assert!(fired(&player), "{:?}", player.cues);
        player.restart();
        assert!(player.cues.is_empty());
    }
    #[test]
    fn object_hud_handles_paused_start_stop_and_restart_without_range_queries() {
        let mut player = object_playback(vec![rsage_sim::objects::MessageRecord {
            tick: 1,
            player: 1,
            message: rsage_sim::objects::Message::DoStop,
        }]);
        player.toggle_pause();
        let draw = |player: &Playback| {
            let checksum = player.world.checksum();
            let _ = crate::scene::draw(&crate::scene::Hud::idle(player));
            assert_eq!(player.world.checksum(), checksum);
        };
        assert!(player.world.range_queries().unwrap().is_empty());
        draw(&player);
        player.advance(Duration::from_secs(1));
        assert_eq!(player.world.tick(), 0);
        player.single_step();
        assert_eq!(player.world.range_queries().unwrap().len(), 1);
        draw(&player);
        player.single_step();
        assert!(player.world.range_queries().unwrap().is_empty());
        draw(&player);
        player.restart();
        assert!(player.world.range_queries().unwrap().is_empty());
        draw(&player);
    }
    #[test]
    fn pacing_pause_step_speed_restart_and_presentation_match_every_headless_tick() {
        let mut player = playback();
        let mut headless = player.world.clone();
        let mut expected = vec![];
        for _ in 0..player.tick_limit {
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
        assert!(player.finished());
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
    #[test]
    fn combat_indicators_follow_events_and_restart_without_mutating_world() {
        let mut player = playback();
        let start = crate::presentation::actors(&player);
        assert_eq!(start.iter().map(|a| a.id).collect::<Vec<_>>(), [91, 7, 42]);
        assert!(start.iter().all(|a| !a.shot_flash && !a.hit_flash));
        let mut headless = player.world.clone();
        while player.recent.is_empty() {
            player.single_step();
            headless.step(|_| {});
        }
        let event = player.recent.last().unwrap().clone();
        let shot = crate::presentation::actors(&player);
        assert!(
            shot.iter()
                .find(|a| a.id == event.source)
                .unwrap()
                .shot_flash
        );
        let hit = shot.iter().find(|a| a.id == event.target).unwrap();
        assert!(hit.hit_flash);
        assert_eq!(hit.health, event.health);
        player.advance(Duration::from_secs(10)); // single-step paused the host
        assert_eq!(crate::presentation::actors(&player), shot);
        while !player.finished() {
            player.single_step();
            headless.step(|_| {});
            let before = player.world.checksum();
            let shown = crate::presentation::actors(&player);
            for (shown, actual) in shown.iter().zip(player.world.actors()) {
                assert_eq!(
                    (shown.id, shown.health, shown.shots, shown.ammo),
                    (actual.id, actual.health, actual.shots, actual.ammo)
                );
                assert_eq!(shown.phase == "HEALTH ZERO", actual.health == 0.0);
            }
            assert_eq!(player.world.checksum(), before);
            assert_eq!(before, headless.checksum());
        }
        assert!(
            crate::presentation::actors(&player)
                .iter()
                .all(|a| !a.shot_flash && !a.hit_flash)
        );
        player.restart();
        assert_eq!(crate::presentation::actors(&player), start);
    }
}
