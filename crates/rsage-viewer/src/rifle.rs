//! Shot-event preview binding, not the original Drawable model-condition system.
use rsage_assets::{Error, Result, ini, vfs::VirtualFileSystem, w3d::animation::advance_loop};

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
    pub fn step(&mut self, tick: u32, actors: &[rsage_sim::Actor], shots: &[u32]) {
        let hold = (self.config.fire_frames * 30).div_ceil(self.config.fire_fps);
        for (track, actor) in self.tracks.iter_mut().zip(actors) {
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

/// Resolve only the first Ranger W3D draw's plain primary-weapon condition.
/// This explicit inspection does not implement condition matching/inheritance.
pub fn resolve(vfs: &VirtualFileSystem, model: &str) -> Result<String> {
    resolve_bytes(&vfs.read("data/ini/object/americainfantry.ini")?, model)
}
fn resolve_bytes(bytes: &[u8], model: &str) -> Result<String> {
    let lines = ini::lines(bytes, "AmericaInfantry.ini")?;
    let tokens: Vec<Vec<&str>> = lines
        .iter()
        .map(|l| ini::Tokens::new(&l.text).collect())
        .collect();
    let object = tokens
        .iter()
        .position(|t| {
            t.len() == 2
                && t[0].eq_ignore_ascii_case("Object")
                && t[1].eq_ignore_ascii_case("AmericaInfantryRanger")
        })
        .ok_or_else(|| Error("rifle preview requires AmericaInfantryRanger".into()))?;
    let draw = tokens[object + 1..]
        .iter()
        .position(|t| t.first().is_some_and(|v| v.eq_ignore_ascii_case("Draw")))
        .map(|i| i + object + 1)
        .ok_or_else(|| Error("missing Ranger draw".into()))?;
    if tokens[draw].get(1) != Some(&"W3DModelDraw") {
        return Err(Error("unsupported Ranger draw".into()));
    }
    let mut state = "";
    let mut default_model = None;
    let mut animation = None;
    let mut mode = None;
    for t in &tokens[draw + 1..] {
        if t.is_empty() {
            continue;
        }
        match t[0] {
            "DefaultConditionState" => state = "default",
            "ConditionState" | "TransitionState" => {
                state = if t.len() == 2 && t[0] == "ConditionState" && t[1] == "USING_WEAPON_A" {
                    "fire"
                } else {
                    "other"
                };
            }
            "End" => {
                if state.is_empty() {
                    break;
                }
                state = "";
            }
            "Model" if state == "default" && t.len() == 2 => default_model = Some(t[1]),
            "Animation" if state == "fire" => {
                if t.len() != 2 || animation.is_some() {
                    return Err(Error("unsupported rifle animation selection".into()));
                }
                animation = Some(t[1]);
            }
            "AnimationMode" if state == "fire" && t.len() == 2 => mode = Some(t[1]),
            _ => {}
        }
    }
    if !default_model.is_some_and(|m| m.eq_ignore_ascii_case(model)) || mode != Some("LOOP") {
        return Err(Error(
            "rifle preview requires stock Ranger model and primary LOOP condition".into(),
        ));
    }
    let name = animation
        .and_then(|s| s.split_once('.').map(|(_, a)| a))
        .filter(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
        .ok_or_else(|| Error("missing/unsupported rifle animation name".into()))?;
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
    fn stock_condition_subset_resolves_and_rejects_other_modes_and_models() {
        let input = b"Object AmericaInfantryRanger\nDraw = W3DModelDraw X\nDefaultConditionState\nModel = AIRngr_SKN\nEnd\nConditionState = USING_WEAPON_A\nAnimation = AIRngr_SKL.AIRngr_ATA\nAnimationMode = LOOP\nEnd\nEnd\nEnd\n";
        assert_eq!(
            resolve_bytes(input, "AIRNGR_SKN").unwrap(),
            "art/w3d/airngr_ata.w3d"
        );
        assert!(resolve_bytes(input, "Other").is_err());
        assert!(
            resolve_bytes(
                &String::from_utf8_lossy(input)
                    .replace("LOOP", "ONCE")
                    .into_bytes(),
                "AIRngr_SKN"
            )
            .is_err()
        );
    }
}
