//! Sandbox input: mouse picks become original GameMessages queued on the shared
//! world's current frame. Picking is presentation; only the messages reach the core.
use crate::playback::Playback;
use crate::terrain::View;
use rsage_sim::objects::{Message, MessageRecord};
use std::path::{Path, PathBuf};

/// Pick tolerance around a presented actor's model origin (view units).
const PICK_RADIUS: f32 = 8.0;
const PICK_BELOW: f32 = 4.0;
const PICK_ABOVE: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Button {
    /// Left click: select one of the local player's units.
    Select,
    /// Shift-left click: add a local unit to the selection.
    AddSelect,
    /// Right click: move to ground or attack an enemy unit.
    Command,
    /// Ctrl-right click: attack-move to the ground point.
    AttackMove,
    /// Alt-right click: guard the ground point.
    Guard,
    /// Delete key: sell the selected structures.
    Sell,
    /// Stop key.
    Stop,
}
/// Test input script entry, applied before frame `tick` runs. Clicks name a game
/// XY point; its ground point is projected through the camera and picked like a mouse
/// click, so scripts exercise the same projection, picking and message path.
#[cfg(test)]
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scripted {
    pub tick: u32,
    pub button: Button,
    #[serde(default)]
    pub at: Option<[f32; 2]>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pick {
    Actor(u32),
    /// Game-space terrain point.
    Ground([f32; 3]),
}

/// The nearest living presented actor under the cursor, else the logical terrain.
pub fn pick(view: &View, player: &Playback, cursor: [f32; 2]) -> Option<Pick> {
    let (eye, dir) = view.camera.ray(cursor);
    let mut best: Option<(f32, u32)> = None;
    let actors = crate::presentation::actors(player);
    for (actor, instance) in actors.iter().zip(view.instances(player)) {
        let p = instance.position;
        let a = dir[0] * dir[0] + dir[2] * dir[2];
        if actor.health == 0.0 || a == 0.0 {
            continue;
        }
        // Closest approach of the ray to the actor's vertical axis.
        let (ox, oz) = (eye[0] - p[0], eye[2] - p[2]);
        let t = -(ox * dir[0] + oz * dir[2]) / a;
        let (cx, cz, y) = (ox + dir[0] * t, oz + dir[2] * t, eye[1] + dir[1] * t);
        if t > 0.0
            && cx * cx + cz * cz <= PICK_RADIUS * PICK_RADIUS
            && (p[1] - PICK_BELOW..=p[1] + PICK_ABOVE).contains(&y)
            && best.is_none_or(|(b, _)| t < b)
        {
            best = Some((t, actor.id));
        }
    }
    if let Some((_, id)) = best {
        return Some(Pick::Actor(id));
    }
    // March the ray in ~2-unit steps until it passes below the logical ground, then
    // bisect. View XYZ is game X, height, game Y.
    let terrain = player.world.core()?.terrain()?;
    let above = |t: f32| {
        let q: [f32; 3] = std::array::from_fn(|i| eye[i] + dir[i] * t);
        terrain.sample(q[0], q[2]).ok().map(|s| q[1] - s.height)
    };
    let length = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    let step = 2.0 / length;
    let (mut lo, mut t) = (None, 0.0);
    while t < 50_000.0 / length {
        match above(t) {
            Some(h) if h <= 0.0 => {
                let mut lo = lo?;
                let mut hi = t;
                for _ in 0..24 {
                    let mid = (lo + hi) * 0.5;
                    if above(mid).is_some_and(|h| h > 0.0) {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let q: [f32; 3] = std::array::from_fn(|i| eye[i] + dir[i] * hi);
                let ground = terrain.sample(q[0], q[2]).ok()?.height;
                return Some(Pick::Ground([q[0], q[2], ground]));
            }
            Some(_) => lo = Some(t),
            None => lo = None,
        }
        t += step;
    }
    None
}

/// The human player: the owner of the first presented actor.
pub fn local_player(player: &Playback) -> Option<u32> {
    crate::presentation::actors(player)
        .first()
        .map(|a| a.player)
}

/// Turn a button press on `pick` into a GameMessage on the current frame.
pub fn press(
    player: &mut Playback,
    button: Button,
    pick: Option<Pick>,
) -> Result<Option<MessageRecord>, String> {
    let local = local_player(player).ok_or("no presented player")?;
    let core = player.world.core().ok_or("input needs an object world")?;
    let owner = |id| core.object(id).map(|o| o.actor.player);
    let selected = !core.selection(local).is_empty();
    let message = match (button, pick) {
        (Button::Select | Button::AddSelect, Some(Pick::Actor(id))) if owner(id) == Some(local) => {
            Message::CreateSelectedGroup {
                new_group: button == Button::Select,
                objects: vec![id],
            }
        }
        (Button::Command, Some(Pick::Actor(id))) if selected && owner(id) != Some(local) => {
            Message::DoAttackObject { target: id }
        }
        (Button::Command, Some(Pick::Actor(id))) if selected && owner(id) == Some(local) => {
            Message::DoRepair { target: id }
        }
        (Button::Command, Some(Pick::Ground(position))) if selected => {
            Message::DoMoveTo { position }
        }
        (Button::AttackMove, Some(Pick::Ground(position))) if selected => {
            Message::DoAttackMoveTo { position }
        }
        (Button::Guard, Some(Pick::Ground(position))) if selected => {
            Message::DoGuardPosition { position, mode: 0 }
        }
        (Button::Sell, _) if selected => Message::Sell,
        (Button::Stop, _) if selected => Message::DoStop,
        _ => return Ok(None),
    };
    let record = MessageRecord {
        tick: player.world.tick(),
        player: local,
        message,
    };
    player
        .world
        .core_mut()
        .unwrap()
        .queue_message(record.clone())?;
    Ok(Some(record))
}

/// Apply a scripted entry: project its ground point, pick and press.
#[cfg(test)]
pub fn script(view: &View, player: &mut Playback, entry: &Scripted) -> Result<(), String> {
    let pick = match entry.at {
        Some([x, y]) => {
            let terrain = player.world.core().and_then(|c| c.terrain());
            let ground = terrain.ok_or("input needs terrain")?.sample(x, y)?.height;
            let cursor = view
                .camera
                .project([x, ground, y])
                .ok_or("scripted point is behind the camera")?;
            pick(view, player, cursor)
        }
        None => None,
    };
    press(player, entry.button, pick)?;
    Ok(())
}

/// Write the source scenario with the session's full command list; `rsage sim run`
/// replays it to the same checksums.
pub fn export(source: &Path, player: &Playback, output: &Path) -> Result<PathBuf, String> {
    let core = player.world.core().ok_or("export needs an object world")?;
    let bytes = std::fs::read(source).map_err(|e| e.to_string())?;
    let mut scenario: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    scenario["messages"] = serde_json::to_value(core.messages()).map_err(|e| e.to_string())?;
    // A recorded session has its own outcome; the source's review contract no longer applies.
    if let Some(object) = scenario.as_object_mut() {
        object.remove("review");
        object.remove("expect");
    }
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&scenario).map_err(|e| e.to_string())?;
    std::fs::write(output, text + "\n").map_err(|e| e.to_string())?;
    Ok(output.to_path_buf())
}
