//! InGameUI's text over the tactical view: the message lines (`addMessageText`,
//! `update`'s fade, `postDraw`), the superweapon countdowns (`addSuperweapon`,
//! `postDraw`) and floating text (`addFloatingText`, `updateFloatingText`,
//! `drawFloatingText`). Presentation only; nothing feeds back into the world.
use std::collections::BTreeSet;

use rsage_scenario::templates::ControlBar;
use rsage_sim::objects::{Notice, World};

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
                    out += &format!("{:.0}", v.trunc());
                }
            }
            _ => {}
        }
    }
    out
}
/// A Language-less label's translation, else the label itself (`TheGameText->fetch`
/// shows a MISSING string the viewer does not imitate).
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

impl InGameUi {
    pub fn reset(&mut self) {
        *self = Self::default();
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
        let [first, second] = bar.in_game_ui.message_colors;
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
                } => {
                    // Skipped for a stealthed object the local player neither owns nor
                    // detects.
                    if *stealth && Some(*player) != local && core.stealthed_undetected(*object) {
                        continue;
                    }
                    let mut at = *position;
                    if *scatter
                        && let Some((major, minor)) = core
                            .object(*object)
                            .and_then(|o| core.geometry_radii(o.template))
                    {
                        at[0] += self.client_random(-major * 0.3, major * 0.3);
                        at[1] += self.client_random(-minor * 0.3, minor * 0.3);
                    }
                    let line = format(text(bar, "GUI:AddCash"), &[Arg::Num(f64::from(*amount))]);
                    let color = house(house_color(*player), 230);
                    self.add_floating_text(bar, line, at, color, frame);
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
            if t.hidden || shared_done.as_ref() == Some(&(t.player, t.power.clone())) {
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
        let Some(profile) = rsage_assets::profile::local() else {
            return;
        };
        let mut session = rsage_scenario::Session::default();
        let vfs = session.mount(&profile).unwrap();
        let object = |id, player, unit, x| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, 500.0, 0.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rsage_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rsage_sim::RULES,
            "content_fingerprint": vfs.fingerprint, "seed": 1, "tick_limit": 200,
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
    }
}
