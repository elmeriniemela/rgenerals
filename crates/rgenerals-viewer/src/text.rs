//! HUD text in the original's TrueType faces (`FontCharsClass`, `Render2DSentenceClass`).
//! The original asks GDI for Arial, Times New Roman and Courier New at 96 DPI and draws whole-pixel
//! advances without kerning; "Generals" is Arial squeezed to an average width of 40% of
//! its height (`Create_GDI_Font`). The faces come read-only from the system's font
//! folders, falling back to the metric-compatible Liberation faces, then DejaVu.
//! Glyphs rasterize at the window's pixel size into the HUD atlas's bottom band.
use ab_glyph::{Font as _, FontVec, PxScale, ScaleFont as _};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, sync::OnceLock};

pub use rgenerals_assets::wnd::Font;

/// Atlas rows reserved for glyphs, below the packed MappedImages.
pub const ROWS: u32 = 512;
pub const TOP: u32 = crate::ui_art::IMAGES;
const SIZE: u32 = crate::ui_art::SIZE;
/// Arial's OS/2 `xAvgCharWidth` per em, GDI's average width for `lfWidth` scaling.
const ARIAL_AVERAGE: f32 = 904.0 / 2048.0;

struct Faces {
    /// Sans (Arial), serif (Times New Roman) and monospace (Courier New), regular and
    /// bold.
    faces: [[Option<FontVec>; 2]; 3],
}
fn faces() -> &'static Faces {
    static FACES: OnceLock<Faces> = OnceLock::new();
    FACES.get_or_init(|| {
        let files = font_files();
        let load = |names: &[&str]| {
            names.iter().find_map(|n| {
                let bytes = std::fs::read(files.get(*n)?).ok()?;
                FontVec::try_from_vec(bytes).ok()
            })
        };
        let face =
            |regular: &[&str], bold: &[&str]| [load(regular), load(bold).or_else(|| load(regular))];
        Faces {
            faces: [
                face(
                    &["arial.ttf", "liberationsans-regular.ttf", "dejavusans.ttf"],
                    &[
                        "arialbd.ttf",
                        "liberationsans-bold.ttf",
                        "dejavusans-bold.ttf",
                    ],
                ),
                face(
                    &[
                        "times.ttf",
                        "liberationserif-regular.ttf",
                        "dejavuserif.ttf",
                    ],
                    &[
                        "timesbd.ttf",
                        "liberationserif-bold.ttf",
                        "dejavuserif-bold.ttf",
                    ],
                ),
                face(
                    &[
                        "cour.ttf",
                        "liberationmono-regular.ttf",
                        "dejavusansmono.ttf",
                    ],
                    &[
                        "courbd.ttf",
                        "liberationmono-bold.ttf",
                        "dejavusansmono-bold.ttf",
                    ],
                ),
            ],
        }
    })
}
/// Lowercased file name -> path for every font in the usual system and user folders.
fn font_files() -> HashMap<String, PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut dirs: Vec<PathBuf> = [
        "/usr/share/fonts",
        "/usr/local/share/fonts",
        "/Library/Fonts",
        "/System/Library/Fonts/Supplemental",
        "C:\\Windows\\Fonts",
    ]
    .map(PathBuf::from)
    .into();
    dirs.extend(
        home.iter()
            .flat_map(|h| [h.join(".local/share/fonts"), h.join(".fonts")]),
    );
    let mut files = HashMap::new();
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path);
            } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                files.entry(name.to_ascii_lowercase()).or_insert(path);
            }
        }
    }
    files
}

