//! InGameUI's text over the tactical view: the message lines (`addMessageText`,
//! `update`'s fade, `postDraw`), the superweapon countdowns (`addSuperweapon`,
//! `postDraw`) and floating text (`addFloatingText`, `updateFloatingText`,
//! `drawFloatingText`), the scripts' military subtitle (`militarySubtitle`), named
//! timers (`addNamedTimer`) and popup message (`popupMessage`), plus the scripts'
//! Display cinematic text, movies, drawable emoticons and forced selections for the
//! host. Presentation only; nothing feeds back into the world but the popup's pause
//! and a forced selection, which the host applies.
use std::collections::BTreeSet;

use rgenerals_scenario::templates::ControlBar;
use rgenerals_sim::objects::{Notice, World};
use rgenerals_sim::scripts::UiRequest;

/// `InGameUI::MAX_UI_MESSAGES`.
pub const MAX_UI_MESSAGES: usize = 6;
/// `DEFAULT_FLOATING_TEXT_TIMEOUT` (a third of a second).
const DEFAULT_FLOATING_TEXT_TIMEOUT: u32 = 10;

/// One `UIMessage`: its text, color (whose alpha fades) and logic frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub color: [u8; 4],
    pub timestamp: u32,
}
/// One `FloatingTextData`.
#[derive(Debug, Clone, PartialEq)]
pub struct Floating {
    pub text: String,
    pub color: [u8; 4],
    pub position: [f32; 3],
    /// `m_frameCount`: logic frames it has risen.
    pub frames: u32,
    /// `m_frameTimeOut`: the frame its fade starts after.
    pub timeout: u32,
}
/// One `SuperweaponInfo` and its display strings' state.
#[derive(Debug, Clone, PartialEq)]
pub struct Timer {
    pub player: u32,
    pub power: String,
    pub id: u32,
    /// `m_hiddenByScience`: the power's RequiredScience was missing when it was added,
    /// and nothing clears it (as the original's comment admits).
    pub hidden: bool,
    /// `m_hiddenByScript` (NAMED_HIDE/SHOW_SPECIAL_POWER_DISPLAY).
    pub script_hidden: bool,
    /// `m_timestamp` (-1 before the first draw) and `m_ready`.
    timestamp: i64,
    ready: bool,
    /// The ready font (bold) is set.
    pub bold: bool,
    pub name: String,
    pub time: String,
    pub color: [u8; 4],
}

/// One `WorldAnimationData` (always WORLD_ANIM_FADE_ON_EXPIRE in the stock callers).
#[derive(Debug, Clone, PartialEq)]
pub struct WorldAnimation {
    pub animation: String,
    /// The frame it was added (its Anim2D's first frame) and `m_expireFrame`.
    pub start: u32,
    pub expire: u32,
    pub position: [f32; 3],
    pub rise: f32,
}
/// `MAX_SUBTITLE_LINES`.
const MAX_SUBTITLE_LINES: usize = 4;
/// `MilitarySubtitleData`: the label's text typed a letter at a time.
#[derive(Debug, Clone, PartialEq)]
pub struct Caption {
    text: Vec<char>,
    index: usize,
    /// The display strings typed so far; the first is in the title font.
    pub lines: Vec<String>,
    /// The logic frame its fade starts after.
    lifetime: u32,
    /// The blinking block after the last letter.
    pub block_drawn: bool,
    block_begin: u32,
    increment_on: u32,
    pub color: [u8; 4],
}
/// One drawn named timer (`NamedTimerInfo`'s display string).
#[derive(Debug, Clone, PartialEq)]
pub struct NamedLine {
    pub counter: String,
    pub text: String,
    /// The ready font (a countdown at 0:00), else the normal one.
    pub ready: bool,
    pub color: [u8; 4],
    /// `timestamp`: the seconds (or count) the text was formatted for; -1 when new.
    timestamp: i32,
}
/// `PopupMessageData`: the translated message, its corner in percent of the screen,
/// its width in pixels (at least 50) and whether it pauses the game.
#[derive(Debug, Clone, PartialEq)]
pub struct Popup {
    pub message: String,
    pub at: [i32; 2],
    pub width: i32,
    pub color: [u8; 4],
    pub pause: bool,
}
/// `FRAMES_BEFORE_EXPIRE_TO_FADE`.
pub const FRAMES_BEFORE_EXPIRE_TO_FADE: u32 = 30;
/// InGameUI's client-side text state.
#[derive(Debug, Clone, Default)]
pub struct InGameUi {
    /// `m_uiMessages`: slot 0 is the newest; removing a faded message leaves its slot
    /// empty.
    pub lines: [Option<Line>; MAX_UI_MESSAGES],
    /// `m_floatingTextList`, newest first.
    pub floating: Vec<Floating>,
    /// `m_worldAnimationList`, newest first.
    pub world_animations: Vec<WorldAnimation>,
    /// `m_superweapons` in registration order.
    pub timers: Vec<Timer>,
    /// The timers the last `superweapons` pass draws, in drawing order.
    pub shown: Vec<usize>,
    /// `m_superweaponUsedFlashColor` and `m_superweaponLastFlashFrame`.
    flash: (bool, u32),
    /// VictoryConditions' `m_isDefeated`.
    defeated: BTreeSet<u32>,
    /// Interface sounds the host plays (`GUIMessageReceived` with a defeat).
    pub sounds: Vec<&'static str>,
    /// GameClientRandomValue's state for the deposit jitter.
    seed: u32,
    /// `m_militarySubtitle`.
    pub caption: Option<Caption>,
    /// The named timers `postDraw` draws, bottom first.
    pub named: Vec<NamedLine>,
    /// `!m_namedTimerUsedFlashColor` (which starts TRUE "so next one is false") and
    /// `m_namedTimerLastFlashFrame`.
    named_flash: (bool, u32),
    /// `m_showNamedTimers` from the first frame.
    pub named_shown: bool,
    /// `m_popupMessageData`; the host clears it.
    pub popup: Option<Popup>,
    /// A pausing popup came up this frame (`setGamePaused(TRUE)`).
    pub pause_request: bool,
    /// The script engine's InGameUI requests already handled.
    requests: usize,
    /// A loaded save's script-hidden superweapon timers, by object, until registered.
    loaded_hidden: std::collections::HashMap<u32, bool>,
    /// Display's `m_cinematicText`, font and `m_cinematicTextFrames`.
    pub cinematic: Option<CinematicText>,
    /// Each drawable's ICON_EMOTICON: its Anim2D, creation frame and
    /// `m_keepTillFrame` (None: forever).
    pub emoticons: std::collections::BTreeMap<u32, (String, u32, Option<u32>)>,
    /// Script movies for the host to open: the label and whether it plays in the
    /// radar window (InGameUI) rather than over the display.
    pub movies: Vec<(String, bool)>,
    /// OBJECT_FORCE_SELECT requests for the host: object, center and sound.
    pub force_selects: Vec<(u32, bool, String)>,
}

