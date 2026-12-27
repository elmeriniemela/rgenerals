//! Stock Win32Mouse cursor resources, including ANI timing and CUR hotspots.
mod ani;
use crate::{input, playback::Playback};
use rgenerals_assets::{data::Value, vfs::VirtualFileSystem};
use rgenerals_scenario::templates::ControlBar;
use std::{collections::BTreeMap, time::Instant};
use winit::{
    event_loop::ActiveEventLoop,
    window::{CustomCursor, CustomCursorSource, Window},
};

struct Cursor {
    sources: Vec<CustomCursorSource>,
    native: Vec<CustomCursor>,
    steps: Vec<(usize, u32)>,
}
impl Cursor {
    fn frame(&self, seconds: f64) -> usize {
        let duration: u64 = self.steps.iter().map(|s| u64::from(s.1)).sum();
        let mut time = (seconds * 60.0) as u64 % duration;
        for &(frame, rate) in &self.steps {
            if time < u64::from(rate) {
                return frame;
            }
            time -= u64::from(rate);
        }
        unreachable!()
    }
}
#[derive(Default)]
pub struct Bank {
    cursors: BTreeMap<String, Cursor>,
    current: Option<(String, usize, Instant)>,
}
impl Bank {
    #[cfg(test)]
    pub fn contains(&self, name: &str) -> bool {
        self.cursors.contains_key(name)
    }
    /// CPU-only resource decoding and validation; creates no window.
    pub fn load(bar: &ControlBar, vfs: &VirtualFileSystem) -> Result<Self, String> {
        let mut bank = Self::default();
        for (name, fields) in &bar.cursors {
            let value = |key| {
                fields
                    .iter()
                    .rev()
                    .find(|e| e.token == key)
                    .map(|e| &e.value)
            };
            let Some(texture) = value("Texture").and_then(Value::str) else {
                continue;
            };
            let directions = match value("Directions") {
                Some(Value::Int(n)) => *n,
                _ => 1,
            };
            if !(1..=8).contains(&directions) {
                return Err(format!("cursor {name}: unsupported direction count"));
            }
            for direction in 0..directions {
                let suffix = if directions == 1 {
                    String::new()
                } else {
                    direction.to_string()
                };
                let path = format!("data/cursors/{texture}{suffix}.ani");
                let bytes = vfs.read(&path).map_err(|e| format!("cursor {name}: {e}"))?;
                let animation = ani::decode(&bytes).map_err(|e| format!("cursor {name}: {e}"))?;
                let mut sources = Vec::new();
                for frame in animation.frames {
                    sources.push(
                        CustomCursor::from_rgba(
                            frame.rgba,
                            frame.width,
                            frame.height,
                            frame.hotspot[0],
                            frame.hotspot[1],
                        )
                        .map_err(|e| format!("cursor {name}: {e}"))?,
                    );
                }
                bank.cursors.insert(
                    if direction == 0 {
                        name.clone()
                    } else {
                        format!("{name}{direction}")
                    },
                    Cursor {
                        sources,
                        native: vec![],
                        steps: animation.steps,
                    },
                );
            }
        }
        Ok(bank)
    }
    pub fn install(&mut self, event_loop: &ActiveEventLoop) {
        for cursor in self.cursors.values_mut() {
            cursor.native.extend(
                std::mem::take(&mut cursor.sources)
                    .into_iter()
                    .map(|source| event_loop.create_custom_cursor(source)),
            );
        }
        self.current = None;
    }
    /// The current cursor has no resource, so the pointer is hidden.
    pub fn resourceless(&self) -> bool {
        self.current.as_ref().is_some_and(|c| c.0.is_empty())
    }
    pub fn set(&mut self, window: &Window, name: &str) {
        // No hint message: InGameUI leaves the cursor unchanged.
        if name.is_empty() && self.current.is_some() {
            return;
        }
        // Win32Mouse::setCursor: a cursor without a resource (Mouse.ini defines no
        // Build or InvalidBuild) is SetCursor(NULL), so placing hides the pointer.
        let Some(cursor) = self.cursors.get(name) else {
            if !name.is_empty() {
                self.current = Some((String::new(), 0, Instant::now()));
            }
            return;
        };
        let now = Instant::now();
        let changed = self.current.as_ref().is_none_or(|(old, _, _)| old != name);
        let start = if changed {
            now
        } else {
            self.current.as_ref().unwrap().2
        };
        let frame = cursor.frame(now.duration_since(start).as_secs_f64());
        if changed
            || self
                .current
                .as_ref()
                .is_some_and(|(_, old, _)| *old != frame)
        {
            if let Some(image) = cursor.native.get(frame) {
                window.set_cursor(image.clone());
            }
            self.current = Some((name.into(), frame, start));
        }
    }
}

