//! Original window layout scripts (`Window/*.wnd`, `GameWindowManager::winCreateFromScript`).
//! Only what a host needs to place and draw the stock interface: each window's name,
//! type, screen rectangle at its creation resolution, status bits, callbacks, font,
//! text colors and draw data.
use crate::{Error, Result};

/// `FONT = NAME: "Arial", SIZE: 10, BOLD: 0` (`parseFont`), also a HeaderTemplate's or
/// a `GlobalLanguage::parseFontDesc` entry.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Font {
    pub name: String,
    pub size: u32,
    pub bold: bool,
}
/// One `*DRAWDATA` entry (`parseDrawData`): an image, or `None` for `NoImage`, and the
/// fill and border colors as RGBA (alpha 0 white is `WIN_COLOR_UNDEFINED`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DrawData {
    pub image: Option<String>,
    pub color: [u8; 4],
    pub border: [u8; 4],
}
/// `GAME_COLOR_UNDEFINED`: white with zero alpha.
pub const UNDEFINED: [u8; 4] = [255, 255, 255, 0];
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Window {
    /// `WINDOWTYPE`, e.g. `USER`, `PUSHBUTTON`, `STATICTEXT`, `HORZSLIDER`.
    pub kind: String,
    /// `NAME`, e.g. `ControlBar.wnd:ButtonCommand01` (unnamed windows end in `:`).
    pub name: String,
    /// `SCREENRECT` upper left and bottom right; `parseScreenRect` sizes are hi - lo.
    pub rect: [i32; 4],
    pub creation: [i32; 2],
    /// `STATUS` bits, e.g. `ENABLED`, `HIDDEN`, `IMAGE`.
    pub status: Vec<String>,
    pub input: String,
    pub draw: String,
    /// `STYLE` bits, e.g. `PUSHBUTTON`, `MOUSETRACK`.
    pub style: Vec<String>,
    pub font: Option<Font>,
    /// `HEADERTEMPLATE`, whose font replaces `FONT` (`parseGameWindow`), unless `[None]`.
    pub header: Option<String>,
    /// `TEXTCOLOR`: enabled, enabled border, disabled, disabled border, hilite and
    /// hilite border.
    pub text_colors: [[u8; 4]; 6],
    /// `ENABLEDDRAWDATA`, `DISABLEDDRAWDATA` and `HILITEDRAWDATA`, nine entries each.
    pub enabled: Vec<DrawData>,
    pub disabled: Vec<DrawData>,
    pub hilite: Vec<DrawData>,
    /// `STATICTEXTDATA = CENTERED: 1`.
    pub centered: bool,
    /// `TEXT`: a `generals.csf` label.
    pub text: Option<String>,
    /// Index of the enclosing window.
    pub parent: Option<usize>,
    /// `TOOLTIPTEXT`: a `generals.csf` label.
    pub tooltip: Option<String>,
    /// The `KEY: value` integers of `LISTBOXDATA`, `COMBOBOXDATA`, `TEXTENTRYDATA`,
    /// `SLIDERDATA` and `RADIOBUTTONDATA` in file order (`COLUMNSWIDTH` repeats a column).
    pub data: Vec<(String, i32)>,
    /// The gadget children's draw data (`LISTBOXENABLEDUPBUTTONDRAWDATA` is
    /// `LISTBOXENABLEDUPBUTTON`, `SLIDERTHUMBHILITEDRAWDATA` is `SLIDERTHUMBHILITE`).
    pub extra: Vec<(String, Vec<DrawData>)>,
}
impl Window {
    pub fn has(&self, status: &str) -> bool {
        self.status.iter().any(|s| s == status)
    }
    /// The first enabled image (`winGetEnabledImage(0)`).
    pub fn image(&self) -> Option<&str> {
        self.enabled.first()?.image.as_deref()
    }
    /// Every image any of its draw data names.
    pub fn images(&self) -> impl Iterator<Item = &str> {
        [&self.enabled, &self.disabled, &self.hilite]
            .into_iter()
            .chain(self.extra.iter().map(|(_, d)| d))
            .flatten()
            .filter_map(|d| d.image.as_deref())
    }
    /// A gadget data integer.
    pub fn number(&self, key: &str) -> Option<i32> {
        self.data.iter().find(|(k, _)| k == key).map(|&(_, v)| v)
    }
    /// Every value of a repeated gadget key, e.g. each `COLUMNSWIDTH` percentage.
    pub fn numbers(&self, key: &str) -> Vec<i32> {
        self.data
            .iter()
            .filter(|(k, _)| k == key)
            .map(|&(_, v)| v)
            .collect()
    }
    /// A gadget child's draw data, e.g. `SLIDERTHUMBENABLED`.
    pub fn draw_data(&self, key: &str) -> &[DrawData] {
        self.extra
            .iter()
            .find(|(k, _)| k == key)
            .map_or(&[], |(_, d)| d.as_slice())
    }
}

