//! Client tracks for object condition inputs and legacy shot-event probe previews.
//! Full original Drawable model-condition matching remains unimplemented.
use rsage_assets::{Error, Result, w3d::animation::advance_loop};

#[derive(Clone, Copy)]
pub struct Config {
    pub idle_fps: u32,
    pub idle_frames: u32,
    pub fire_fps: u32,
    pub fire_frames: u32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: u32,
    pub firing: bool,
    pub frame: f32,
    last_shot: Option<u32>,
}
pub struct Binding {
    pub tracks: Vec<Track>,
    config: Config,
}
impl Binding {
    pub fn new(ids: impl Iterator<Item = u32>, config: Config) -> Self {
        Self {
            tracks: ids
                .map(|id| Track {
                    id,
                    firing: false,
                    frame: 0.0,
                    last_shot: None,
                })
                .collect(),
            config,
        }
    }
    pub fn reset(&mut self) {
        for track in &mut self.tracks {
            track.firing = false;
            track.frame = 0.0;
            track.last_shot = None;
        }
    }
    /// Tracks follow presented actors; `actors` gives each condition's actor.
    pub fn step_conditions(
        &mut self,
        actors: &[rsage_sim::Actor],
        conditions: &[rsage_sim::objects::Conditions],
    ) {
        assert_eq!(actors.len(), conditions.len());
        let tracked = actors
            .iter()
            .zip(conditions)
            .filter(|(a, _)| crate::presentation::presented(a));
        for (track, (actor, condition)) in self.tracks.iter_mut().zip(tracked) {
            assert_eq!(track.id, actor.id);
            let firing = condition.using_primary;
            if firing != track.firing {
                track.frame = 0.0;
            } else {
                let (fps, frames) = if firing {
                    (self.config.fire_fps, self.config.fire_frames)
                } else {
                    (self.config.idle_fps, self.config.idle_frames)
                };
                track.frame = advance_loop(track.frame, fps as f32 / 30.0, frames);
            }
            track.firing = firing;
        }
    }
    pub fn step(&mut self, tick: u32, actors: &[rsage_sim::Actor], shots: &[u32]) {
        let hold = (self.config.fire_frames * 30).div_ceil(self.config.fire_fps);
        let tracked = actors.iter().filter(|a| crate::presentation::presented(a));
        for (track, actor) in self.tracks.iter_mut().zip(tracked) {
            assert_eq!(track.id, actor.id);
            if shots.contains(&actor.id) {
                track.last_shot = Some(tick);
            }
            let firing =
                actor.health > 0.0 && track.last_shot.is_some_and(|last| tick - last < hold);
            if track.firing != firing {
                track.frame = 0.0;
            } else {
                let (fps, frames) = if firing {
                    (self.config.fire_fps, self.config.fire_frames)
                } else {
                    (self.config.idle_fps, self.config.idle_frames)
                };
                track.frame = advance_loop(track.frame, fps as f32 / 30.0, frames);
            }
            track.firing = firing;
        }
    }
}

/// Read the shared typed template; no second INI parser in the viewer.
pub fn resolve(draw: &rsage_sim::objects::DrawData, model: &str) -> Result<String> {
    if !draw.model.eq_ignore_ascii_case(model) || draw.primary_mode.as_deref() != Some("LOOP") {
        return Err(Error(
            "rifle preview requires Ranger model and primary LOOP condition".into(),
        ));
    }
    let name = draw
        .primary_animation
        .as_ref()
        .and_then(|s| s.split_once('.').map(|(_, a)| a))
        .filter(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
        .ok_or_else(|| Error("missing/unsupported primary animation".into()))?;
    Ok(format!("art/w3d/{}.w3d", name.to_ascii_lowercase()))
}
#[derive(Clone, serde::Serialize)]
pub struct PoseReport {
    pub id: u32,
    pub clip: String,
    pub firing: bool,
    pub requested_frame: f32,
    pub sampled_frame: i32,
    pub geometry_sha256: String,
    pub vertex_offset: u32,
}
#[derive(serde::Serialize)]
pub struct TickReport {
    pub tick: u32,
    pub actors: Vec<PoseReport>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shot_window_is_per_actor_continuous_and_returns_to_idle_after_gap_or_death() {
        let mut actors = vec![
            rsage_sim::Actor {
                id: 41,
                player: 1,
                health: 10.0,
                ammo: 1,
                ready_at: 0,
                target: None,
                shots: 0,
                death_tick: None,
            },
            rsage_sim::Actor {
                id: 99,
                player: 2,
                health: 10.0,
                ammo: 1,
                ready_at: 0,
                target: None,
                shots: 0,
                death_tick: None,
            },
        ];
        let mut binding = Binding::new(
            actors.iter().map(|a| a.id),
            Config {
                idle_fps: 30,
                idle_frames: 168,
                fire_fps: 30,
                fire_frames: 6,
            },
        );
        binding.step(1, &actors, &[41]);
        assert!(binding.tracks[0].firing);
        assert!(!binding.tracks[1].firing);
        assert_eq!(binding.tracks[0].frame, 0.0);
        for tick in 2..=4 {
            binding.step(tick, &actors, if tick == 4 { &[41] } else { &[] });
        }
        assert_eq!(binding.tracks[0].frame, 3.0); // next bullet must not restart LOOP
        for tick in 5..=10 {
            binding.step(tick, &actors, &[]);
        }
        assert!(!binding.tracks[0].firing);
        assert_eq!(binding.tracks[0].frame, 0.0);
        binding.step(11, &actors, &[99]);
        assert!(binding.tracks[1].firing);
        actors[1].health = 0.0;
        binding.step(12, &actors, &[]);
        assert!(!binding.tracks[1].firing);
        binding.reset();
        assert!(binding.tracks.iter().all(|t| !t.firing && t.frame == 0.0));
    }
    #[test]
    fn shared_draw_data_resolves_and_rejects_other_modes_and_models() {
        let mut draw = rsage_sim::objects::DrawData {
            model: "AIRngr_SKN".into(),
            primary_animation: Some("AIRngr_SKL.AIRngr_ATA".into()),
            primary_mode: Some("LOOP".into()),
        };
        assert_eq!(
            resolve(&draw, "AIRNGR_SKN").unwrap(),
            "art/w3d/airngr_ata.w3d"
        );
        assert!(resolve(&draw, "Other").is_err());
        draw.primary_mode = Some("ONCE".into());
        assert!(resolve(&draw, "AIRngr_SKN").is_err());
    }
}
