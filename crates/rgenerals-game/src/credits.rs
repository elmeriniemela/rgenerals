//! `CreditsManager` (GameClient/Credits.cpp): Data\INI\Credits.ini's lines scrolled
//! up the screen in display pixels, each new line entering at the bottom edge once
//! the last one has risen its height plus CREDIT_SPACE_OFFSET, and faded over the
//! top and bottom thirds of the screen with a black drop shadow.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use rgenerals_assets::data::{Entry, Value};

/// `CREDIT_SPACE_OFFSET`: pixels between lines.
const SPACE: i32 = 2;

/// `CreditStyleNames` (TITLE, MINORTITLE, NORMAL, COLUMN) and the Blank lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Title,
    Position,
    Normal,
    Column,
    Blank,
}
/// One `CreditsLine`: its translated text (the second column's for COLUMN).
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub style: Style,
    pub text: String,
    pub second: String,
    done: bool,
}
/// A displayed line: its position, height and color.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub line: usize,
    pub x: i32,
    pub y: i32,
    pub height: i32,
    pub color: [u8; 4],
}
#[derive(Debug, Clone, PartialEq)]
pub struct Credits {
    pub rate: i32,
    pub every: u32,
    pub down: bool,
    /// TitleColor, MinorTitleColor and NormalColor.
    pub colors: [[u8; 4]; 3],
    pub lines: Vec<Line>,
    /// `m_creditLineListIt`.
    next: usize,
    pub shown: Vec<Shown>,
    frames: u32,
    pub finished: bool,
}
impl Default for Credits {
    /// The CreditsManager constructor.
    fn default() -> Self {
        Credits {
            rate: 1,
            every: 1,
            down: true,
            colors: [[255; 4]; 3],
            lines: vec![],
            next: 0,
            shown: vec![],
            frames: 0,
            finished: false,
        }
    }
}
/// `INI::getNextQuotedAsciiString` over the line's tokens: a bare token, or the text
/// between the quotes with its words joined by single spaces.
fn quoted(tokens: &[String]) -> String {
    let Some(first) = tokens.first() else {
        return String::new();
    };
    match first.strip_prefix('"') {
        None => first.clone(),
        Some(_) => {
            let joined = tokens.join(" ");
            joined[1..].split('"').next().unwrap_or_default().to_owned()
        }
    }
}
impl Credits {
    /// `CreditsManager::load`: the Credits blocks' fields in order, each Text
    /// translated (`getUnicodeString`: `<BLANK>` is empty, a label with a colon is
    /// looked up), and the rates at least 1.
    pub fn parse<'a>(
        blocks: impl IntoIterator<Item = &'a [Entry]>,
        translate: impl Fn(&str) -> String,
    ) -> Self {
        let mut c = Credits::default();
        let mut style = Style::Normal;
        for e in blocks.into_iter().flatten() {
            match (e.token.as_str(), &e.value) {
                ("ScrollRate", Value::Int(v)) => c.rate = *v,
                ("ScrollRateEveryFrames", Value::Int(v)) => c.every = (*v).max(0) as u32,
                ("ScrollDown", Value::Bool(v)) => c.down = *v,
                (token @ ("TitleColor" | "MinorTitleColor" | "NormalColor"), Value::Ints(v)) => {
                    let i = ["TitleColor", "MinorTitleColor", "NormalColor"]
                        .iter()
                        .position(|t| *t == token)
                        .unwrap_or(0);
                    let mut rgba = [255u8; 4];
                    for (out, v) in rgba.iter_mut().zip(v) {
                        *out = (*v).clamp(0, 255) as u8;
                    }
                    c.colors[i] = rgba;
                }
                ("Style", Value::Tokens(t)) => {
                    let name = t.first().map(|s| s.to_ascii_uppercase());
                    style = match name.as_deref() {
                        Some("TITLE") => Style::Title,
                        Some("MINORTITLE") => Style::Position,
                        Some("COLUMN") => Style::Column,
                        _ => Style::Normal,
                    };
                }
                ("Blank", _) => c.lines.push(Line {
                    style: Style::Blank,
                    text: String::new(),
                    second: String::new(),
                    done: false,
                }),
                ("Text", Value::Tokens(t)) => {
                    let text = quoted(t);
                    let text = if text == "<BLANK>" {
                        String::new()
                    } else if text.contains(':') {
                        translate(&text)
                    } else {
                        text
                    };
                    c.add_text(style, text);
                }
                _ => {}
            }
        }
        if c.every == 0 {
            c.every = 1;
        }
        if c.rate <= 0 {
            c.rate = 1;
        }
        c
    }
    /// `addText`: COLUMN texts pair up into one line's two columns.
    fn add_text(&mut self, style: Style, text: String) {
        if style == Style::Column
            && let Some(last) = self.lines.last_mut()
            && last.style == Style::Column
            && !last.done
        {
            last.second = text;
            last.done = true;
            return;
        }
        self.lines.push(Line {
            style,
            text,
            second: String::new(),
            done: false,
        });
    }
    /// `CreditsManager::update` on a `[width, height]` pixel display: every
    /// ScrollRateEveryFrames frames the shown lines move ScrollRate pixels, those past
    /// the end go, and the next line enters at the start once the last one has cleared
    /// it. `size(style, text)` is a display string's pixel size; Blank lines are
    /// `blank_height` (the normal font's height) tall.
    pub fn update(
        &mut self,
        [width, height]: [i32; 2],
        size: impl Fn(Style, &str) -> [i32; 2],
        blank_height: i32,
    ) {
        if self.finished {
            return;
        }
        self.frames += 1;
        if !self.frames.is_multiple_of(self.every) {
            return;
        }
        let (start, end) = if self.down { (0, height) } else { (height, 0) };
        let offset_start = if self.down { -1 } else { 0 };
        let offset_end = if self.down { 0 } else { 1 };
        let direction = if self.down { 1 } else { -1 };
        let mut test = 0;
        let (rate, down) = (self.rate, self.down);
        self.shown.retain_mut(|s| {
            s.y += rate * direction;
            test = s.y + (s.height + SPACE) * offset_end;
            !((down && test > end) || (!down && test < end))
        });
        if !((down && test >= start) || (!down && test <= start)) {
            return;
        }
        if self.shown.is_empty() && self.next == self.lines.len() {
            self.finished = true;
        }
        let Some(line) = self.lines.get(self.next) else {
            return;
        };
        let color = match line.style {
            Style::Title => self.colors[0],
            Style::Position => self.colors[1],
            _ => self.colors[2],
        };
        let mut shown = Shown {
            line: self.next,
            x: 0,
            y: start,
            height: 0,
            color,
        };
        if line.style == Style::Blank {
            shown.height = blank_height;
        } else {
            // The last measured string sets the height; COLUMN's second column wins.
            for text in [&line.text, &line.second] {
                if !text.is_empty() {
                    let [w, h] = size(line.style, text);
                    shown.height = h;
                    shown.x = width / 2 - w / 2;
                }
            }
        }
        shown.y = start + shown.height * offset_start;
        self.shown.push(shown);
        self.next += 1;
    }
    /// `CreditsManager::draw`'s alpha: full in the middle third, fading to nothing
    /// at the top and bottom edges and off screen.
    pub fn fade(y: i32, height: i32) -> f32 {
        let chunk = height / 3;
        if y >= chunk && y <= chunk * 2 {
            1.0
        } else if y < 0 || y > height {
            0.0
        } else if y < chunk {
            y as f32 / chunk as f32
        } else {
            1.0 - (y - 2 * chunk) as f32 / chunk as f32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(token: &str, value: Value) -> Entry {
        Entry {
            token: token.into(),
            line: 0,
            value,
        }
    }
    fn tokens(t: &[&str]) -> Value {
        Value::Tokens(t.iter().map(|s| (*s).to_owned()).collect())
    }

    /// Source-derived CreditsManager::parseText/addText/getUnicodeString: quoted names
    /// keep their words, labels translate, `<BLANK>` is empty and COLUMN texts pair.
    #[test]
    fn credits_ini_parses_styles_labels_blanks_and_columns() {
        let fields = vec![
            entry("ScrollRate", Value::Int(2)),
            entry("ScrollRateEveryFrames", Value::Int(0)),
            entry("ScrollDown", Value::Bool(false)),
            entry("TitleColor", Value::Ints(vec![161, 179, 255, 255])),
            entry("Style", tokens(&["MINORTITLE"])),
            entry("Text", tokens(&["CREDITS:ExecutiveProducer"])),
            entry("Style", tokens(&["NORMAL"])),
            entry("Text", tokens(&["\"Mark", "Skaggs\""])),
            entry("Text", tokens(&["<BLANK>"])),
            entry("Blank", tokens(&[])),
            entry("Style", tokens(&["COLUMN"])),
            entry("Text", tokens(&["\"A\""])),
            entry("Text", tokens(&["\"B\""])),
            entry("Text", tokens(&["\"C\""])),
        ];
        let c = Credits::parse([fields.as_slice()], |l| format!("<{l}>"));
        assert_eq!((c.rate, c.every, c.down), (2, 1, false));
        assert_eq!(c.colors[0], [161, 179, 255, 255]);
        let lines: Vec<_> = c
            .lines
            .iter()
            .map(|l| (l.style, l.text.as_str(), l.second.as_str()))
            .collect();
        assert_eq!(
            lines,
            [
                (Style::Position, "<CREDITS:ExecutiveProducer>", ""),
                (Style::Normal, "Mark Skaggs", ""),
                (Style::Normal, "", ""),
                (Style::Blank, "", ""),
                (Style::Column, "A", "B"),
                (Style::Column, "C", ""),
            ]
        );
    }

    /// Source-derived CreditsManager::update scrolling up 2 pixels a frame on a
    /// 100x90 display: a line enters at the bottom, the next follows once the first
    /// has risen its height plus two, lines leave past the top and the list finishes
    /// when none is left.
    #[test]
    fn credits_scroll_up_enter_below_and_finish() {
        let mut c = Credits {
            rate: 2,
            down: false,
            ..Credits::default()
        };
        for text in ["ab", "abcd"] {
            c.add_text(Style::Normal, text.into());
        }
        c.lines.push(Line {
            style: Style::Blank,
            text: String::new(),
            second: String::new(),
            done: false,
        });
        let size = |_: Style, t: &str| [t.len() as i32 * 10, 10];
        c.update([100, 90], size, 7);
        assert_eq!(
            (c.shown[0].x, c.shown[0].y, c.shown[0].height),
            (40, 90, 10)
        );
        // The first line's bottom plus two must reach the screen's bottom edge.
        let mut frames = 1;
        while c.shown.len() < 2 {
            c.update([100, 90], size, 7);
            frames += 1;
        }
        assert_eq!(frames, 7);
        assert_eq!((c.shown[0].y, c.shown[1].x, c.shown[1].y), (78, 30, 90));
        while c.shown.len() < 3 {
            c.update([100, 90], size, 7);
        }
        assert_eq!(c.shown[2].height, 7);
        while !c.finished {
            c.update([100, 90], size, 7);
            frames += 1;
            assert!(frames < 200);
        }
        assert!(c.shown.is_empty());
        assert_eq!(Credits::fade(15, 90), 0.5);
        assert_eq!(Credits::fade(45, 90), 1.0);
        assert_eq!(Credits::fade(-1, 90), 0.0);
    }

    /// Local integration: stock Credits.ini scrolls up 2 pixels every frame in its
    /// header's colors, opening with the development title.
    #[test]
    fn stock_credits_ini_parses() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let mut catalog = rgenerals_assets::data::Catalog::empty();
        let bytes = vfs.read("data/ini/credits.ini").unwrap();
        catalog.load_file(&bytes, "data/ini/credits.ini").unwrap();
        let c = Credits::parse(
            catalog.of_kind("Credits").map(|b| b.fields.as_slice()),
            str::to_owned,
        );
        assert_eq!((c.rate, c.every, c.down), (2, 1, false));
        assert_eq!(
            c.colors,
            [
                [161, 179, 255, 255],
                [161, 179, 255, 255],
                [209, 218, 255, 255]
            ]
        );
        assert_eq!(
            (c.lines[0].style, c.lines[0].text.as_str()),
            (Style::Position, "CREDITS:DevelopmentTitle")
        );
        assert!(c.lines.iter().any(|l| l.text == "Mark Skaggs"));
        assert!(c.lines.len() > 500, "{}", c.lines.len());
    }
}