/// The integers following `key`, up to `N` of them.
fn numbers<const N: usize>(text: &str, key: &str) -> Option<[i32; N]> {
    let mut words = text
        .split(key)
        .nth(1)?
        .split([' ', ',', ';', '\t', '\n', '\r']);
    let mut out = [0; N];
    for v in &mut out {
        *v = words.by_ref().find(|w| !w.is_empty())?.parse().ok()?;
    }
    Some(out)
}
fn rgba(text: &str, key: &str) -> [u8; 4] {
    numbers::<4>(text, key).map_or(UNDEFINED, |c| c.map(|v| v.clamp(0, 255) as u8))
}
/// `parseDrawData`: `IMAGE: name, COLOR: r g b a, BORDERCOLOR: r g b a` repeated.
fn draw_data(value: &str) -> Vec<DrawData> {
    value
        .split("IMAGE:")
        .skip(1)
        .map(|entry| {
            let image = entry.split(',').next().unwrap_or("").trim();
            DrawData {
                image: (image != "NoImage" && !image.is_empty()).then(|| image.to_owned()),
                color: rgba(entry, "COLOR:"),
                border: rgba(entry, "BORDERCOLOR:"),
            }
        })
        .collect()
}
fn flags(value: &str) -> Vec<String> {
    value
        .trim()
        .trim_end_matches(';')
        .split('+')
        .map(|s| s.trim().to_owned())
        .collect()
}

fn ints(text: &str, key: &str) -> Option<[i32; 2]> {
    numbers::<2>(text, key)
}
fn quoted(value: &str) -> String {
    value.trim().trim_matches('"').to_owned()
}