/// A face at one pixel size, as `FontCharsClass` holds it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    /// 0 sans, 1 serif, 2 monospace.
    family: u8,
    bold: bool,
    generals: bool,
    /// `-MulDiv(PointSize, 96, 72)`: the em height in pixels.
    em: u32,
}
impl Key {
    fn of(font: &Font) -> Self {
        Key {
            family: if font.name.eq_ignore_ascii_case("Times New Roman") {
                1
            } else if font.name.eq_ignore_ascii_case("Courier New") {
                2
            } else {
                0
            },
            bold: font.bold,
            generals: font.name == "Generals",
            em: (font.size * 96 + 36) / 72,
        }
    }
    fn face(self) -> Option<&'static FontVec> {
        faces().faces[usize::from(self.family)][usize::from(self.bold)].as_ref()
    }
    fn scale(self, face: &FontVec) -> PxScale {
        let em = self.em as f32;
        let y = em * face.height_unscaled() / face.units_per_em().unwrap_or(2048.0);
        // Generals: lfWidth = (Int)(em * 0.40) over Arial's average width.
        let x = if self.generals {
            y * (em * 0.40).floor() / (em * ARIAL_AVERAGE)
        } else {
            y
        };
        PxScale { x, y }
    }
    /// `CharHeight` (tmHeight) and the ascent in pixels.
    fn metrics(self) -> (f32, f32) {
        let Some(face) = self.face() else {
            return (0.0, 0.0);
        };
        let scaled = face.as_scaled(self.scale(face));
        let ascent = scaled.ascent().round();
        (ascent - scaled.descent().round(), ascent)
    }
    /// `Get_Char_Spacing`: the GDI extent in whole pixels, one wider for 'W'.
    fn advance(self, ch: char) -> f32 {
        let Some(face) = self.face() else {
            return 0.0;
        };
        let scaled = face.as_scaled(self.scale(face));
        scaled.h_advance(face.glyph_id(ch)).round() + f32::from(u8::from(ch == 'W'))
    }
}

#[derive(Clone, Copy)]
struct Glyph {
    uv: [f32; 4],
    /// Pixel offset from the pen at the line's top, and pixel size.
    at: [f32; 2],
    size: [f32; 2],
}
struct Cache {
    /// The window in pixels; the HUD canvas is 800x600 stretched over it.
    screen: [f32; 2],
    glyphs: HashMap<(Key, char), Option<Glyph>>,
    pixels: Vec<u8>,
    cursor: [u32; 2],
    row: u32,
    dirty: bool,
    full: bool,
}
impl Default for Cache {
    fn default() -> Self {
        Cache {
            screen: [crate::render::WIDTH, crate::render::HEIGHT],
            glyphs: HashMap::new(),
            pixels: vec![0; (SIZE * ROWS * 4) as usize],
            cursor: [0; 2],
            row: 0,
            dirty: true,
            full: false,
        }
    }
}
thread_local! {
    static CACHE: RefCell<Cache> = RefCell::default();
}
impl Cache {
    fn scale(&self) -> [f32; 2] {
        [
            self.screen[0] / crate::render::WIDTH,
            self.screen[1] / crate::render::HEIGHT,
        ]
    }
    fn glyph(&mut self, key: Key, ch: char) -> Option<Glyph> {
        if let Some(&g) = self.glyphs.get(&(key, ch)) {
            return g;
        }
        let face = key.face()?;
        let scaled = face.as_scaled(key.scale(face));
        let (_, ascent) = key.metrics();
        let mut glyph = scaled.scaled_glyph(ch);
        glyph.position = ab_glyph::point(0.0, ascent);
        let made = face.outline_glyph(glyph).and_then(|outline| {
            let bounds = outline.px_bounds();
            let [w, h] = [bounds.width() as u32, bounds.height() as u32];
            if self.cursor[0] + w + 1 > SIZE {
                self.cursor = [0, self.cursor[1] + self.row + 1];
                self.row = 0;
            }
            if self.cursor[1] + h + 1 > ROWS {
                self.full = true;
                return None;
            }
            let [x, y] = self.cursor;
            outline.draw(|px, py, coverage| {
                let i = (((y + py) * SIZE + x + px) * 4) as usize;
                self.pixels[i..i + 4].copy_from_slice(&[
                    255,
                    255,
                    255,
                    (coverage.clamp(0.0, 1.0) * 255.0).round() as u8,
                ]);
            });
            self.cursor[0] += w + 1;
            self.row = self.row.max(h);
            self.dirty = true;
            let [s, t] = [SIZE as f32, crate::ui_art::HEIGHT as f32];
            Some(Glyph {
                uv: [
                    x as f32 / s,
                    (TOP + y) as f32 / t,
                    (x + w) as f32 / s,
                    (TOP + y + h) as f32 / t,
                ],
                at: [bounds.min.x, bounds.min.y],
                size: [w as f32, h as f32],
            })
        });
        if !self.full {
            self.glyphs.insert((key, ch), made);
        }
        made
    }
}

