//! Read-only combat indicators. No display placement enters World or its checksum.
use crate::playback::Playback;

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct ActorView {
    pub id: u32,
    pub player: u32,
    pub health: f32,
    pub shots: u32,
    pub ammo: u32,
    pub phase: &'static str,
    pub shot_flash: bool,
    pub hit_flash: bool,
    pub position: Option<[f32; 3]>,
    pub within_range: Option<bool>,
}
pub fn actors(player: &Playback) -> Vec<ActorView> {
    let states = player.world.attack_states();
    let queries = player.world.range_queries();
    player
        .world
        .actors()
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let recent = |source: bool| {
                player.recent.iter().any(|e| {
                    player.world.tick().saturating_sub(e.tick) <= 4
                        && if source {
                            e.source == a.id
                        } else {
                            e.target == a.id
                        }
                })
            };
            ActorView {
                position: player.world.positions().map(|p| p[i]),
                within_range: queries
                    .as_ref()
                    .and_then(|q| q.iter().find(|q| q.source == a.id).map(|q| q.within_range)),
                id: a.id,
                player: a.player,
                health: a.health,
                shots: a.shots,
                ammo: a.ammo,
                phase: if a.health == 0.0 {
                    "HEALTH ZERO"
                } else if let Some(s) = &states {
                    if s[i].firing {
                        "FIRE"
                    } else if s[i].aiming {
                        "AIM"
                    } else {
                        "IDLE"
                    }
                } else {
                    "WEAPON PROBE"
                },
                shot_flash: recent(true),
                hit_flash: recent(false),
            }
        })
        .collect()
}
pub fn color(actor: &ActorView, index: usize) -> [f32; 3] {
    if actor.health == 0.0 {
        [0.32, 0.34, 0.36]
    } else if actor.hit_flash {
        [1.0, 0.8, 0.25]
    } else if actor.shot_flash {
        [0.95, 0.95, 0.8]
    } else if index == 0 {
        [0.25, 0.65, 1.0]
    } else {
        [0.95, 0.3, 0.2]
    }
}