/// Read every window in file order. Statements end with `;` and may span lines;
/// `WINDOW` opens a window and `END` closes the innermost one.
pub fn parse(text: &str) -> Result<Vec<Window>> {
    let mut windows: Vec<Window> = vec![];
    let mut open: Vec<usize> = vec![];
    let mut statement = String::new();
    for line in text.lines() {
        let line = line.trim();
        if statement.is_empty() {
            match line {
                "WINDOW" => {
                    windows.push(Window {
                        parent: open.last().copied(),
                        ..Window::default()
                    });
                    open.push(windows.len() - 1);
                    continue;
                }
                "END" => {
                    open.pop()
                        .ok_or_else(|| Error("WND: END without WINDOW".into()))?;
                    continue;
                }
                _ if !line.contains('=') => continue,
                _ => {}
            }
        }
        statement.push_str(line);
        statement.push(' ');
        if !line.ends_with(';') {
            continue;
        }
        let full = std::mem::take(&mut statement);
        let Some(&current) = open.last() else {
            continue;
        };
        let (key, value) = full.split_once('=').unwrap();
        let window = &mut windows[current];
        match key.trim() {
            "SCREENRECT" => {
                let lo = ints(value, "UPPERLEFT:");
                let hi = ints(value, "BOTTOMRIGHT:");
                let (Some(lo), Some(hi)) = (lo, hi) else {
                    return Err(Error(format!("WND: invalid SCREENRECT {value:?}")));
                };
                window.rect = [lo[0], lo[1], hi[0], hi[1]];
                window.creation = ints(value, "CREATIONRESOLUTION:").unwrap_or([800, 600]);
            }
            "NAME" => window.name = quoted(value.trim_end().trim_end_matches(';')),
            "WINDOWTYPE" => window.kind = value.trim().trim_end_matches(';').trim().to_owned(),
            "STATUS" => window.status = flags(value),
            "STYLE" => window.style = flags(value),
            "FONT" => {
                let name = value.split('"').nth(1).unwrap_or("").to_owned();
                let [size] = numbers::<1>(value, "SIZE:").unwrap_or([0]);
                let [bold] = numbers::<1>(value, "BOLD:").unwrap_or([0]);
                window.font = Some(Font {
                    name,
                    size: size.max(0) as u32,
                    bold: bold != 0,
                });
            }
            "HEADERTEMPLATE" => {
                let name = quoted(value.trim_end().trim_end_matches(';'));
                window.header = (!name.eq_ignore_ascii_case("[none]")).then_some(name);
            }
            "TEXTCOLOR" => {
                window.text_colors = [
                    "ENABLED:",
                    "ENABLEDBORDER:",
                    "DISABLED:",
                    "DISABLEDBORDER:",
                    "HILITE:",
                    "HILITEBORDER:",
                ]
                .map(|k| rgba(value, &format!(" {k}")));
            }
            "STATICTEXTDATA" => {
                window.centered = numbers::<1>(value, "CENTERED:").is_some_and(|[c]| c != 0);
            }
            "INPUTCALLBACK" => window.input = quoted(value.trim_end().trim_end_matches(';')),
            "DRAWCALLBACK" => window.draw = quoted(value.trim_end().trim_end_matches(';')),
            "TEXT" => window.text = Some(quoted(value.trim_end().trim_end_matches(';'))),
            "ENABLEDDRAWDATA" => window.enabled = draw_data(value),
            "DISABLEDDRAWDATA" => window.disabled = draw_data(value),
            "HILITEDRAWDATA" => window.hilite = draw_data(value),
            "TOOLTIPTEXT" => {
                window.tooltip = Some(quoted(value.trim_end().trim_end_matches(';')));
            }
            "LISTBOXDATA" | "COMBOBOXDATA" | "TEXTENTRYDATA" | "SLIDERDATA" | "RADIOBUTTONDATA" => {
                for pair in value.trim().trim_end_matches(';').split(',') {
                    let Some((k, v)) = pair.split_once(':') else {
                        continue;
                    };
                    let k = k.trim();
                    if let Some(n) = v.split_whitespace().next().and_then(|n| n.parse().ok()) {
                        window.data.push((k.to_owned(), n));
                    }
                }
            }
            other if other.ends_with("DRAWDATA") => {
                let key = other.trim_end_matches("DRAWDATA").to_owned();
                window.extra.push((key, draw_data(value)));
            }
            _ => {}
        }
    }
    if !open.is_empty() {
        return Err(Error("WND: unterminated WINDOW".into()));
    }
    Ok(windows)
}