/// The window's pixel size, which glyphs rasterize at.
pub fn set_screen([width, height]: [u32; 2]) {
    CACHE.with_borrow_mut(|c| {
        let screen = [width as f32, height as f32];
        if c.screen != screen {
            *c = Cache {
                screen,
                ..Cache::default()
            };
        }
    });
}
/// Starts a frame; a band filled during the last frame is cleared.
pub fn begin_frame() {
    CACHE.with_borrow_mut(|c| {
        if c.full {
            let screen = c.screen;
            *c = Cache {
                screen,
                ..Cache::default()
            };
        }
    });
}
/// The glyph band's pixels when they changed since the last call.
pub fn take_upload() -> Option<Vec<u8>> {
    CACHE.with_borrow_mut(|c| std::mem::take(&mut c.dirty).then(|| c.pixels.clone()))
}
/// Uploads the band again (the atlas texture was replaced).
pub fn mark_dirty() {
    CACHE.with_borrow_mut(|c| c.dirty = true);
}
/// `GlobalLanguage::adjustFontSize`: header template, tooltip and caption fonts grow
/// with the display width by `ResolutionFontAdjustment`, at most doubling.
pub fn adjust(font: &Font, adjustment: f32) -> Font {
    let width = CACHE.with_borrow(|c| c.screen[0]);
    let factor = (1.0 + (width / 800.0 - 1.0) * adjustment).clamp(1.0, 2.0);
    Font {
        size: (font.size as f32 * factor).floor() as u32,
        ..font.clone()
    }
}
/// One window pixel in canvas units.
pub fn pixel() -> [f32; 2] {
    CACHE.with_borrow(Cache::scale).map(|s| 1.0 / s)
}
/// A line's width in canvas units.
pub fn width(font: &Font, text: &str) -> f32 {
    let key = Key::of(font);
    let pixels: f32 = text.chars().map(|ch| key.advance(ch)).sum();
    pixels / CACHE.with_borrow(Cache::scale)[0]
}
/// `CharHeight` in canvas units.
pub fn height(font: &Font) -> f32 {
    Key::of(font).metrics().0 / CACHE.with_borrow(Cache::scale)[1]
}
/// `Build_Sentence`'s word wrap at `wrap` canvas units: lines break at spaces before
/// a word would pass the width, and at newlines.
pub fn wrap(font: &Font, text: &str, wrap: f32) -> Vec<String> {
    let mut lines = vec![];
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split(' ') {
            let candidate = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && width(font, &candidate) > wrap {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            } else {
                line = candidate;
            }
        }
        lines.push(line);
    }
    lines
}
/// The glyph quads of one line whose top-left is at `at` in canvas units: each quad's
/// canvas rectangle and atlas UVs, snapped to whole window pixels.
pub fn quads(font: &Font, text: &str, at: [f32; 2]) -> Vec<([f32; 4], [f32; 4])> {
    let key = Key::of(font);
    CACHE.with_borrow_mut(|c| {
        let scale = c.scale();
        let mut pen = [(at[0] * scale[0]).round(), (at[1] * scale[1]).round()];
        let mut out = vec![];
        for ch in text.chars() {
            if ch == '\n' {
                pen = [(at[0] * scale[0]).round(), pen[1] + key.metrics().0];
                continue;
            }
            if let Some(g) = c.glyph(key, ch) {
                let x = pen[0] + g.at[0];
                let y = pen[1] + g.at[1];
                out.push((
                    [
                        x / scale[0],
                        y / scale[1],
                        g.size[0] / scale[0],
                        g.size[1] / scale[1],
                    ],
                    g.uv,
                ));
            }
            pen[0] += key.advance(ch);
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived `adjustFontSize`: 1600 wide with the stock 0.7 adjustment grows
    /// 15 point fonts by 1.7 to 25; narrow windows keep the size and the factor stops
    /// at 2.
    #[test]
    fn font_sizes_follow_the_display_width() {
        let font = Font {
            name: "Generals".into(),
            size: 15,
            bold: false,
        };
        set_screen([1600, 1200]);
        assert_eq!(adjust(&font, 0.7).size, 25);
        set_screen([640, 480]);
        assert_eq!(adjust(&font, 0.7).size, 15);
        set_screen([4000, 3000]);
        assert_eq!(adjust(&font, 0.7).size, 30);
        assert_eq!(Key::of(&font).em, 20);
        assert!(Key::of(&font).generals && Key::of(&font).family == 0);
        // With an Arial face installed, "Generals" is Arial at 40% average width.
        set_screen([800, 600]);
        let arial = Font {
            name: "Arial".into(),
            ..font.clone()
        };
        if Key::of(&arial).face().is_some() {
            let [narrow, wide] = [&font, &arial].map(|f| width(f, "RETURN TO GAME"));
            assert!(narrow < wide && narrow > wide * 0.8, "{narrow} {wide}");
            assert_eq!(height(&font), height(&arial));
            assert!(!quads(&arial, "Ok", [10.0, 10.0]).is_empty());
        }
    }
}
