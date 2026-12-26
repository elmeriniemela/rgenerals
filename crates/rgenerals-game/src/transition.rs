//! `GameWindowTransitionsHandler` with its WindowTransitions.ini groups and the
//! transition styles the shell and the quit menu use (GameWindowTransitionsStyles):
//! each style hides and shows its window frame by frame and draws its flash, fade or
//! scale over the layouts. See docs/GAME.md#game-shell.
use crate::render::Canvas;
use crate::scene::{Skin, rect, three_piece};
use rgenerals_scenario::templates::ControlBar;
use std::collections::HashMap;

/// What the menus and the transitions change on their layouts' windows: hidden
/// overrides (`winHide`), static text (`GadgetStaticTextSetText`) and the interface
/// sounds asked for since the last drain.
#[derive(Default)]
pub struct Windows {
    pub hidden: HashMap<String, bool>,
    pub text: HashMap<String, String>,
    /// `winSetEnabledImage(0, ...)` by window name.
    pub images: HashMap<String, String>,
    pub sounds: Vec<String>,
    /// `ControlBar::getArrowImage`: the local scheme's GenArrow, for CONTROLBARARROW.
    pub arrow: Option<String>,
}
impl Windows {
    /// `winIsHidden`: the window's own flag (an override, else its WND status).
    pub fn is_hidden(&self, bar: &ControlBar, name: &str) -> bool {
        self.hidden
            .get(name)
            .copied()
            .unwrap_or_else(|| crate::scene::bar_window(bar, name).is_none_or(|w| w.has("HIDDEN")))
    }
    pub fn hide(&mut self, name: &str, hidden: bool) {
        self.hidden.insert(name.to_owned(), hidden);
    }
    fn play(&mut self, sound: &str) {
        self.sounds.push(sound.to_owned());
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Style {
    Flash,
    ButtonFlash,
    WinFade,
    WinScaleUp,
    ScoreScaleUp,
    MediumScaleUp,
    ReverseSound,
    ScreenFade,
    FullFade,
    TextOnFrame,
    CountUp,
    ControlBarArrow,
    /// MAINMENUSCALEUP, TYPETEXT and MAINMENUSMALLSCALEDOWN: only the campaign
    /// difficulty menus use them; they finish at once.
    Unported,
}
impl Style {
    fn parse(name: &str) -> Style {
        match name.to_ascii_uppercase().as_str() {
            "FLASH" => Style::Flash,
            "BUTTONFLASH" => Style::ButtonFlash,
            "WINFADE" => Style::WinFade,
            "WINSCALEUP" => Style::WinScaleUp,
            "SCORESCALEUP" => Style::ScoreScaleUp,
            "MAINMENUMEDIUMSCALEUP" => Style::MediumScaleUp,
            "REVERSESOUND" => Style::ReverseSound,
            "SCREENFADE" => Style::ScreenFade,
            "FULLFADE" => Style::FullFade,
            "TEXTONFRAME" => Style::TextOnFrame,
            "COUNTUP" => Style::CountUp,
            "CONTROLBARARROW" => Style::ControlBarArrow,
            _ => Style::Unported,
        }
    }
    /// Each style's `*TRANSITION_END`, its starting `m_frameLength`.
    fn end(self) -> i32 {
        match self {
            Style::Flash => 8,
            Style::ButtonFlash => 17,
            Style::WinFade => 10,
            Style::WinScaleUp | Style::ScoreScaleUp => 6,
            Style::MediumScaleUp => 3,
            Style::ReverseSound => 2,
            Style::ScreenFade | Style::CountUp => 30,
            Style::FullFade => 10,
            Style::TextOnFrame => 1,
            Style::ControlBarArrow => ARROW_END,
            Style::Unported => 0,
        }
    }
}
/// CONTROLBARARROWTRANSITION_BEGIN_FADE and _END.
const ARROW_BEGIN_FADE: i32 = 16;
const ARROW_END: i32 = 22;
/// ButtonFlash's frames past its END (`BUTTONFLASHTRANSITION_*`).
const BF_BACKGROUND_4: i32 = 7;
const BF_GRADE_IN_1: i32 = 11;
const BF_GRADE_OUT_4: i32 = 16;
const BF_SHOW_BACKGROUND: i32 = 18;

/// One `Transition` instance on its window (`TransitionWindow` plus its style).
#[derive(Debug, Clone)]
struct Transition {
    style: Style,
    /// `WinName`; absent for the full screen fade.
    window: Option<String>,
    delay: i32,
    frame_length: i32,
    finished: bool,
    forward: bool,
    draw_state: i32,
    rect: [f32; 4],
    /// MAINMENUMEDIUMSCALEUP's `<name>Medium` window and its rectangle.
    grow: Option<(String, [f32; 4])>,
    /// CONTROLBARARROW: the arrow image, the general button's rectangle and the y
    /// step (`m_incrementPos`) in canvas units.
    arrow: Option<(String, [f32; 4], f32)>,
    /// COUNTUP: the full text, its value, the step and the shown value.
    full_text: String,
    value: i32,
    step: i32,
    current: i32,
}
impl Transition {
    fn new(style: Style, window: Option<String>, delay: i32) -> Self {
        Self {
            style,
            window,
            delay,
            frame_length: style.end(),
            finished: true,
            forward: true,
            draw_state: -1,
            rect: [0.0; 4],
            grow: None,
            arrow: None,
            full_text: String::new(),
            value: 0,
            step: 1,
            current: 0,
        }
    }
    fn hide(&self, w: &mut Windows, hidden: bool) {
        if let Some(name) = &self.window {
            w.hide(name, hidden);
        }
    }
    /// `Transition::init`: most styles run their START frame backwards (hiding the
    /// window), then play forwards.
    fn init(&mut self, bar: &ControlBar, w: &mut Windows) {
        self.draw_state = -1;
        self.frame_length = self.style.end();
        let found = self
            .window
            .as_deref()
            .and_then(|n| crate::scene::bar_window(bar, n));
        if let Some(win) = found {
            self.rect = rect(win);
        }
        if self.window.is_some() && found.is_none() {
            // A missing window: the transition runs its frames without effects.
            self.window = None;
            if self.style != Style::ScreenFade {
                self.finished = true;
                self.frame_length = 0;
                return;
            }
        }
        let hidden = self.window.as_deref().is_some_and(|n| w.is_hidden(bar, n));
        match self.style {
            Style::ReverseSound | Style::Unported => {
                self.finished = true;
                self.forward = true;
                return;
            }
            Style::TextOnFrame if hidden => {
                self.finished = true;
                self.forward = true;
                self.frame_length = 0;
                return;
            }
            Style::CountUp if hidden => {
                self.forward = true;
                self.finished = true;
                self.frame_length = 0;
                return;
            }
            Style::MediumScaleUp => {
                let name = format!("{}Medium", self.window.as_deref().unwrap_or_default());
                match crate::scene::bar_window(bar, &name) {
                    Some(g) => self.grow = Some((name, rect(g))),
                    None => return,
                }
            }
            Style::CountUp => {
                let name = self.window.clone().unwrap_or_default();
                self.full_text = w.text.get(&name).cloned().unwrap_or_default();
            }
            Style::ControlBarArrow => {
                self.forward = false;
                self.update(0, w);
                self.finished = false;
                self.forward = true;
                // Down from just above the screen to the general button's top over
                // BEGIN_FADE frames, centered on the button.
                let button = crate::scene::bar_window(bar, "ControlBar.wnd:ButtonGeneral");
                let (Some(button), Some(image)) = (button, w.arrow.clone()) else {
                    self.finished = true;
                    return;
                };
                let py = crate::text::pixel()[1];
                let button = rect(button);
                // m_incrementPos.y is an integer: screenPos.y * (1 / BEGIN_FADE).
                let step = (button[1] / py / ARROW_BEGIN_FADE as f32).trunc() * py;
                self.arrow = Some((image, button, step));
                return;
            }
            _ => {}
        }
        self.forward = false;
        self.update(0, w);
        self.finished = false;
        self.forward = true;
        if self.style == Style::CountUp {
            // atoi of the text, then ones, hundreds or thousands per frame.
            let digits: String = self
                .full_text
                .trim_start()
                .chars()
                .enumerate()
                .take_while(|&(i, c)| c.is_ascii_digit() || (i == 0 && c == '-'))
                .map(|(_, c)| c)
                .collect();
            self.value = digits.parse().unwrap_or(0);
            let end = Style::CountUp.end();
            (self.step, self.frame_length) = if self.value < end {
                (1, self.value.min(end))
            } else if self.value / 100 < end {
                (100, (self.value / 100).min(end))
            } else {
                (1000, (self.value / 1000).min(end))
            };
        }
    }
    fn reverse(&mut self, bar: &ControlBar, w: &mut Windows) {
        match self.style {
            Style::MediumScaleUp => {
                self.finished = false;
                self.forward = false;
                self.hide(w, true);
                if let Some((g, _)) = &self.grow {
                    w.hide(g, true);
                }
            }
            Style::TextOnFrame => {
                self.finished = false;
                self.forward = false;
                if self.window.as_deref().is_none_or(|n| w.is_hidden(bar, n)) {
                    self.finished = true;
                    self.frame_length = 0;
                }
            }
            Style::CountUp => {
                if self.window.as_deref().is_none_or(|n| w.is_hidden(bar, n)) {
                    self.forward = false;
                    self.finished = true;
                    self.frame_length = 0;
                    return;
                }
                self.finished = false;
                self.forward = false;
            }
            Style::Unported => self.forward = false,
            _ => {
                self.finished = false;
                self.forward = false;
            }
        }
    }
    fn skip(&mut self, w: &mut Windows) {
        match self.style {
            Style::ReverseSound | Style::TextOnFrame | Style::CountUp if self.finished => {}
            Style::Unported => {}
            _ => self.update(self.style.end(), w),
        }
    }
    /// Each style's `update(frame)`.
    fn update(&mut self, frame: i32, w: &mut Windows) {
        let end = self.style.end();
        let has = self.window.is_some();
        match self.style {
            Style::Flash => {
                self.draw_state = -1;
                if !(0..=end).contains(&frame) {
                    return;
                }
                match frame {
                    0 if !self.forward && has => {
                        self.hide(w, true);
                        self.finished = true;
                    }
                    1..=3 => {
                        if frame == 1 && self.forward {
                            w.play("GUIBoarderFadeIn");
                        }
                        if has {
                            self.hide(w, true);
                            self.draw_state = frame;
                        }
                    }
                    4..=7 if has => {
                        self.hide(w, false);
                        self.draw_state = frame;
                    }
                    8 if self.forward && has => {
                        self.hide(w, false);
                        self.finished = true;
                    }
                    _ => {}
                }
            }
            Style::ButtonFlash => {
                self.draw_state = -1;
                if !(0..=end).contains(&frame) {
                    return;
                }
                let mirrored = [0, 7, 6, 5, 4, 3, 2, 1];
                match frame {
                    0 if !self.forward && has => {
                        self.hide(w, true);
                        self.finished = true;
                    }
                    1..=7 if has => {
                        self.hide(w, true);
                        if frame == 1 && self.forward {
                            w.play("GUIButtonsFadeIn");
                        }
                        self.draw_state = if self.forward {
                            frame
                        } else {
                            mirrored[frame as usize]
                        };
                    }
                    11..=16 if has => {
                        // Reversed, grade in 1-2 mirror grade out 4-3 and grade out
                        // 1-4 mirror out 2-1 and in 2-1; the last two show the window.
                        let back = [16, 15, 14, 13, 12, 11][(frame - 11) as usize];
                        if self.forward {
                            self.hide(w, false);
                            self.draw_state = frame;
                        } else {
                            self.hide(w, frame < 15);
                            self.draw_state = back;
                        }
                    }
                    17 if self.forward && has => {
                        self.hide(w, false);
                        self.finished = true;
                    }
                    _ => {}
                }
                if frame > BF_BACKGROUND_4 && frame < BF_GRADE_IN_1 {
                    self.draw_state = BF_SHOW_BACKGROUND;
                }
            }
            Style::WinFade | Style::WinScaleUp | Style::ScoreScaleUp => {
                self.draw_state = -1;
                if !(0..=end).contains(&frame) {
                    return;
                }
                if frame == 0 {
                    if !self.forward && has {
                        self.hide(w, true);
                        self.finished = true;
                    }
                } else if frame == end {
                    if self.forward && has {
                        self.hide(w, false);
                        self.finished = true;
                    }
                } else {
                    if frame == 1 && self.forward {
                        match self.style {
                            Style::WinScaleUp => w.play("GUILogoMouseOver"),
                            Style::ScoreScaleUp => w.play("GUIScoreScreenPictures"),
                            _ => {}
                        }
                    }
                    self.hide(w, true);
                    self.draw_state = frame;
                }
            }
            Style::MediumScaleUp => {
                self.draw_state = -1;
                if !(0..=end).contains(&frame) {
                    return;
                }
                let Some((grow, _)) = self.grow.clone() else {
                    return;
                };
                if frame == 0 && !self.forward && has {
                    self.hide(w, false);
                    w.hide(&grow, true);
                    self.finished = true;
                } else if frame == end && self.forward && has {
                    self.hide(w, true);
                    w.hide(&grow, false);
                    self.finished = true;
                }
                if frame > 0 && frame < end {
                    if frame == 1 && self.forward {
                        w.play("GUILogoMouseOver");
                    }
                    self.hide(w, true);
                    w.hide(&grow, true);
                    self.draw_state = frame;
                }
            }
            Style::ReverseSound => {
                if !(0..=end).contains(&frame) {
                    return;
                }
                match frame {
                    0 if !self.forward => self.finished = true,
                    1 => w.play("GUITransitionFade"),
                    2 if self.forward => self.finished = true,
                    _ => {}
                }
            }
            Style::ScreenFade => {
                self.draw_state = -1;
                if !(0..=end).contains(&frame) {
                    return;
                }
                if frame == 0 || frame == end {
                    self.finished = true;
                }
                self.draw_state = frame;
            }
            Style::FullFade => {
                self.draw_state = -1;
                if !(0..=end).contains(&frame) {
                    return;
                }
                if frame == 0 && !self.forward && has {
                    self.hide(w, true);
                    self.finished = true;
                } else if frame == end && self.forward && has {
                    self.hide(w, false);
                    self.finished = true;
                }
                if frame == end / 2 {
                    self.hide(w, !self.forward);
                }
                self.draw_state = frame;
            }
            Style::TextOnFrame => {
                if !(0..=end).contains(&frame) {
                    return;
                }
                if frame == 0 && !self.forward && has {
                    self.hide(w, true);
                    self.finished = true;
                } else if frame == end && self.forward && has {
                    self.hide(w, false);
                    self.finished = true;
                }
            }
            Style::CountUp => {
                self.draw_state = -1;
                if !(0..=end).contains(&frame) {
                    return;
                }
                let Some(name) = self.window.clone() else {
                    return;
                };
                if frame == 0 && !self.forward {
                    self.current = 0;
                    w.text.insert(name.clone(), "0".into());
                    w.hide(&name, true);
                    self.finished = true;
                } else if frame == end && self.forward {
                    w.hide(&name, false);
                    self.finished = true;
                }
                if frame >= self.frame_length {
                    w.hide(&name, false);
                }
                if frame > 0 && frame < self.frame_length {
                    w.hide(&name, false);
                    self.draw_state = frame;
                    w.play("GUIScoreScreenTick");
                    self.current = (self.current + self.step).min(self.value);
                    w.text.insert(name.clone(), self.current.to_string());
                }
                if frame == self.frame_length {
                    w.text.insert(name, self.full_text.clone());
                    self.finished = true;
                }
            }
            Style::ControlBarArrow => {
                self.draw_state = -1;
                if !(0..=end).contains(&frame) {
                    return;
                }
                if frame == 0 || frame == end {
                    self.finished = true;
                }
                self.draw_state = frame;
            }
            Style::Unported => {}
        }
    }
    fn draw(&self, c: &mut Canvas, skin: &Skin) {
        let [x, y, width, height] = self.rect;
        let [px, py] = crate::text::pixel();
        let white = |a: u8| [1.0, 1.0, 1.0, f32::from(a) / 255.0];
        let window = || {
            self.window
                .as_deref()
                .and_then(|n| crate::scene::bar_window(skin.bar, n))
        };
        let enabled_image = || {
            window()
                .and_then(|w| w.enabled.first())
                .and_then(|d| d.image.as_deref())
                .and_then(|n| skin.art(n))
        };
        // PushButtonImageDrawThree(m_win, 255): the button's enabled three pieces.
        let button = |c: &mut Canvas| {
            let Some(w) = window() else { return };
            let piece = |i: usize| {
                w.enabled
                    .get(i)
                    .and_then(|d| d.image.as_deref())
                    .and_then(|n| skin.art(n))
            };
            if let (Some(l), Some(m), Some(r)) = (piece(0), piece(5), piece(6)) {
                three_piece(c, self.rect, [l, m, r]);
            }
        };
        let box_flash = |c: &mut Canvas, rect: [f32; 4], open: u8, fill: u8| {
            c.open_rect_px(rect, white(open));
            c.fill(rect, white(fill));
        };
        match self.style {
            Style::Flash => {
                let alphas = [
                    (100, 33),
                    (150, 66),
                    (200, 99),
                    (250, 75),
                    (250, 50),
                    (250, 25),
                    (250, 10),
                ];
                if (1..=7).contains(&self.draw_state) {
                    let (open, fill) = alphas[(self.draw_state - 1) as usize];
                    let at = [x + px, y + py, width - 2.0 * px, height];
                    box_flash(c, at, open, fill);
                }
            }
            Style::ButtonFlash => {
                let gradient = |c: &mut Canvas, a: u8| {
                    if let Some(g) = skin.art("Gradient") {
                        c.image_rgba(self.rect, g.uv, white(a));
                    }
                };
                match self.draw_state {
                    1..=3 => {
                        let (open, fill) =
                            [(100, 75), (150, 150), (200, 200)][(self.draw_state - 1) as usize];
                        box_flash(c, self.rect, open, fill);
                    }
                    4..=7 => {
                        button(c);
                        let fill = [150, 100, 50, 15][(self.draw_state - 4) as usize];
                        box_flash(c, self.rect, 250, fill);
                    }
                    11 => {
                        if self.forward {
                            button(c);
                        }
                        gradient(c, 100);
                    }
                    12 => gradient(c, 200),
                    13..=BF_GRADE_OUT_4 => {
                        if !self.forward {
                            button(c);
                        }
                        gradient(c, [150, 100, 50, 17][(self.draw_state - 13) as usize]);
                    }
                    BF_SHOW_BACKGROUND => button(c),
                    _ => {}
                }
            }
            Style::WinFade => {
                if (1..=9).contains(&self.draw_state)
                    && let Some(image) = enabled_image()
                {
                    c.image_rgba(self.rect, image.uv, white((25 * self.draw_state) as u8));
                }
            }
            Style::WinScaleUp | Style::ScoreScaleUp => {
                let end = self.style.end();
                if self.draw_state <= 0 || self.draw_state >= end {
                    return;
                }
                let Some(image) = enabled_image() else { return };
                // In window pixels: the integer increment of the size over END.
                let [sw, sh] = [(width / px).floor(), (height / py).floor()];
                let [ix, iy] = [(sw / end as f32).floor(), (sh / end as f32).floor()];
                let [cx, cy] = [x / px + (sw / 2.0).floor(), y / py + (sh / 2.0).floor()];
                let s = self.draw_state as f32;
                let [x0, y0] = [cx - (ix * s / 2.0).floor(), cy - (iy * s / 2.0).floor()];
                c.image(
                    [x0 * px, y0 * py, ix * s * px, iy * s * py],
                    image.uv,
                    [1.0; 3],
                );
            }
            Style::MediumScaleUp => {
                if self.draw_state <= 0 || self.draw_state >= self.style.end() {
                    return;
                }
                let (Some(image), Some((_, g))) = (enabled_image(), &self.grow) else {
                    return;
                };
                let end = self.style.end() as f32;
                let inc = [
                    ((g[2] - width) / px / end).trunc() * px,
                    ((g[3] - height) / py / end).trunc() * py,
                ];
                let s = self.draw_state as f32;
                let [dx, dy] = [inc[0] * s / 2.0, inc[1] * s / 2.0];
                c.image(
                    [x - dx, y - dy, width + 2.0 * dx, height + 2.0 * dy],
                    image.uv,
                    [1.0; 3],
                );
            }
            Style::ScreenFade => {
                if self.draw_state < 0 {
                    return;
                }
                let percent = 1.0 / (self.style.end() - 1) as f32;
                let alpha = ((percent * 255.0 * self.draw_state as f32) as i32).min(255);
                c.fill(
                    [0.0, 0.0, crate::render::WIDTH, crate::render::HEIGHT],
                    [0.0, 0.0, 0.0, alpha as f32 / 255.0],
                );
            }
            Style::ControlBarArrow => {
                let Some((image, [bx, _, bw, _], step)) = &self.arrow else {
                    return;
                };
                if self.draw_state < 0 {
                    return;
                }
                let Some(region) = skin.art(image) else {
                    return;
                };
                // m_pos: centered on the button, its bottom 20 pixels below the top.
                let [iw, ih] = region.size;
                let [px, py] = crate::text::pixel();
                let x = ((bx + bw / 2.0) / px - (iw / 2.0).trunc()).trunc() * px;
                let y = (20.0 - ih) * py;
                let s = self.draw_state;
                let at = |frame: i32| [x, y + step * frame as f32, iw * px, ih * py];
                if s < ARROW_BEGIN_FADE {
                    c.image(at(s), region.uv, [1.0; 3]);
                } else {
                    let fade = 1.0 / (ARROW_END - ARROW_BEGIN_FADE) as f32;
                    let alpha = (((1.0 - fade * (s - ARROW_BEGIN_FADE) as f32) * 255.0) as i32)
                        .min(255) as f32
                        / 255.0;
                    c.image_rgba(at(ARROW_BEGIN_FADE - 1), region.uv, [1.0, 1.0, 1.0, alpha]);
                }
            }
            Style::FullFade => {
                if self.draw_state < 0 {
                    return;
                }
                let end = self.style.end();
                let percent = 1.0 / (end / 2) as f32;
                let steps = if self.draw_state > end / 2 {
                    end - self.draw_state
                } else {
                    self.draw_state
                };
                let alpha = ((percent * 255.0 * steps as f32) as i32).min(255) as f32 / 255.0;
                c.fill(self.rect, [0.0, 0.0, 0.0, alpha]);
                c.open_rect_px(
                    self.rect,
                    [60.0 / 255.0, 60.0 / 255.0, 180.0 / 255.0, alpha],
                );
            }
            _ => {}
        }
    }
}

/// `TransitionGroup`: its windows play together from frame 0 (or back from their
/// longest total length when reversed).
#[derive(Debug, Clone)]
struct Group {
    name: String,
    fire_once: bool,
    windows: Vec<Transition>,
    frame: i32,
    direction: i32,
}
impl Group {
    fn init(&mut self, bar: &ControlBar, w: &mut Windows) {
        self.frame = 0;
        self.direction = 1;
        for t in &mut self.windows {
            t.init(bar, w);
        }
    }
    fn update(&mut self, w: &mut Windows) {
        self.frame += self.direction;
        for t in &mut self.windows {
            // TransitionWindow::update: only inside its delay and length.
            if self.frame >= t.delay && self.frame <= t.delay + t.frame_length {
                t.update(self.frame - t.delay, w);
            }
        }
    }
    fn finished(&self) -> bool {
        self.windows.iter().all(|t| t.finished)
    }
    fn reverse(&mut self, bar: &ControlBar, w: &mut Windows) {
        self.direction = -1;
        let total = self
            .windows
            .iter()
            .map(|t| t.delay + t.frame_length)
            .max()
            .unwrap_or(0)
            .max(0);
        for t in &mut self.windows {
            t.reverse(bar, w);
        }
        self.frame = total;
    }
    fn reversed(&self) -> bool {
        self.direction < 0
    }
    fn skip(&mut self, w: &mut Windows) {
        for t in &mut self.windows {
            t.skip(w);
        }
    }
    fn draw(&self, c: &mut Canvas, skin: &Skin) {
        for t in &self.windows {
            t.draw(c, skin);
        }
    }
}

/// `GameWindowTransitionsHandler`: the current group, the one waiting for it to
/// finish, and the groups drawn this frame.
#[derive(Debug, Clone, Default)]
pub struct Handler {
    groups: Vec<Group>,
    current: Option<usize>,
    pending: Option<usize>,
    draw: Option<usize>,
    secondary: Option<usize>,
}
impl Handler {
    /// `GameWindowTransitionsHandler::parseWindowTransitions` over WindowTransitions.ini.
    pub fn parse(text: &str) -> Self {
        let mut groups: Vec<Group> = vec![];
        let mut window: Option<(Option<String>, Style, i32)> = None;
        for line in text.lines() {
            let line = line.split(';').next().unwrap_or_default().trim();
            if line.is_empty() {
                continue;
            }
            let (key, value) = match line.split_once('=') {
                Some((k, v)) => (k.trim(), v.trim()),
                None => (line.split_whitespace().next().unwrap_or_default(), ""),
            };
            // INI field names match regardless of case.
            let names = [
                "WindowTransition",
                "Window",
                "WinName",
                "Style",
                "FrameDelay",
                "FireOnce",
                "End",
            ];
            let key = names.into_iter().find(|n| n.eq_ignore_ascii_case(key));
            match key.unwrap_or_default() {
                "WindowTransition" => {
                    let name = line.split_whitespace().nth(1).unwrap_or_default();
                    // getNewGroup refuses a name already defined.
                    if !groups.iter().any(|g| g.name.eq_ignore_ascii_case(name)) {
                        groups.push(Group {
                            name: name.to_owned(),
                            fire_once: false,
                            windows: vec![],
                            frame: 0,
                            direction: 1,
                        });
                    }
                }
                "Window" => window = Some((None, Style::Flash, 0)),
                "WinName" => {
                    if let Some(w) = &mut window {
                        w.0 = Some(value.to_owned());
                    }
                }
                "Style" => {
                    if let Some(w) = &mut window {
                        w.1 = Style::parse(value);
                    }
                }
                "FrameDelay" => {
                    if let Some(w) = &mut window {
                        w.2 = value.parse().unwrap_or(0);
                    }
                }
                "FireOnce" => {
                    if let Some(g) = groups.last_mut() {
                        g.fire_once = value.eq_ignore_ascii_case("yes");
                    }
                }
                "End" => {
                    if let Some((name, style, delay)) = window.take()
                        && let Some(g) = groups.last_mut()
                    {
                        g.windows.push(Transition::new(style, name, delay));
                    }
                }
                _ => {}
            }
        }
        Self {
            groups,
            ..Self::default()
        }
    }
    fn find(&self, name: &str) -> Option<usize> {
        if name.is_empty() {
            return None;
        }
        self.groups
            .iter()
            .position(|g| g.name.eq_ignore_ascii_case(name))
    }
    /// One shell frame (`GameWindowManager::update`).
    pub fn update(&mut self, w: &mut Windows) {
        self.secondary = (self.draw != self.current).then_some(self.draw).flatten();
        self.draw = self.current;
        if let Some(g) = self.current
            && !self.groups[g].finished()
        {
            self.groups[g].update(w);
        }
        if let Some(g) = self.current
            && self.groups[g].finished()
            && self.groups[g].fire_once
        {
            self.current = None;
        }
        if let Some(g) = self.current
            && self.pending.is_some()
            && self.groups[g].finished()
        {
            self.current = self.pending.take();
        }
        if self.current.is_none() && self.pending.is_some() {
            self.current = self.pending.take();
        }
        if let Some(g) = self.current
            && self.groups[g].finished()
            && self.groups[g].reversed()
        {
            self.current = None;
        }
    }
    pub fn draw(&self, c: &mut Canvas, skin: &Skin) {
        for g in [self.draw, self.secondary].into_iter().flatten() {
            self.groups[g].draw(c, skin);
        }
    }
    /// `setGroup`: an immediate change skips the current group; otherwise a playing
    /// group reverses (unless it fires once) and the new one waits for it.
    pub fn set_group(&mut self, name: &str, immediate: bool, bar: &ControlBar, w: &mut Windows) {
        if name.is_empty() && immediate {
            self.current = None;
        }
        if immediate && let Some(g) = self.current {
            self.groups[g].skip(w);
            self.current = self.find(name);
            if let Some(g) = self.current {
                self.groups[g].init(bar, w);
            }
            return;
        }
        if let Some(g) = self.current {
            if !self.groups[g].fire_once && !self.groups[g].reversed() {
                self.groups[g].reverse(bar, w);
            }
            self.pending = self.find(name);
            if let Some(p) = self.pending {
                self.groups[p].init(bar, w);
            }
            return;
        }
        self.current = self.find(name);
        if let Some(g) = self.current {
            self.groups[g].init(bar, w);
        }
    }
    /// `reverse`: plays a group backwards from its end.
    pub fn reverse(&mut self, name: &str, bar: &ControlBar, w: &mut Windows) {
        let Some(g) = self.find(name) else { return };
        if self.current == Some(g) {
            self.groups[g].reverse(bar, w);
            return;
        }
        if self.pending == Some(g) {
            self.pending = None;
            return;
        }
        for other in [self.current, self.pending].into_iter().flatten() {
            self.groups[other].skip(w);
        }
        self.current = Some(g);
        let group = &mut self.groups[g];
        group.init(bar, w);
        group.skip(w);
        group.reverse(bar, w);
        self.pending = None;
    }
    /// `remove`: drops a group, finishing it at once.
    pub fn remove(&mut self, name: &str, skip_pending: bool, w: &mut Windows) {
        let Some(g) = self.find(name) else {
            return;
        };
        if self.pending == Some(g) {
            if skip_pending {
                self.groups[g].skip(w);
            }
            self.pending = None;
        }
        if self.current == Some(g) {
            self.groups[g].skip(w);
            self.current = self.pending;
        }
    }
    /// `isFinished`: no group playing, or the current one done.
    pub fn finished(&self) -> bool {
        self.current.is_none_or(|g| self.groups[g].finished())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INI: &str = "WindowTransition Flashy\n  Window\n    WinName = A.wnd:Button\n    Style = FLASH\n    FrameDelay = 2\n  END\n  FireOnce = YES\nEND\nWindowTransition Back\n  Window\n    WinName = A.wnd:Button\n    Style = BUTTONFLASH\n    FrameDelay = 0\n  END\nEND\nWindowTransition FadeWholeScreen\n  Window\n    Style = SCREENFADE\n    FrameDelay = 0\n  END\n  FireOnce = YES\nEND\n";

    fn bar() -> ControlBar {
        let wnd = "WINDOW\n  WINDOWTYPE = PUSHBUTTON;\n  SCREENRECT = UPPERLEFT: 10 10, BOTTOMRIGHT: 110 40, CREATIONRESOLUTION: 800 600;\n  NAME = \"A.wnd:Button\";\n  STATUS = ENABLED+IMAGE;\nEND\n";
        ControlBar {
            windows: rgenerals_assets::wnd::parse(wnd).unwrap(),
            ..ControlBar::default()
        }
    }

    /// Synthetic: a FLASH window delayed two frames hides at init, flashes with the
    /// border sound on its first frame, shows from frame 4 and finishes at its END; a
    /// fire-once group then leaves the handler.
    #[test]
    fn flash_hides_flashes_and_shows_its_window_after_the_delay() {
        let bar = bar();
        let mut w = Windows::default();
        let mut h = Handler::parse(INI);
        h.set_group("flashy", false, &bar, &mut w);
        assert!(w.is_hidden(&bar, "A.wnd:Button"));
        let mut shown = vec![];
        for _ in 0..12 {
            h.update(&mut w);
            shown.push(!w.is_hidden(&bar, "A.wnd:Button"));
        }
        // Frames 1-2 wait for the delay, 3-5 flash hidden, 6 on show the window.
        assert_eq!(&shown[..6], &[false, false, false, false, false, true]);
        assert!(shown[6..].iter().all(|&s| s));
        assert_eq!(w.sounds, ["GUIBoarderFadeIn"]);
        assert!(h.finished() && h.current.is_none());
    }

    /// Source-derived ControlBarArrowTransition: with an arrow image and the general
    /// button it plays its 22 frames once, stepping down a sixteenth of the button's
    /// height above the screen each frame before fading.
    #[test]
    fn control_bar_arrow_steps_toward_the_general_button_and_finishes() {
        let ini = "WindowTransition ControlBarArrow\n  Window\n    Style = CONTROLBARARROW\n    FrameDelay = 0\n  END\n  FireOnce = YES\nEND\n";
        let wnd = "WINDOW\n  WINDOWTYPE = PUSHBUTTON;\n  SCREENRECT = UPPERLEFT: 300 480, BOTTOMRIGHT: 340 520, CREATIONRESOLUTION: 800 600;\n  NAME = \"ControlBar.wnd:ButtonGeneral\";\n  STATUS = ENABLED+IMAGE;\nEND\n";
        let bar = ControlBar {
            windows: rgenerals_assets::wnd::parse(wnd).unwrap(),
            ..ControlBar::default()
        };
        let mut w = Windows::default();
        let mut h = Handler::parse(ini);
        // Without an arrow image it finishes at once.
        h.set_group("ControlBarArrow", false, &bar, &mut w);
        assert!(h.finished());
        h.update(&mut w);
        assert!(h.current.is_none());
        w.arrow = Some("USLevelUP".into());
        h.set_group("ControlBarArrow", false, &bar, &mut w);
        let t = &h.groups[h.current.unwrap()].windows[0];
        let (_, button, step) = t.arrow.clone().unwrap();
        let py = crate::text::pixel()[1];
        assert_eq!(step, (button[1] / py / 16.0).trunc() * py);
        let mut frames = 0;
        while !h.finished() {
            h.update(&mut w);
            frames += 1;
        }
        assert_eq!(frames, 22);
        h.update(&mut w);
        assert!(h.current.is_none());
    }

    /// Synthetic: setting a group while a non-fire-once one plays reverses it and
    /// queues the new one until the reversed group hides its window again.
    #[test]
    fn a_new_group_waits_for_the_reversed_current_one() {
        let bar = bar();
        let mut w = Windows::default();
        let mut h = Handler::parse(INI);
        h.set_group("Back", false, &bar, &mut w);
        for _ in 0..20 {
            h.update(&mut w);
        }
        assert!(!w.is_hidden(&bar, "A.wnd:Button"));
        assert!(h.finished());
        h.set_group("FadeWholeScreen", false, &bar, &mut w);
        assert!(h.groups[h.current.unwrap()].reversed());
        assert!(h.pending.is_some());
        let mut frames = 0;
        while h.pending.is_some() && frames < 40 {
            h.update(&mut w);
            frames += 1;
        }
        assert!(w.is_hidden(&bar, "A.wnd:Button"));
        assert_eq!(frames, 17);
        assert_eq!(h.groups[h.current.unwrap()].name, "FadeWholeScreen");
    }

    /// Synthetic: COUNTUP counts a score in hundreds, one tick sound a frame, and
    /// ends on the full text.
    #[test]
    fn count_up_steps_by_hundreds_to_the_full_text() {
        let bar = bar();
        let mut w = Windows::default();
        w.hide("A.wnd:Button", false);
        w.text.insert("A.wnd:Button".into(), "1250".into());
        let mut t = Transition::new(Style::CountUp, Some("A.wnd:Button".into()), 0);
        t.init(&bar, &mut w);
        assert_eq!((t.step, t.frame_length), (100, 12));
        assert_eq!(w.text["A.wnd:Button"], "0");
        let mut seen = vec![];
        for frame in 1..=12 {
            t.update(frame, &mut w);
            seen.push(w.text["A.wnd:Button"].clone());
        }
        assert_eq!(seen[0], "100");
        assert_eq!(seen[10], "1100");
        assert_eq!(seen[11], "1250");
        assert!(t.finished);
        assert_eq!(w.sounds.len(), 11);
    }
}
