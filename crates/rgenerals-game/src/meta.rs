//! `MetaEventTranslator`: CommandMap.ini turns key transitions into meta events.

use rgenerals_scenario::templates::{MOD_ALT, MOD_CTRL, MOD_SHIFT, MetaMapRec};
use winit::keyboard::KeyCode;

/// The modifier state as `MappableKeyModState` bits.
pub fn modifiers(ctrl: bool, alt: bool, shift: bool) -> u8 {
    (if ctrl { MOD_CTRL } else { 0 })
        | (if alt { MOD_ALT } else { 0 })
        | (if shift { MOD_SHIFT } else { 0 })
}

/// A normal key transition: the first record (in TheMetaMap's order) usable in the
/// game whose key, modifiers and transition match. The caller drops autorepeats of
/// a matched key without sending the event, as the original eats them.
pub fn key(map: &[MetaMapRec], code: KeyCode, mods: u8, up: bool) -> Option<&str> {
    let name = key_name(code)?;
    map.iter()
        .find(|m| m.game && m.key == name && m.modifiers == mods && m.up == up)
        .map(|m| m.meta.as_str())
}

/// The special case of mods-only-changed: a `KEY_NONE` record whose UP transition
/// held the old modifiers or whose DOWN transition holds the new ones.
pub fn modifiers_changed(map: &[MetaMapRec], old: u8, new: u8) -> Option<&str> {
    if old == new {
        return None;
    }
    map.iter()
        .find(|m| {
            m.game
                && m.key == "KEY_NONE"
                && ((m.up && m.modifiers == old) || (!m.up && m.modifiers == new))
        })
        .map(|m| m.meta.as_str())
}

/// The trailing digit of a numbered meta event (`SELECT_TEAM3`, `VIEW_VIEW8`).
pub fn numbered(meta: &str, prefix: &str) -> Option<usize> {
    meta.strip_prefix(prefix)?.parse().ok()
}

/// `KeyNames`: the MappableKeyType name of a physical key.
pub fn key_name(code: KeyCode) -> Option<&'static str> {
    use KeyCode::*;
    Some(match code {
        Escape => "KEY_ESC",
        Backspace => "KEY_BACKSPACE",
        Enter => "KEY_ENTER",
        Space => "KEY_SPACE",
        Tab => "KEY_TAB",
        F1 => "KEY_F1",
        F2 => "KEY_F2",
        F3 => "KEY_F3",
        F4 => "KEY_F4",
        F5 => "KEY_F5",
        F6 => "KEY_F6",
        F7 => "KEY_F7",
        F8 => "KEY_F8",
        F9 => "KEY_F9",
        F10 => "KEY_F10",
        F11 => "KEY_F11",
        F12 => "KEY_F12",
        KeyA => "KEY_A",
        KeyB => "KEY_B",
        KeyC => "KEY_C",
        KeyD => "KEY_D",
        KeyE => "KEY_E",
        KeyF => "KEY_F",
        KeyG => "KEY_G",
        KeyH => "KEY_H",
        KeyI => "KEY_I",
        KeyJ => "KEY_J",
        KeyK => "KEY_K",
        KeyL => "KEY_L",
        KeyM => "KEY_M",
        KeyN => "KEY_N",
        KeyO => "KEY_O",
        KeyP => "KEY_P",
        KeyQ => "KEY_Q",
        KeyR => "KEY_R",
        KeyS => "KEY_S",
        KeyT => "KEY_T",
        KeyU => "KEY_U",
        KeyV => "KEY_V",
        KeyW => "KEY_W",
        KeyX => "KEY_X",
        KeyY => "KEY_Y",
        KeyZ => "KEY_Z",
        Digit1 => "KEY_1",
        Digit2 => "KEY_2",
        Digit3 => "KEY_3",
        Digit4 => "KEY_4",
        Digit5 => "KEY_5",
        Digit6 => "KEY_6",
        Digit7 => "KEY_7",
        Digit8 => "KEY_8",
        Digit9 => "KEY_9",
        Digit0 => "KEY_0",
        Numpad1 => "KEY_KP1",
        Numpad2 => "KEY_KP2",
        Numpad3 => "KEY_KP3",
        Numpad4 => "KEY_KP4",
        Numpad5 => "KEY_KP5",
        Numpad6 => "KEY_KP6",
        Numpad7 => "KEY_KP7",
        Numpad8 => "KEY_KP8",
        Numpad9 => "KEY_KP9",
        Numpad0 => "KEY_KP0",
        Minus => "KEY_MINUS",
        Equal => "KEY_EQUAL",
        BracketLeft => "KEY_LBRACKET",
        BracketRight => "KEY_RBRACKET",
        Semicolon => "KEY_SEMICOLON",
        Quote => "KEY_APOSTROPHE",
        Backquote => "KEY_TICK",
        Backslash => "KEY_BACKSLASH",
        Comma => "KEY_COMMA",
        Period => "KEY_PERIOD",
        Slash => "KEY_SLASH",
        ArrowUp => "KEY_UP",
        ArrowDown => "KEY_DOWN",
        ArrowLeft => "KEY_LEFT",
        ArrowRight => "KEY_RIGHT",
        Home => "KEY_HOME",
        End => "KEY_END",
        PageUp => "KEY_PGUP",
        PageDown => "KEY_PGDN",
        Insert => "KEY_INS",
        Delete => "KEY_DEL",
        NumpadDivide => "KEY_KPSLASH",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(meta: &str, key: &str, modifiers: u8, up: bool) -> MetaMapRec {
        MetaMapRec {
            meta: meta.into(),
            key: key.into(),
            up,
            modifiers,
            game: true,
            shell: false,
        }
    }

    /// Synthetic map: modifiers must match exactly, transitions pick DOWN or UP, and a
    /// modifier-only change sends the KEY_NONE records.
    #[test]
    fn meta_map_matches_key_modifiers_and_transition() {
        let map = [
            rec("SELECT_TEAM1", "KEY_1", 0, false),
            rec("CREATE_TEAM1", "KEY_1", MOD_CTRL, false),
            rec("BEGIN_CAMERA_ZOOM_IN", "KEY_KP8", 0, false),
            rec("END_CAMERA_ZOOM_IN", "KEY_KP8", 0, true),
            rec("BEGIN_FORCEATTACK", "KEY_NONE", MOD_CTRL, false),
            rec("END_FORCEATTACK", "KEY_NONE", MOD_CTRL, true),
        ];
        assert_eq!(key(&map, KeyCode::Digit1, 0, false), Some("SELECT_TEAM1"));
        assert_eq!(
            key(&map, KeyCode::Digit1, MOD_CTRL, false),
            Some("CREATE_TEAM1")
        );
        assert_eq!(
            key(&map, KeyCode::Digit1, MOD_CTRL | MOD_SHIFT, false),
            None
        );
        assert_eq!(key(&map, KeyCode::Digit1, 0, true), None);
        assert_eq!(
            key(&map, KeyCode::Numpad8, 0, true),
            Some("END_CAMERA_ZOOM_IN")
        );
        assert_eq!(
            modifiers_changed(&map, 0, MOD_CTRL),
            Some("BEGIN_FORCEATTACK")
        );
        assert_eq!(
            modifiers_changed(&map, MOD_CTRL, 0),
            Some("END_FORCEATTACK")
        );
        assert_eq!(numbered("SELECT_TEAM1", "SELECT_TEAM"), Some(1));
    }
}