#[cfg(test)]
mod tests {
    #[test]
    fn nested_windows_keep_their_own_fields() {
        let text = "FILE_VERSION = 2;\nWINDOW\n  WINDOWTYPE = USER;\n  SCREENRECT = UPPERLEFT: 0 416,\n               BOTTOMRIGHT: 799 599,\n               CREATIONRESOLUTION: 800 600;\n  NAME = \"Bar.wnd:Parent\";\n  STATUS = ENABLED+SEE_THRU;\n  CHILD\n  WINDOW\n    SCREENRECT = UPPERLEFT: 223 494,\n                 BOTTOMRIGHT: 273 538,\n                 CREATIONRESOLUTION: 800 600;\n    NAME = \"Bar.wnd:Button\";\n    WINDOWTYPE = PUSHBUTTON;\n    STATUS = ENABLED+IMAGE;\n    FONT = NAME: \"Times New Roman\", SIZE: 14, BOLD: 1;\n    HEADERTEMPLATE = \"MainButton\";\n    TEXTCOLOR = ENABLED:  255 255 255 255, ENABLEDBORDER:  0 0 0 255,\n                DISABLED: 62 64 92 255, DISABLEDBORDER: 31 32 47 255,\n                HILITE:   186 255 12 255, HILITEBORDER:   0 2 0 255;\n    INPUTCALLBACK = \"GameWinBlockInput\";\n    TEXT = \"GUI:Close\";\n    ENABLEDDRAWDATA = IMAGE: SAButton, COLOR: 1 2 3 4,\n                      IMAGE: NoImage, COLOR: 5 6 7 8, BORDERCOLOR: 9 10 11 12;\n    STATICTEXTDATA = CENTERED: 1;\n  END\n  ENDALLCHILDREN\n  DRAWCALLBACK = \"W3DNoDraw\";\nEND\n";
        let windows = super::parse(text).unwrap();
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0].name, "Bar.wnd:Parent");
        assert_eq!(windows[0].rect, [0, 416, 799, 599]);
        assert_eq!(windows[0].draw, "W3DNoDraw");
        assert!(windows[0].has("SEE_THRU") && windows[0].image().is_none());
        assert_eq!(windows[1].parent, Some(0));
        assert_eq!(windows[1].rect, [223, 494, 273, 538]);
        assert_eq!(windows[1].input, "GameWinBlockInput");
        assert_eq!(windows[1].image(), Some("SAButton"));
        assert_eq!(windows[1].kind, "PUSHBUTTON");
        assert_eq!(windows[1].header.as_deref(), Some("MainButton"));
        let font = windows[1].font.as_ref().unwrap();
        assert_eq!(
            (font.name.as_str(), font.size, font.bold),
            ("Times New Roman", 14, true)
        );
        assert_eq!(windows[1].text_colors[2], [62, 64, 92, 255]);
        assert_eq!(windows[1].text_colors[5], [0, 2, 0, 255]);
        assert_eq!(windows[1].enabled[1].color, [5, 6, 7, 8]);
        assert_eq!(windows[1].enabled[1].border, [9, 10, 11, 12]);
        assert!(windows[1].centered && windows[0].header.is_none());
        assert_eq!(windows[1].text.as_deref(), Some("GUI:Close"));
        assert!(super::parse("WINDOW\nNAME = \"x\";\n").is_err());
        let combo = "WINDOW\n  WINDOWTYPE = COMBOBOX;\n  TOOLTIPTEXT = \"TOOLTIP:StartingMoney\";\n  COMBOBOXDATA = ISEDITABLE: 0,\n                 MAXCHARS: 16,\n                 MAXDISPLAY: 5;\n  LISTBOXDATA = LENGTH: 5,\n                COLUMNS: 6,\n                COLUMNSWIDTH: 16,\n                COLUMNSWIDTH: 20;\n  SLIDERTHUMBENABLEDDRAWDATA = IMAGE: Thumb, COLOR: 1 2 3 4;\nEND\n";
        let w = &super::parse(combo).unwrap()[0];
        assert_eq!(w.tooltip.as_deref(), Some("TOOLTIP:StartingMoney"));
        assert_eq!(
            [
                w.number("ISEDITABLE"),
                w.number("MAXDISPLAY"),
                w.number("COLUMNSWIDTH")
            ],
            [Some(0), Some(5), Some(16)]
        );
        assert_eq!(w.numbers("COLUMNSWIDTH"), [16, 20]);
        assert_eq!(
            w.draw_data("SLIDERTHUMBENABLED")[0].image.as_deref(),
            Some("Thumb")
        );
        assert_eq!(w.images().collect::<Vec<_>>(), ["Thumb"]);
    }
}