/// Use the same context evaluation as a right click, and the pending left-click mode.
pub fn name<'a>(
    player: &'a Playback,
    mode: &input::Mode,
    pick: Option<input::Pick>,
    ctrl: bool,
    alt: bool,
) -> &'a str {
    use input::{Mode, Pick};
    match mode {
        Mode::AttackMove => return "AttackMove",
        Mode::Rally(_) => return "SetRallyPoint",
        Mode::Beacon => {
            let name = (player.control_bar.button_cursors.get("Command_PlaceBeacon"))
                .map_or("", |(ok, _)| ok.as_str());
            return if name.is_empty() { "PlaceBeacon" } else { name };
        }
        Mode::Guard(_) => return "Target",
        Mode::CombatDrop | Mode::Enter(_) => return "EnterAggressive",
        Mode::Power { button, .. } => {
            // InGameUI MOUSEMODE_GUI_COMMAND: the pending button's CursorName for a
            // valid hint, else its InvalidCursorName; an unnamed cursor is CROSS.
            let valid = input::mode_message(player, mode, pick).is_some();
            let name = player
                .control_bar
                .button_cursors
                .get(button)
                .map(|(ok, bad)| if valid { ok } else { bad })
                .map_or("", String::as_str);
            return if name.is_empty() { "Target" } else { name };
        }
        Mode::Weapon { .. } => {
            return if input::mode_message(player, mode, pick).is_some() {
                "Target"
            } else {
                "GenericInvalid"
            };
        }
        // MOUSEMODE_BUILD_PLACE: a move hint is Build, an attack hint InvalidBuild;
        // the others leave the cursor as it was.
        Mode::Place { .. } => {
            use input::Hint;
            return match input::context(player, pick).map(|c| c.hint) {
                Some(Hint::AttackObject | Hint::AttackAfterMoving) => "InvalidBuild",
                Some(Hint::MoveTo) => "Build",
                _ => "",
            };
        }
        Mode::Normal => {}
    }
    if pick.is_none() {
        return "Arrow";
    }
    if !input::selection(player).is_empty() {
        if ctrl {
            // InGameUI's force attack hints; without one the cursor stays as it was.
            return match input::force_attack_hint(player, pick) {
                Some(true) if matches!(pick, Some(Pick::Actor(_))) => "ForceAttackObj",
                Some(true) => "ForceAttackGround",
                Some(false) => "GenericInvalid",
                None => "",
            };
        }
        let own = |pick: Option<Pick>| matches!(pick, Some(Pick::Actor(id)) if player.world.core().object(id).is_some_and(|o| Some(o.actor.player) == player.local));
        use input::Hint;
        match input::context(player, pick).map(|c| c.hint) {
            Some(Hint::AttackObject) => return "AttackObj",
            Some(Hint::AttackAfterMoving) => return "OutRange",
            Some(Hint::ImpossibleAttack | Hint::Invalid) => return "GenericInvalid",
            Some(Hint::MoveTo) if alt => return "Waypoint",
            // Friendly selectable objects retain selection feedback.
            Some(Hint::MoveTo) if !own(pick) => return "Move",
            Some(Hint::Salvage) => return "Move",
            Some(Hint::SetRallyPoint) => return "SetRallyPoint",
            Some(Hint::DoRepair) => return "DoRepair",
            Some(Hint::ResumeConstruction) => return "ResumeConstruction",
            Some(Hint::GetRepaired) => return "GetRepaired",
            Some(Hint::GetHealed) => return "GetHealed",
            Some(Hint::Enter) => return "EnterFriendly",
            Some(Hint::EnterAggressively) => return "EnterAggressive",
            Some(Hint::CaptureBuilding) => return "CaptureBuilding",
            Some(Hint::Hack) => return "Hack",
            Some(Hint::Dock) => return "Dock",
            Some(Hint::OverrideDestination) => return "ParticleUplinkCannon",
            _ => {}
        }
    }
    if let Some(Pick::Actor(id)) = pick
        && player
            .world
            .core()
            .object(id)
            .is_some_and(|o| Some(o.actor.player) == player.local)
    {
        "Select"
    } else {
        "Arrow"
    }
}