/// DISPLAY_CINEMATIC_TEXT's text, font and frames left.
#[derive(Debug, Clone, PartialEq)]
pub struct CinematicText {
    pub text: String,
    pub font: crate::text::Font,
    pub frames: i32,
}

/// `doDisplayCinematicText`'s parse of "Name - Size: n [Bold]". The name loop
/// appends the rest of the string after every other character until a '-' (or a
/// space at an even step), so the name is never a real face and the font library
/// falls back to its default; the size is the digits after the ':'.
pub fn cinematic_font(spec: &str) -> (String, i32, bool) {
    let b = spec.as_bytes();
    let at = |i: usize| b.get(i).copied().unwrap_or(0);
    let mut name = String::new();
    let mut c = 0;
    while c <= b.len() {
        if at(c) == b' ' {
            break;
        }
        c += 1;
        if at(c - 1) == b'-' {
            break;
        }
        name.push_str(spec.get(c..).unwrap_or(""));
        c += 1;
    }
    while c < b.len() && at(c) != b':' {
        c += 1;
    }
    c += 1;
    let digits: String = spec
        .get(c.min(b.len())..)
        .unwrap_or("")
        .chars()
        .take_while(|&ch| ch != ' ')
        .collect();
    // atoi: leading digits (with a sign) only.
    let number: String = digits
        .chars()
        .enumerate()
        .take_while(|&(i, ch)| ch.is_ascii_digit() || (i == 0 && (ch == '-' || ch == '+')))
        .map(|(_, ch)| ch)
        .collect();
    (name, number.parse().unwrap_or(0), spec.ends_with("[Bold]"))
}

/// One `UnicodeString::format` argument.
pub enum Arg<'a> {
    Str(&'a str),
    Num(f64),
}
/// The `%s`/`%ls`/`%S`, `%d`/`%u`/`%i`, `%f` and `%%` subset of `UnicodeString::format`
/// the interface strings use.
pub fn format(text: &str, args: &[Arg]) -> String {
    let mut out = String::new();
    let mut args = args.iter();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        let mut spec = String::new();
        while let Some(&next) = chars.peek() {
            chars.next();
            spec.push(next);
            if next.is_ascii_alphabetic() && next != 'l' || next == '%' {
                break;
            }
        }
        match spec.chars().last() {
            Some('%') => out.push('%'),
            Some('s' | 'S') => {
                if let Some(Arg::Str(s)) = args.next() {
                    out += s;
                }
            }
            Some('d' | 'i' | 'u' | 'f') => {
                if let Some(Arg::Num(v)) = args.next() {
                    // A `%02d`-style width pads with zeros (or spaces without the 0).
                    let digits = spec.trim_start_matches(['-', '+', ' ', '#']);
                    let width: usize = digits
                        .trim_start_matches('0')
                        .split(|c: char| !c.is_ascii_digit())
                        .next()
                        .and_then(|w| w.parse().ok())
                        .unwrap_or(0);
                    let text = format!("{:.0}", v.trunc());
                    let pad = if digits.starts_with('0') { '0' } else { ' ' };
                    for _ in text.len()..width {
                        out.push(pad);
                    }
                    out += &text;
                }
            }
            _ => {}
        }
    }
    out
}
/// A Language-less label's translation, else the label itself (`TheGameText->fetch`
/// shows a MISSING string the game client does not imitate).
pub fn text<'a>(bar: &'a ControlBar, label: &'a str) -> &'a str {
    bar.text
        .get(&label.to_ascii_lowercase())
        .map_or(label, String::as_str)
}
/// `ThingTemplate::getDisplayName`, else `INI:MissingDisplayName`.
pub fn display_name(bar: &ControlBar, template: &str) -> String {
    bar.names
        .get(template)
        .cloned()
        .unwrap_or_else(|| format(text(bar, "INI:MissingDisplayName"), &[Arg::Str(template)]))
}
fn house(rgb: [f32; 3], alpha: u8) -> [u8; 4] {
    let [r, g, b] = rgb.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8);
    [r, g, b, alpha]
}

/// `onVeterancyLevelChanged`'s feedback test: GameLogic's drawIconUI is on and the
/// object is not another player's stealthed, undetected, undisguised object.
pub fn level_feedback(core: &World, id: u32, local: Option<u32>) -> bool {
    let icons = core
        .script_engine()
        .and_then(|e| e.presentation.draw_icon_ui)
        != Some(false);
    let hidden = core
        .object(id)
        .is_some_and(|o| Some(o.actor.player) != local)
        && core.stealthed_undetected(id)
        && core.disguised_as(id).is_none();
    icons && !hidden
}

