//! Original window layout scripts (`Window/*.wnd`, `GameWindowManager::winCreateFromScript`).
//! Only what a host needs to place the stock interface: each window's name, screen
//! rectangle at its creation resolution, status bits, callbacks and first enabled image.
use crate::{Error, Result};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Window {
    /// `NAME`, e.g. `ControlBar.wnd:ButtonCommand01` (unnamed windows end in `:`).
    pub name: String,
    /// `SCREENRECT` upper left and bottom right; `parseScreenRect` sizes are hi - lo.
    pub rect: [i32; 4],
    pub creation: [i32; 2],
    /// `STATUS` bits, e.g. `ENABLED`, `HIDDEN`, `IMAGE`.
    pub status: Vec<String>,
    pub input: String,
    pub draw: String,
    /// First `ENABLEDDRAWDATA` image, unless `NoImage`.
    pub image: Option<String>,
    /// `TEXT`: a `generals.csf` label.
    pub text: Option<String>,
    /// Index of the enclosing window.
    pub parent: Option<usize>,
}
impl Window {
    pub fn has(&self, status: &str) -> bool {
        self.status.iter().any(|s| s == status)
    }
}

fn ints(text: &str, key: &str) -> Option<[i32; 2]> {
    let mut words = text
        .split(key)
        .nth(1)?
        .split([' ', ',', ';', '\t', '\n', '\r']);
    let mut next = || words.by_ref().find(|w| !w.is_empty())?.parse().ok();
    Some([next()?, next()?])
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
            "STATUS" => {
                window.status = value
                    .trim()
                    .trim_end_matches(';')
                    .split('+')
                    .map(|s| s.trim().to_owned())
                    .collect();
            }
            "INPUTCALLBACK" => window.input = quoted(value.trim_end().trim_end_matches(';')),
            "DRAWCALLBACK" => window.draw = quoted(value.trim_end().trim_end_matches(';')),
            "TEXT" => window.text = Some(quoted(value.trim_end().trim_end_matches(';'))),
            "ENABLEDDRAWDATA" => {
                window.image = value
                    .split("IMAGE:")
                    .nth(1)
                    .and_then(|s| s.split(',').next())
                    .map(|s| s.trim().to_owned())
                    .filter(|s| s != "NoImage");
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
        let text = "FILE_VERSION = 2;\nWINDOW\n  WINDOWTYPE = USER;\n  SCREENRECT = UPPERLEFT: 0 416,\n               BOTTOMRIGHT: 799 599,\n               CREATIONRESOLUTION: 800 600;\n  NAME = \"Bar.wnd:Parent\";\n  STATUS = ENABLED+SEE_THRU;\n  CHILD\n  WINDOW\n    SCREENRECT = UPPERLEFT: 223 494,\n                 BOTTOMRIGHT: 273 538,\n                 CREATIONRESOLUTION: 800 600;\n    NAME = \"Bar.wnd:Button\";\n    STATUS = ENABLED+IMAGE;\n    INPUTCALLBACK = \"GameWinBlockInput\";\n    TEXT = \"GUI:Close\";\n    ENABLEDDRAWDATA = IMAGE: SAButton, COLOR: 1 2 3 4,\n                      IMAGE: NoImage, COLOR: 1 2 3 4;\n  END\n  ENDALLCHILDREN\n  DRAWCALLBACK = \"W3DNoDraw\";\nEND\n";
        let windows = super::parse(text).unwrap();
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0].name, "Bar.wnd:Parent");
        assert_eq!(windows[0].rect, [0, 416, 799, 599]);
        assert_eq!(windows[0].draw, "W3DNoDraw");
        assert!(windows[0].has("SEE_THRU") && windows[0].image.is_none());
        assert_eq!(windows[1].parent, Some(0));
        assert_eq!(windows[1].rect, [223, 494, 273, 538]);
        assert_eq!(windows[1].input, "GameWinBlockInput");
        assert_eq!(windows[1].image.as_deref(), Some("SAButton"));
        assert_eq!(windows[1].text.as_deref(), Some("GUI:Close"));
        assert!(super::parse("WINDOW\nNAME = \"x\";\n").is_err());
    }
}