/// Win32 directional resources start right and continue clockwise.
pub fn scroll(amount: [f32; 2]) -> &'static str {
    // W3DMouse::setCursorDirection: frame 0 points right, then clockwise.
    const FRAMES: [&str; 8] = [
        "Scroll", "Scroll1", "Scroll2", "Scroll3", "Scroll4", "Scroll5", "Scroll6", "Scroll7",
    ];
    if amount == [0.0; 2] {
        return FRAMES[0];
    }
    let theta = amount[1].atan2(amount[0]).rem_euclid(std::f32::consts::TAU);
    let frame = (theta / (std::f32::consts::TAU / 8.0) + 0.5) as usize;
    FRAMES[frame % 8]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn context_and_pending_command_cursors() {
        let mut p = crate::playback::tests::playback();
        p.single_step();
        let ground = Some(input::Pick::Ground([1000.0, 1350.0, 0.0]));
        assert_eq!(name(&p, &input::Mode::Normal, ground, false, false), "Move");
        assert_eq!(
            name(
                &p,
                &input::Mode::Normal,
                Some(input::Pick::Actor(7)),
                false,
                false
            ),
            "AttackObj"
        );
        assert_eq!(
            name(
                &p,
                &input::Mode::Normal,
                Some(input::Pick::Actor(91)),
                false,
                false
            ),
            "Select"
        );
        assert_eq!(
            name(&p, &input::Mode::AttackMove, ground, false, false),
            "AttackMove"
        );
        assert_eq!(
            name(&p, &input::Mode::Normal, ground, true, false),
            "ForceAttackGround"
        );
        assert_eq!(
            name(
                &p,
                &input::Mode::Normal,
                Some(input::Pick::Actor(7)),
                true,
                false
            ),
            "ForceAttackObj"
        );
        assert_eq!(scroll([1.0, 0.0]), "Scroll");
        assert_eq!(scroll([0.0, 1.0]), "Scroll2");
        assert_eq!(scroll([-1.0, -1.0]), "Scroll5");
    }
    #[test]
    fn installed_ani_pixels_hotspots_sequence_and_bounds() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let bytes = vfs.read("data/cursors/sccpointer.ani").unwrap();
        let pointer = ani::decode(&bytes).unwrap();
        assert_eq!(pointer.frames.len(), 1);
        assert_eq!(pointer.frames[0].hotspot, [13, 13]);
        assert_eq!(
            (pointer.frames[0].width, pointer.frames[0].height),
            (32, 32)
        );
        assert!(
            pointer.frames[0]
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[3] == 0)
        );
        assert!(
            pointer.frames[0]
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[3] == 255)
        );
        for len in 0..bytes.len() {
            assert!(ani::decode(&bytes[..len]).is_err(), "truncated at {len}");
        }
        let movement = ani::decode(&vfs.read("data/cursors/sccmove.ani").unwrap()).unwrap();
        assert_eq!(movement.frames.len(), 7);
        assert_eq!(
            movement.steps,
            (0..=6)
                .chain((1..=5).rev())
                .map(|f| (f, 4))
                .collect::<Vec<_>>()
        );
        let c = Cursor {
            sources: vec![],
            native: vec![],
            steps: movement.steps,
        };
        assert_eq!(c.frame(0.0), 0);
        assert_eq!(c.frame(4.0 / 60.0), 1);
        assert_eq!(c.frame(48.0 / 60.0), 0);
    }
}