impl InGameUi {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    /// `areTooltipsDisabled`: a military subtitle disables tooltips until its
    /// lifetime ends (`disableTooltipsUntil`), and its removal clears that.
    pub fn tooltips_disabled(&self, frame: u32) -> bool {
        self.caption.as_ref().is_some_and(|c| frame < c.lifetime)
    }
    /// A loaded game's earlier script requests stay handled; the superweapon timers
    /// keep the m_hiddenByScript the save held (InGameUI::xfer).
    pub fn skip_requests(&mut self, core: &World) {
        self.loaded_hidden.clear();
        if let Some(engine) = core.script_engine() {
            for (_, request) in &engine.ui {
                if let UiRequest::SuperweaponHidden { object, hidden } = request {
                    self.loaded_hidden.insert(*object, *hidden);
                }
            }
        }
        self.requests = core.script_engine().map_or(0, |e| e.ui.len());
    }
    /// `militarySubtitle`: replaces any caption; an empty text or a duration under one
    /// millisecond shows nothing. The first letter waits MilitaryCaptionDelayMS.
    pub fn military_subtitle(&mut self, bar: &ControlBar, label: &str, ms: i32, frame: u32) {
        self.caption = None;
        let title = text(bar, label);
        if title.is_empty() || ms <= 0 {
            return;
        }
        let ui = &bar.in_game_ui;
        self.caption = Some(Caption {
            text: title.chars().collect(),
            index: 0,
            lines: vec![String::new()],
            lifetime: frame + (30.0 * ms as f32 / 1000.0) as u32,
            block_drawn: true,
            block_begin: frame,
            increment_on: frame + (30.0 * ui.caption_delay_ms as f32 / 1000.0) as u32,
            color: ui.caption_color,
        });
    }
    /// `InGameUI::update`'s military subtitle pass: past its lifetime the alpha drops
    /// by a tenth of the frames since; before it the block blinks every ten frames
    /// and the next letter comes MilitaryCaptionSpeed frames after the last with the
    /// MilitarySubtitlesTyping sound, a new line MilitaryCaptionDelayMS after a break.
    fn update_caption(&mut self, bar: &ControlBar, frame: u32) {
        let Some(c) = &mut self.caption else { return };
        if c.lifetime < frame {
            let amount = ((frame - c.lifetime) as f32 * 0.1) as i32;
            let a = i32::from(c.color[3]) - amount;
            if a < 0 {
                self.caption = None;
            } else {
                c.color[3] = a as u8;
            }
            return;
        }
        if c.block_begin + 9 < frame {
            c.block_begin = frame;
            c.block_drawn = !c.block_drawn;
        }
        if c.increment_on >= frame {
            return;
        }
        let ui = &bar.in_game_ui;
        match c.text.get(c.index) {
            Some('\n') if c.lines.len() < MAX_SUBTITLE_LINES => {
                c.lines.push(String::new());
                c.block_drawn = true;
                c.increment_on = frame + (30.0 * ui.caption_delay_ms as f32 / 1000.0) as u32;
            }
            // Past the last line the rest is cut off.
            Some('\n') => c.index = c.text.len(),
            Some(&letter) => {
                c.lines.last_mut().expect("a line").push(letter);
                self.sounds.push("MilitarySubtitlesTyping");
                c.increment_on = frame + ui.caption_speed.max(0) as u32;
            }
            None => {}
        }
        c.index += 1;
        if c.index >= c.text.len() {
            c.increment_on = c.lifetime + 1;
        }
    }
    /// `postDraw`'s named timer pass: each timer by counter name, its text
    /// reformatted when its seconds (a countdown) or count changes. A countdown at
    /// 0:00 takes the ready font and flashes between NamedTimerCountdownNormalColor
    /// and the flash color every NamedTimerCountdownFlashDuration; it goes back to
    /// the normal font after 0:00. A counter shows its value.
    pub fn named_timers(&mut self, core: &World, bar: &ControlBar) {
        self.named_timers_of(core.script_engine(), core.tick(), bar);
    }
    fn named_timers_of(
        &mut self,
        engine: Option<&rgenerals_sim::scripts::Engine>,
        frame: u32,
        bar: &ControlBar,
    ) {
        let Some(engine) = engine else {
            self.named.clear();
            return;
        };
        let ui = &bar.in_game_ui;
        self.named_shown = frame > 0 && !engine.named_timers_hidden;
        if !self.named_shown {
            return;
        }
        let old = std::mem::take(&mut self.named);
        for timer in &engine.named_timers {
            let mut line = old
                .iter()
                .find(|n| n.counter == timer.counter)
                .cloned()
                .unwrap_or(NamedLine {
                    counter: timer.counter.clone(),
                    text: String::new(),
                    ready: false,
                    color: ui.timer_normal_color,
                    timestamp: -1,
                });
            let frames_left = engine.counter_value(&timer.counter);
            let ready_secs = (frames_left.max(0) as f32 / 30.0) as i32;
            let changed = if timer.countdown {
                ready_secs != line.timestamp
            } else {
                frames_left != line.timestamp
            };
            if changed {
                if ready_secs == 0 && timer.countdown {
                    line.ready = true;
                } else if line.timestamp == 0 || timer.countdown {
                    line.ready = false;
                }
                // The timestamp keeps the seconds even for a counter.
                line.timestamp = ready_secs;
                let label = text(bar, &timer.text);
                line.text = if timer.countdown {
                    format!("{label} {}:{:02}", ready_secs / 60, ready_secs % 60)
                } else {
                    format!("{label} {frames_left}")
                };
            }
            line.color = ui.timer_normal_color;
            if ready_secs == 0 && timer.countdown && ui.timer_flash != 0.0 {
                if frame >= self.named_flash.1 + ui.timer_flash as u32 {
                    self.named_flash = (!self.named_flash.0, frame);
                }
                if self.named_flash.0 {
                    line.color = ui.timer_flash_color;
                }
            }
            self.named.push(line);
        }
    }
    /// `InGameUI::message` of a label.
    pub fn message(&mut self, bar: &ControlBar, label: &str, frame: u32) {
        let line = text(bar, label).to_owned();
        self.add_message_text(bar, line, frame);
    }
    /// `addMessageText`: every message moves down a slot, the oldest drops off, and
    /// the new one takes the first color unless the previous newest has exactly the
    /// second (alpha included).
    pub fn add_message_text(&mut self, bar: &ControlBar, text: String, frame: u32) {
        self.add_message_color(bar, text, None, frame);
    }
    /// `addMessageText` with `messageColor`'s color: both alternating colors are it.
    pub fn add_message_color(
        &mut self,
        bar: &ControlBar,
        text: String,
        color: Option<[u8; 4]>,
        frame: u32,
    ) {
        let [first, second] = color.map_or(bar.in_game_ui.message_colors, |c| [c, c]);
        self.lines.rotate_right(1);
        let color = match &self.lines[1] {
            Some(previous) if previous.color != second => second,
            _ => first,
        };
        self.lines[0] = Some(Line {
            text,
            color,
            timestamp: frame,
        });
    }
    /// `addFloatingText`.
    pub fn add_floating_text(
        &mut self,
        bar: &ControlBar,
        text: String,
        position: [f32; 3],
        color: [u8; 4],
        frame: u32,
    ) {
        let timeout = match bar.in_game_ui.floating_timeout {
            0 => DEFAULT_FLOATING_TEXT_TIMEOUT,
            t => t,
        };
        self.floating.insert(
            0,
            Floating {
                text,
                color,
                position,
                frames: 0,
                timeout: frame + timeout,
            },
        );
    }
    /// `InGameUI::update` and `updateFloatingText` once per logic frame. Message alpha
    /// drops by a hundredth of the frames since the message for every frame after
    /// `MessageDelayMS / 30 / 1000` (integer division, so 75000 ms waits two frames);
    /// floating text rises a frame and fades by `FloatingTextVanishRate` times the
    /// frames past its timeout.
    /// `updateAndDrawWorldAnimations`' update, once a logic frame after the frame's
    /// additions: expired animations go, the rest rise.
    fn update_world_animations(&mut self, frame: u32) {
        self.world_animations.retain_mut(|w| {
            if frame >= w.expire {
                return false;
            }
            w.position[2] += w.rise / 30.0;
            true
        });
    }
    pub fn update(&mut self, bar: &ControlBar, frame: u32) {
        let timeout = bar.in_game_ui.message_delay_ms / 30 / 1000;
        for slot in self.lines.iter_mut().rev() {
            let Some(line) = slot else { continue };
            let age = frame.wrapping_sub(line.timestamp);
            if i64::from(age) > i64::from(timeout) {
                let amount = (age as f32 * 0.01) as i32;
                let a = (i32::from(line.color[3]) - amount).max(0) as u8;
                line.color[3] = a;
                if a == 0 {
                    *slot = None;
                }
            }
        }
        let vanish = bar.in_game_ui.floating_vanish;
        self.floating.retain_mut(|f| {
            f.frames += 1;
            if frame > f.timeout {
                let amount = ((frame - f.timeout) as f32 * vanish) as i32;
                f.color[3] = (i32::from(f.color[3]) - amount).max(0) as u8;
                return f.color[3] > 0;
            }
            true
        });
    }
    /// One logic frame's InGameUI call sites: messages and floating text from the
    /// frame's notices, VictoryConditions' defeat messages and the superweapon timers'
    /// `addSuperweapon`/`removeSuperweapon`.
    pub fn frame(
        &mut self,
        core: &World,
        bar: &ControlBar,
        local: Option<u32>,
        house_color: impl Fn(u32) -> [f32; 3],
        player_name: impl Fn(u32) -> Option<String>,
    ) {
        let frame = core.tick();
        self.update(bar, frame);
        self.update_caption(bar, frame);
        // drawEmoticon clears an expired emoticon; a destroyed drawable loses its own.
        self.emoticons.retain(|id, (_, _, until)| {
            core.object(*id).is_some() && until.is_none_or(|u| u >= frame)
        });
        if let Some(engine) = core.script_engine() {
            for (_, request) in engine.ui.iter().skip(self.requests) {
                match request {
                    UiRequest::Caption {
                        label,
                        milliseconds,
                    } => self.military_subtitle(bar, label, *milliseconds, frame),
                    UiRequest::Message { label } => self.message(bar, label, frame),
                    UiRequest::SuperweaponHidden { object, hidden } => {
                        for t in self.timers.iter_mut().filter(|t| t.id == *object) {
                            t.script_hidden = *hidden;
                        }
                    }
                    UiRequest::CinematicText {
                        label,
                        font,
                        seconds,
                    } => {
                        let (name, size, bold) = cinematic_font(font);
                        let size = size.max(0) as u32;
                        let font = crate::text::Font { name, size, bold };
                        self.cinematic = Some(CinematicText {
                            text: text(bar, label).to_owned(),
                            font: crate::text::adjust(&font, bar.font_adjustment),
                            frames: 30 * seconds,
                        });
                    }
                    UiRequest::Movie { name, radar } => self.movies.push((name.clone(), *radar)),
                    // setEmoticon clears the old one, then sets a known Anim2D.
                    UiRequest::Emoticon {
                        object,
                        name,
                        frames,
                    } => {
                        self.emoticons.remove(object);
                        if crate::ui_art::Anim::of(bar, name).is_some() {
                            let until = (*frames >= 0).then(|| frame + *frames as u32);
                            self.emoticons.insert(*object, (name.clone(), frame, until));
                        }
                    }
                    UiRequest::ForceSelect {
                        object,
                        center,
                        sound,
                    } => self.force_selects.push((*object, *center, sound.clone())),
                    // popupMessage: x and y clamped to percent, the width to 50.
                    UiRequest::Popup {
                        label,
                        x,
                        y,
                        width,
                        pause,
                    } => {
                        self.pause_request |= *pause;
                        self.popup = Some(Popup {
                            message: text(bar, label).to_owned(),
                            at: [(*x).clamp(0, 100), (*y).clamp(0, 100)],
                            width: (*width).max(50),
                            color: bar.in_game_ui.popup_color,
                            pause: *pause,
                        })
                    }
                }
            }
            self.requests = engine.ui.len();
        }
        for notice in core.notices() {
            match notice {
                // ProductionUpdate: a locally controlled producer's upgrade with a
                // DisplayName.
                Notice::UpgradeComplete { object, upgrade } => {
                    let own = core.object(*object).map(|o| o.actor.player) == local;
                    if let (true, Some(name)) = (own, bar.upgrade_names.get(upgrade)) {
                        let line = format(text(bar, "UPGRADE:UpgradeComplete"), &[Arg::Str(name)]);
                        self.add_message_text(bar, line, frame);
                    }
                }
                // DozerAIUpdate's build task, for a locally controlled dozer.
                Notice::StructureComplete { object, builder } => {
                    let own = core.object(*builder).map(|o| o.actor.player) == local;
                    if let (true, Some(o)) = (own, core.object(*object)) {
                        let name = display_name(bar, &core.templates()[o.template].name);
                        let line =
                            format(text(bar, "DOZER:ConstructionComplete"), &[Arg::Str(&name)]);
                        self.add_message_text(bar, line, frame);
                    }
                }
                Notice::RepairComplete { .. } => {
                    self.message(bar, "DOZER:RepairComplete", frame);
                }
                // GameLogicDispatch's MSG_SET_RALLY_POINT feedback, for the local player.
                Notice::RallyPoint { object, set, .. } => {
                    let Some(o) = core.object(*object) else {
                        continue;
                    };
                    if Some(o.actor.player) != local {
                        continue;
                    }
                    if *set {
                        let name = bar
                            .names
                            .get(&core.templates()[o.template].name)
                            .cloned()
                            .unwrap_or_default();
                        let line = format(text(bar, "GUI:RallyPointSet"), &[Arg::Str(&name)]);
                        self.add_message_text(bar, line, frame);
                    } else {
                        self.message(bar, "GUI:RallyPointNoPath", frame);
                    }
                }
                Notice::Cash {
                    object,
                    player,
                    amount,
                    position,
                    scatter,
                    stealth,
                    color,
                    lose,
                } => {
                    // Skipped for a stealthed object the local player neither owns nor
                    // detects.
                    let hidden = |id: u32| {
                        core.stealthed_undetected(id)
                            && core
                                .object(id)
                                .is_some_and(|o| Some(o.actor.player) != local)
                    };
                    if *stealth && (hidden(*object) || scatter.is_some_and(hidden)) {
                        continue;
                    }
                    let mut at = *position;
                    if let Some(major_of) = scatter
                        && let Some((major, minor)) = core
                            .object(*major_of)
                            .and_then(|o| core.geometry_radii(o.template))
                    {
                        at[0] += self.client_random(-major * 0.3, major * 0.3);
                        at[1] += self.client_random(-minor * 0.3, minor * 0.3);
                    }
                    let label = if *lose { "GUI:LoseCash" } else { "GUI:AddCash" };
                    let line = format(text(bar, label), &[Arg::Num(f64::from(*amount))]);
                    let color = match color {
                        Some([r, g, b]) => [*r, *g, *b, 255],
                        None => house(house_color(*player), 230),
                    };
                    self.add_floating_text(bar, line, at, color, frame);
                }
                Notice::LevelGained { object, position } => {
                    if let Some((animation, seconds, rise)) = &bar.level_gain_animation
                        && level_feedback(core, *object, local)
                    {
                        self.world_animations.insert(
                            0,
                            WorldAnimation {
                                animation: animation.clone(),
                                start: frame,
                                expire: frame + (seconds * 30.0) as u32,
                                position: *position,
                                rise: *rise,
                            },
                        );
                    }
                }
                Notice::HealedBurst { position, .. } => {
                    if let Some((animation, seconds, rise)) = &bar.healed_animation {
                        self.world_animations.insert(
                            0,
                            WorldAnimation {
                                animation: animation.clone(),
                                start: frame,
                                expire: frame + (seconds * 30.0) as u32,
                                position: *position,
                                rise: *rise,
                            },
                        );
                    }
                }
                // CrateCollide::onCollide's ExecuteAnimation (getDrawIconUI is on).
                Notice::CrateCollected {
                    template, position, ..
                } => {
                    let name = &core.templates()[*template].name;
                    if let Some((animation, seconds, rise)) = bar.crate_animations.get(name)
                        && *seconds > 0.0
                    {
                        self.world_animations.insert(
                            0,
                            WorldAnimation {
                                animation: animation.clone(),
                                start: frame,
                                expire: frame + (seconds * 30.0) as u32,
                                position: *position,
                                rise: *rise,
                            },
                        );
                    }
                }
                _ => {}
            }
        }
        self.update_world_animations(frame);
        // VictoryConditions::update: each newly defeated player, after frame 1.
        if let Some(registry) = core.players() {
            for p in &registry.players {
                if self.defeated.contains(&p.id) || !core.player_defeated(p.id) {
                    continue;
                }
                self.defeated.insert(p.id);
                if frame > 1 {
                    let name = player_name(p.id).unwrap_or_else(|| p.name.clone());
                    let line = format(text(bar, "GUI:PlayerHasBeenDefeated"), &[Arg::Str(&name)]);
                    self.add_message_text(bar, line, frame);
                    self.sounds.push("GUIMessageReceived");
                }
            }
        }
        self.register_timers(core, bar);
    }
    /// `addSuperweapon` once a structure's public-timer power module is built
    /// (`onSpecialPowerCreation`), hidden by a RequiredScience its player lacks then;
    /// `removeSuperweapon` when the object is gone.
    fn register_timers(&mut self, core: &World, bar: &ControlBar) {
        self.timers.retain(|t| core.object(t.id).is_some());
        let sites = core.construction_report().map(|r| &r.sites);
        for o in core.objects() {
            let t = &core.templates()[o.template];
            if !t.is_kind_of("STRUCTURE")
                || sites.is_some_and(|s| s.get(&o.actor.id).is_some_and(|s| s.under_construction))
            {
                continue;
            }
            for power in core.special_powers_of(o.actor.id) {
                if !bar.public_timers.contains(power)
                    || self
                        .timers
                        .iter()
                        .any(|t| t.id == o.actor.id && t.power == power)
                {
                    continue;
                }
                self.timers.push(Timer {
                    player: o.actor.player,
                    power: power.to_owned(),
                    id: o.actor.id,
                    hidden: core.special_power_locked(o.actor.player, power),
                    script_hidden: self
                        .loaded_hidden
                        .get(&o.actor.id)
                        .copied()
                        .unwrap_or(false),
                    timestamp: -1,
                    ready: false,
                    bold: false,
                    name: String::new(),
                    time: String::new(),
                    color: [0; 4],
                });
            }
        }
    }
    /// `postDraw`'s superweapon pass without its layout: the timers to draw, by player
    /// index, then power name, then registration (a SharedSyncedTimer power only its
    /// first). A timer turns bold when ready and back to normal once it is not ready
    /// after showing 0:00; a ready one alternates between the player's color and
    /// `SuperweaponCountdownFlashColor` every `SuperweaponCountdownFlashDuration`.
    pub fn superweapons(
        &mut self,
        core: &World,
        bar: &ControlBar,
        house_color: impl Fn(u32) -> [f32; 3],
    ) {
        let frame = core.tick();
        self.shown.clear();
        if frame == 0 {
            return;
        }
        let mut order: Vec<usize> = (0..self.timers.len()).collect();
        order.sort_by(|&a, &b| {
            let (a, b) = (&self.timers[a], &self.timers[b]);
            (a.player, &a.power).cmp(&(b.player, &b.power))
        });
        let settings = &bar.in_game_ui;
        let mut shown = vec![];
        let mut shared_done: Option<(u32, String)> = None;
        for i in order {
            let t = &self.timers[i];
            if t.hidden
                || t.script_hidden
                || shared_done.as_ref() == Some(&(t.player, t.power.clone()))
            {
                continue;
            }
            let sites = core.construction_report().map(|r| &r.sites);
            if sites.is_some_and(|s| s.get(&t.id).is_some_and(|s| s.under_construction)) {
                continue;
            }
            let (Some((ready, _)), Some(ready_frame)) = (
                core.special_power_status(t.id, &t.power),
                core.special_power_ready_frame(t.id, &t.power),
            ) else {
                continue;
            };
            let secs = if ready_frame < frame {
                0
            } else {
                i64::from((ready_frame - frame) / 30)
            };
            let player_color = house(house_color(t.player), 255);
            let t = &mut self.timers[i];
            if secs != t.timestamp || ready != t.ready {
                if ready {
                    t.bold = true;
                } else if t.timestamp == 0 {
                    t.bold = false;
                }
                t.ready = ready;
                t.timestamp = secs;
                let name = bar
                    .power_names
                    .get(&t.power)
                    .cloned()
                    .unwrap_or_else(|| format!("GUI:{}", t.power));
                t.name = format!("{name}: ");
                t.time = format!("{}:{:02}", secs / 60, secs % 60);
            }
            t.color = player_color;
            if ready && settings.superweapon_flash != 0.0 {
                if frame >= self.flash.1 + settings.superweapon_flash as u32 {
                    self.flash = (!self.flash.0, frame);
                }
                if !self.flash.0 {
                    t.color = settings.superweapon_flash_color;
                }
            }
            shown.push(i);
            if core
                .special_power_template(&t.power)
                .is_some_and(|p| p.shared)
            {
                shared_done = Some((t.player, t.power.clone()));
            }
        }
        self.shown = shown;
    }
    /// `GameClientRandomValueReal`: a client-only generator, so its draws never
    /// touch the logic's random streams.
    fn client_random(&mut self, lo: f32, hi: f32) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        lo + (hi - lo) * (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }
}
/// `postDraw`'s and `drawFloatingText`'s drop color: black with the text's alpha.
pub fn drop(color: [u8; 4]) -> [u8; 4] {
    [0, 0, 0, color[3]]
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Local integration: a Ranger picks up a Supply Drop Zone crate. CrateCollide
    /// reports its picker and CrateMoney, and InGameUI adds the MoneyPickUp world
    /// animation for ExecuteAnimationTime (4 s), rising ExecuteAnimationZRise (15) a
    /// second.
    #[test]
    fn stock_money_crate_pickup_plays_its_world_animation() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, x| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, 500.0, 0.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 200,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "AmericaInfantryRanger", 600.0),
                object(2, 1000, "SupplyDropZoneCrate", 605.0)],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        assert_eq!(
            prepared
                .control_bar
                .crate_animations
                .get("SupplyDropZoneCrate"),
            Some(&("MoneyPickUp".to_owned(), 4.0, 15.0))
        );
        let mut player = crate::playback::Playback::new(prepared, false);
        let mut picked = None;
        for _ in 0..10 {
            player.single_step();
            let core = player.world.core();
            for n in core.notices() {
                if let Notice::CrateCollected { picker, sound, .. } = n {
                    picked = Some((*picker, *sound, core.tick()));
                }
            }
            if picked.is_some() {
                break;
            }
        }
        let (picker, sound, at) = picked.expect("the Ranger picks up the crate");
        assert_eq!((picker, sound), (1, Some("CrateMoney")));
        let w = &player.in_game.world_animations;
        assert_eq!(w.len(), 1);
        assert_eq!(
            (w[0].animation.as_str(), w[0].start, w[0].expire),
            ("MoneyPickUp", at, at + 120)
        );
        let z = w[0].position[2];
        for _ in 0..119 {
            player.single_step();
        }
        let w = &player.in_game.world_animations;
        assert_eq!(w.len(), 1);
        assert!((w[0].position[2] - z - 119.0 * 0.5).abs() < 1e-3);
        player.single_step();
        assert!(player.in_game.world_animations.is_empty());
    }

    /// Local integration: a Black Lotus steals $1000 from a supply center. The
    /// SPECIAL_BLACKLOTUS_STEAL_CASH_HACK trigger floats the green GUI:AddCash 20 above
    /// her and the red GUI:LoseCash 30 above the center, both opaque.
    #[test]
    fn stock_lotus_cash_steal_floats_green_and_red_text() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, y| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [1600.0, y, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let message =
            |tick, message| serde_json::json!({"tick": tick, "player": 1, "message": message});
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 700,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "ChinaInfantryBlackLotus", 1000.0),
                object(2, 2, "AmericaSupplyCenter", 1350.0)],
            "messages": [
                message(73, serde_json::json!({"type": "create_selected_group", "new_group": true, "objects": [1]})),
                message(74, serde_json::json!({"type": "do_special_power_at_object", "power": "SpecialAbilityBlackLotusStealCashHack", "target": 2, "source": null})),
            ],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 3000}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        while player.in_game.floating.len() < 2 && player.world.tick() < 700 {
            player.single_step();
        }
        let core = player.world.core();
        let at = |id| core.object(id).unwrap().position;
        let floating = &player.in_game.floating;
        assert_eq!(floating.len(), 2, "{floating:?}");
        let (lotus, center) = (at(1), at(2));
        // Newest first: the loss follows the gain.
        assert_eq!(floating[1].color, [0, 255, 0, 255]);
        assert_eq!(floating[1].position, [lotus[0], lotus[1], lotus[2] + 20.0]);
        assert_eq!(floating[0].color, [255, 0, 0, 255]);
        assert_eq!(
            floating[0].position,
            [center[0], center[1], center[2] + 30.0]
        );
        assert!(floating[0].text.contains("1000") && floating[1].text.contains("1000"));
        assert_ne!(floating[0].text, floating[1].text);
    }

    /// Local integration: a Hacker in an Internet Center earns cash with the green
    /// GUI:AddCash 20 above him, jittered within 30% of the center's radii, and the
    /// income counts as earned (HackInternetAIUpdate's hacking state).
    #[test]
    fn stock_internet_hacker_floats_green_cash_over_the_center() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, y| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [1500.0, y, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let message =
            |tick, message| serde_json::json!({"tick": tick, "player": 1, "message": message});
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 1200,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "ChinaInternetCenter", 1000.0),
                object(2, "ChinaInfantryHacker", 1250.0)],
            "messages": [
                message(3, serde_json::json!({"type": "create_selected_group", "new_group": true, "objects": [2]})),
                message(4, serde_json::json!({"type": "enter", "target": 1})),
            ],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        while player.in_game.floating.is_empty() && player.world.tick() < 1200 {
            player.single_step();
        }
        let core = player.world.core();
        assert_eq!(core.contained_by(2), Some(1));
        let earned = core.money_earned(1);
        assert!(earned > 0);
        let f = &player.in_game.floating[0];
        assert_eq!(f.color, [0, 255, 0, 255]);
        assert!(f.text.contains(&earned.to_string()), "{f:?}");
        let (center, hacker) = (core.object(1).unwrap(), core.object(2).unwrap());
        let (major, minor) = core.geometry_radii(center.template).unwrap();
        let at = hacker.position;
        assert_eq!(f.position[2], at[2] + 20.0);
        assert!((f.position[0] - at[0]).abs() <= major * 0.3);
        assert!((f.position[1] - at[1]).abs() <= minor * 0.3);
    }

    /// Local integration: a Pilot climbing into a Crusader makes it a veteran, so
    /// onVeterancyLevelChanged adds GameData's LevelGainedAnimation over the tank's
    /// health box for LevelGainAnimationTime (4 s), rising LevelGainAnimationZRise.
    #[test]
    fn stock_promoted_crusader_shows_the_level_gain_animation() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, x| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [x, 1000.0, 0.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let message =
            |tick, message| serde_json::json!({"tick": tick, "player": 1, "message": message});
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 400,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "AmericaInfantryPilot", 1000.0),
                object(3, "AmericaTankCrusader", 1100.0)],
            "messages": [
                message(1, serde_json::json!({"type": "create_selected_group", "new_group": true, "objects": [1]})),
                message(2, serde_json::json!({"type": "enter", "target": 3})),
            ],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        assert_eq!(
            prepared.control_bar.level_gain_animation,
            Some(("LevelGainedAnimation".to_owned(), 4.0, 15.0))
        );
        let mut player = crate::playback::Playback::new(prepared, false);
        let mut gained = None;
        while gained.is_none() && player.world.tick() < 400 {
            player.single_step();
            let core = player.world.core();
            for n in core.notices() {
                if let Notice::LevelGained { object: 3, .. } = n {
                    gained = Some(core.tick());
                }
            }
        }
        let at = gained.expect("the Crusader is promoted");
        let core = player.world.core();
        let tank = core.object(3).unwrap();
        let w = &player.in_game.world_animations[0];
        assert_eq!(
            (w.animation.as_str(), w.start, w.expire, w.rise),
            ("LevelGainedAnimation", at, at + 120, 15.0)
        );
        let offset = core.health_box_offset(3);
        let expected: [f32; 3] = std::array::from_fn(|i| tank.position[i] + offset[i]);
        // It already rose its first frame's 15 / 30.
        assert_eq!(w.position[..2], expected[..2]);
        assert!((w.position[2] - expected[2] - 0.5).abs() < 1e-3, "{w:?}");
    }

    fn bar() -> ControlBar {
        let mut bar = ControlBar::default();
        bar.in_game_ui.message_delay_ms = 75000;
        bar.in_game_ui.message_colors = [[255, 255, 255, 255], [180, 180, 255, 255]];
        bar.in_game_ui.floating_timeout = 10;
        bar.in_game_ui.floating_vanish = 0.1;
        bar
    }

    /// Source-derived `addMessageText` and `update`: colors alternate while the
    /// previous message keeps its full second color, the seventh message pushes the
    /// oldest out, and with the stock 75000 ms delay (two frames by the integer
    /// division) alpha drops by floor(age / 100) every frame, so a message lasts 277
    /// frames.
    /// Source-derived doDisplayCinematicText: the name loop keeps appending the
    /// string's rest (never a real face), the size is the digits after ':', and a
    /// "[Bold]" ending makes it bold.
    #[test]
    fn cinematic_font_parses_like_the_original() {
        assert_eq!(
            cinematic_font("Arial - Size:12 [Bold]"),
            (
                "rial - Size:12 [Bold]al - Size:12 [Bold] - Size:12 [Bold]".into(),
                12,
                true
            )
        );
        assert_eq!(cinematic_font("Courier - Size: 9").1, 0);
        assert_eq!(
            cinematic_font("Times - Size:20"),
            ("imes - Size:20es - Size:20 - Size:20".into(), 20, false)
        );
    }

    #[test]
    fn messages_alternate_colors_and_fade() {
        let bar = bar();
        let mut ui = InGameUi::default();
        ui.add_message_text(&bar, "a".into(), 0);
        ui.add_message_text(&bar, "b".into(), 0);
        ui.add_message_text(&bar, "c".into(), 0);
        let colors: Vec<_> = ui.lines.iter().flatten().map(|l| l.color[0]).collect();
        assert_eq!(colors, [255, 180, 255]);
        for n in 0..4 {
            ui.add_message_text(&bar, format!("{n}"), 0);
        }
        assert_eq!(ui.lines[5].as_ref().unwrap().text, "b");
        let mut ui = InGameUi::default();
        ui.add_message_text(&bar, "x".into(), 0);
        let mut gone = None;
        for frame in 1..400 {
            ui.update(&bar, frame);
            if ui.lines[0].is_none() {
                gone = Some(frame);
                break;
            }
        }
        assert_eq!(gone, Some(277));
    }

    /// Source-derived `updateFloatingText`: the text rises one frame at a time and,
    /// past its timeout, loses floor(frames past * 0.1) alpha each frame.
    #[test]
    fn floating_text_rises_then_vanishes() {
        let bar = bar();
        let mut ui = InGameUi::default();
        ui.add_floating_text(&bar, "$20".into(), [0.0; 3], [0, 0, 255, 230], 100);
        assert_eq!(ui.floating[0].timeout, 110);
        let mut frame = 100;
        while !ui.floating.is_empty() {
            frame += 1;
            ui.update(&bar, frame);
        }
        // 230 alpha needs sum(floor(k / 10)) >= 230 over k frames past 110: k = 72.
        assert_eq!(frame, 182);
    }

    /// Source-derived `disableTooltipsUntil`: a three second subtitle disables the
    /// build tooltips for its 90 frames; a new one replaces the time.
    #[test]
    fn military_subtitle_disables_tooltips_for_its_duration() {
        let mut bar = bar();
        bar.text.insert("script:brief".into(), "AB".into());
        let mut ui = InGameUi::default();
        assert!(!ui.tooltips_disabled(100));
        ui.military_subtitle(&bar, "SCRIPT:Brief", 3000, 100);
        assert!(ui.tooltips_disabled(189));
        assert!(!ui.tooltips_disabled(190));
        ui.military_subtitle(&bar, "SCRIPT:Brief", 1000, 150);
        assert!(!ui.tooltips_disabled(180));
    }
    /// Source-derived `militarySubtitle` and `update`: the first letter waits
    /// MilitaryCaptionDelayMS (750 ms, 22 frames), each next one MilitaryCaptionSpeed
    /// frames more with a typing sound, a line break starts a line after the delay
    /// again, the block blinks every ten frames, and past the lifetime the alpha
    /// falls by a tenth of the frames since until it is gone.
    #[test]
    fn military_subtitle_types_blinks_and_fades() {
        let mut bar = bar();
        bar.in_game_ui.caption_speed = 1;
        bar.text.insert("script:brief".into(), "AB\nC".into());
        let mut ui = InGameUi::default();
        ui.military_subtitle(&bar, "SCRIPT:Brief", 3000, 100);
        let lines = |ui: &InGameUi| ui.caption.as_ref().map(|c| c.lines.clone());
        let mut frame = 100;
        let mut typed = vec![];
        let mut blinks = vec![];
        while ui.caption.as_ref().is_some_and(|c| c.color[3] == 255) {
            frame += 1;
            let before = lines(&ui);
            let block = ui.caption.as_ref().unwrap().block_drawn;
            ui.update_caption(&bar, frame);
            if lines(&ui) != before {
                typed.push(frame);
            }
            if ui.caption.as_ref().unwrap().block_drawn != block {
                blinks.push(frame);
            }
        }
        // Letters at 123 and 125; the break at 127 waits the delay again for C.
        assert_eq!(typed, [123, 125, 127, 150]);
        assert_eq!(lines(&ui).unwrap(), ["AB", "C"]);
        assert_eq!(&blinks[..3], [110, 120, 130]);
        assert_eq!(ui.sounds, ["MilitarySubtitlesTyping"; 3]);
        // 3000 ms is 90 frames: the fade starts after frame 190.
        assert_eq!(frame, 200);
        while ui.caption.is_some() {
            frame += 1;
            ui.update_caption(&bar, frame);
        }
        // 255 alpha needs sum(floor(k / 10)) > 255 over k frames past 190.
        assert_eq!(frame, 190 + 76);
        ui.military_subtitle(&bar, "SCRIPT:Missing", 0, frame);
        assert!(ui.caption.is_none());
    }

    /// Source-derived `postDraw` named timers: a countdown shows minutes and seconds
    /// of its counter's frames, a counter its value; at 0:00 a countdown takes the
    /// ready font and flashes every NamedTimerCountdownFlashDuration frames, starting
    /// in the flash color; the display switch hides them all.
    #[test]
    fn named_timers_count_down_and_flash() {
        use rgenerals_sim::scripts::{Counter, Engine, NamedTimer};
        let mut bar = bar();
        bar.in_game_ui.timer_flash = 15.0;
        bar.in_game_ui.timer_normal_color = [255, 255, 255, 255];
        bar.in_game_ui.timer_flash_color = [1, 2, 3, 255];
        bar.text.insert("script:left".into(), "Time left:".into());
        bar.text.insert("script:kills".into(), "Kills:".into());
        let mut engine = Engine {
            named_timers: vec![
                NamedTimer {
                    counter: "kills".into(),
                    text: "SCRIPT:Kills".into(),
                    countdown: false,
                },
                NamedTimer {
                    counter: "left".into(),
                    text: "SCRIPT:Left".into(),
                    countdown: true,
                },
            ],
            ..Engine::default()
        };
        engine.counters = vec![
            Counter {
                name: "left".into(),
                value: 30 * 75 + 29,
                timer: true,
            },
            Counter {
                name: "kills".into(),
                value: 3,
                timer: false,
            },
        ];
        let mut ui = InGameUi::default();
        ui.named_timers_of(Some(&engine), 0, &bar);
        assert!(!ui.named_shown, "nothing on frame 0");
        ui.named_timers_of(Some(&engine), 1, &bar);
        let texts: Vec<_> = ui.named.iter().map(|n| n.text.as_str()).collect();
        assert_eq!(texts, ["Kills: 3", "Time left: 1:15"]);
        assert!(!ui.named[1].ready);
        engine.counters[0].value = 0;
        ui.named_timers_of(Some(&engine), 20, &bar);
        assert_eq!(ui.named[1].text, "Time left: 0:00");
        assert!(ui.named[1].ready);
        assert_eq!(ui.named[1].color, [1, 2, 3, 255]);
        ui.named_timers_of(Some(&engine), 30, &bar);
        assert_eq!(ui.named[1].color, [1, 2, 3, 255], "held for the duration");
        ui.named_timers_of(Some(&engine), 35, &bar);
        assert_eq!(ui.named[1].color, [255; 4]);
        engine.named_timers_hidden = true;
        ui.named_timers_of(Some(&engine), 36, &bar);
        assert!(!ui.named_shown);
    }

    #[test]
    fn format_fills_strings_and_numbers() {
        assert_eq!(
            format("%ls has been Defeated", &[Arg::Str("Hard AI")]),
            "Hard AI has been Defeated"
        );
        assert_eq!(format("$%d", &[Arg::Num(20.0)]), "$20");
        assert_eq!(
            format("Requires: %s", &[Arg::Str("Barracks")]),
            "Requires: Barracks"
        );
        assert_eq!(format("%S 100%%", &[Arg::Str("x")]), "x 100%");
        // Version:Format2 and MapTransfer:Timeout pad with zeros.
        assert_eq!(
            format("Version %d.%02d", &[Arg::Num(1.0), Arg::Num(4.0)]),
            "Version 1.04"
        );
        assert_eq!(format("%d:%02d", &[Arg::Num(1.0), Arg::Num(15.0)]), "1:15");
        assert_eq!(format("[%3d]", &[Arg::Num(7.0)]), "[  7]");
    }
}
