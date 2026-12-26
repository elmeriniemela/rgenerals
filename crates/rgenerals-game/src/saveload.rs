//! PopupSaveLoad.cpp: the save and load menu, as the quit menu's PopupSaveLoad.wnd
//! (`SLLT_SAVE_AND_LOAD`) and the main menu's full-screen SaveLoad.wnd
//! (`SLLT_LOAD_ONLY`), with the list boxes the replay menus share.
use crate::listbox::{Geometry, Press, Scroll};
use crate::persist::{self, SaveEntry};
use crate::render::Canvas;
use crate::scene::{self, Look, Skin, bar_font, bar_label, bar_window, inside, rect, rgba};
use rgenerals_assets::wnd::Window;
use rgenerals_scenario::templates::ControlBar;
use std::path::{Path, PathBuf};

/// A list box row: each column's text and the row's color.
pub type Row = (Vec<String>, [u8; 4]);

/// A list box's row height (its font, at least 11 pixels, and the row gap).
pub fn line(bar: &ControlBar, w: &Window) -> f32 {
    crate::text::height(&bar_font(bar, w)).max(11.0) + 1.0
}
/// A list box's layout over `rows` rows.
pub fn geometry(bar: &ControlBar, w: &Window, rows: usize) -> Geometry {
    Geometry {
        rect: rect(w),
        line: line(bar, w),
        rows,
    }
}
/// W3DGadgetListBoxImageDraw over `rows`: the box, then each shown row (the
/// selection's hilite bar and each column's text at its COLUMNSWIDTH percentage)
/// clipped inside the box, and the scroll bar.
#[allow(clippy::too_many_arguments)]
pub fn draw_list(
    c: &mut Canvas,
    skin: &Skin,
    w: &Window,
    rows: &[Row],
    selected: Option<usize>,
    scroll: &Scroll,
    disabled: bool,
) {
    draw_rows(
        c,
        skin,
        w,
        rows,
        selected,
        scroll,
        disabled,
        (&|_| None, [0.0; 2]),
    );
}
/// `draw_list` with an image in each row's first cell (GadgetListBoxAddEntryImage
/// at `size`), whose height sets the row's.
pub fn draw_list_icons(
    c: &mut Canvas,
    skin: &Skin,
    w: &Window,
    rows: &[Row],
    icon: &dyn Fn(usize) -> Option<crate::ui_art::Region>,
    size: [f32; 2],
) {
    let scroll = Scroll::default();
    draw_rows(c, skin, w, rows, None, &scroll, false, (icon, size));
}
#[allow(clippy::too_many_arguments)]
fn draw_rows(
    c: &mut Canvas,
    skin: &Skin,
    w: &Window,
    rows: &[Row],
    selected: Option<usize>,
    scroll: &Scroll,
    disabled: bool,
    (icon, size): (&dyn Fn(usize) -> Option<crate::ui_art::Region>, [f32; 2]),
) {
    let at = rect(w);
    let data = if disabled { &w.disabled } else { &w.enabled };
    if let Some(d) = data.first() {
        scene::box_and_border(c, at, d.color, d.border);
    }
    let font = bar_font(skin.bar, w);
    let mut g = geometry(skin.bar, w, rows.len());
    g.line = g.line.max(size[1] + 1.0);
    let line = g.line;
    let scroll = scroll.synced(&g);
    let width = at[2] - crate::listbox::WIDTH - 3.0;
    let widths = w.numbers("COLUMNSWIDTH");
    let top = at[1] + 4.0;
    c.clip = Some([
        at[0] + 1.0,
        top - 3.0,
        at[0] + width - 1.0,
        at[1] + at[3] - 1.0,
    ]);
    for (n, dy) in scroll.shown(&g) {
        let (columns, color) = &rows[n];
        let y = top + dy;
        if Some(n) == selected {
            let piece = |i: usize| {
                w.hilite
                    .get(i)
                    .and_then(|d| d.image.as_deref())
                    .and_then(|n| skin.art(n))
            };
            if let (Some(l), Some(r), Some(m)) = (piece(1), piece(2), piece(3)) {
                scene::three_piece(c, [at[0] + 1.0, y, width - 1.0, line], [l, m, r]);
            }
        }
        let mut x = at[0] + 2.0;
        if let Some(r) = icon(n) {
            c.image([x, y, size[0], size[1]], r.uv, [1.0; 3]);
        }
        for (i, text) in columns.iter().enumerate() {
            c.text_dropped(x, y, &font, text, [rgba(*color), [0.0, 0.0, 0.0, 1.0]]);
            let percent = widths.get(i).copied().unwrap_or(100) as f32;
            x += (width * percent / 100.0).trunc();
        }
    }
    c.clip = None;
    crate::shell::scroll_bar(c, skin, w, &g, &scroll);
}

/// SaveLoadLayoutType.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Layout {
    SaveAndLoad,
    LoadOnly,
}
/// The confirmation parent shown over the list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Confirm {
    Load,
    Overwrite,
    SaveDesc,
    Delete,
}
/// What the menu asks of its host.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Back (`closeSaveMenu` or the shell's pop).
    Close,
    /// `doLoadGame` of the save.
    Load(PathBuf),
    /// `GameState::saveGame`: over the listed file, or a new one.
    Save {
        file: Option<String>,
        description: String,
    },
}
pub struct Menu {
    /// `PopupSaveLoad.wnd:` or `SaveLoad.wnd:`.
    pub prefix: &'static str,
    pub layout: Layout,
    dir: PathBuf,
    /// The list's entries: `None` is the "New Save Game" row.
    entries: Vec<Option<SaveEntry>>,
    selected: Option<usize>,
    scroll: Scroll,
    pub confirm: Option<Confirm>,
    /// EntryDesc's text and the default description (the map name).
    pub desc: String,
    default_desc: String,
    last_click: Option<(u32, usize)>,
}
impl Menu {
    /// SaveLoadMenuInit / SaveLoadMenuFullScreenInit: the confirmations hidden and
    /// the list populated.
    pub fn new(prefix: &'static str, layout: Layout, dir: &Path, default_desc: String) -> Self {
        let mut menu = Self {
            prefix,
            layout,
            dir: dir.to_owned(),
            entries: vec![],
            selected: None,
            scroll: Scroll::default(),
            confirm: None,
            desc: String::new(),
            default_desc,
            last_click: None,
        };
        menu.populate();
        menu
    }
    /// `populateSaveGameListbox`, selecting the first row.
    fn populate(&mut self) {
        self.entries.clear();
        if self.layout != Layout::LoadOnly {
            self.entries.push(None);
        }
        self.entries
            .extend(persist::saves(&self.dir).into_iter().map(Some));
        self.selected = (!self.entries.is_empty()).then_some(0);
        self.scroll = Scroll::default();
    }
    fn selected_save(&self) -> Option<&SaveEntry> {
        self.entries.get(self.selected?)?.as_ref()
    }
    fn rows(&self, bar: &ControlBar) -> Vec<Row> {
        let mut count = 0;
        self.entries
            .iter()
            .map(|e| match e {
                None => (
                    vec![bar_label(bar, "GUI:NewSaveGame").to_owned()],
                    [200, 200, 255, 255],
                ),
                Some(save) => {
                    let info = &save.info;
                    let color = if count & 1 == 1 {
                        [255, 255, 255, 255]
                    } else {
                        [170, 170, 235, 255]
                    };
                    count += 1;
                    let label = if info.description.is_empty() {
                        bar_label(bar, &info.map_label).to_owned()
                    } else {
                        info.description.clone()
                    };
                    (
                        vec![label, info.date.time_text(), info.date.date_text()],
                        color,
                    )
                }
            })
            .collect()
    }
    fn parent(confirm: Confirm) -> &'static str {
        match confirm {
            Confirm::Load => "LoadConfirmParent",
            Confirm::Overwrite => "OverwriteConfirmParent",
            Confirm::SaveDesc => "SaveDescParent",
            Confirm::Delete => "DeleteConfirmParent",
        }
    }
    /// `listboxGames->winEnable` and `buttonFrame->winEnable`: a confirmation
    /// disables the list, and all but the description box the buttons too.
    fn frame_enabled(&self) -> bool {
        matches!(self.confirm, None | Some(Confirm::SaveDesc))
    }
    /// updateMenuActions: Save only when saving is allowed, Load and Delete with a
    /// saved game selected.
    fn disabled(&self, short: &str) -> bool {
        match short {
            "ButtonSave" => self.layout == Layout::LoadOnly,
            "ButtonLoad" | "ButtonDelete" => self.selected_save().is_none(),
            _ => false,
        }
    }
    /// The layout with the shown confirmation; `hidden` gives the transitions' hidden
    /// windows.
    pub fn draw(
        &self,
        c: &mut Canvas,
        skin: &Skin,
        frame: u32,
        hidden: &dyn Fn(&Window) -> Option<bool>,
    ) {
        let rows = self.rows(skin.bar);
        let parents = [
            Confirm::Load,
            Confirm::Overwrite,
            Confirm::SaveDesc,
            Confirm::Delete,
        ];
        scene::draw_layout_with(
            c,
            skin.bar,
            self.prefix,
            |w| {
                let short = w.name.strip_prefix(self.prefix).unwrap_or_default();
                match parents.iter().find(|&&p| Self::parent(p) == short) {
                    Some(&p) => self.confirm != Some(p),
                    None => hidden(w).unwrap_or_else(|| w.has("HIDDEN")),
                }
            },
            |c, short, w| {
                match short {
                    "ListboxGames" => {
                        let disabled = self.confirm.is_some();
                        draw_list(c, skin, w, &rows, self.selected, &self.scroll, disabled);
                        return Some(());
                    }
                    "EntryDesc" => {
                        let caret = (frame / 15).is_multiple_of(2);
                        let text = if caret {
                            format!("{}_", self.desc)
                        } else {
                            self.desc.clone()
                        };
                        crate::shell::text_entry(c, skin, w, rect(w), 0, &text, None);
                        return Some(());
                    }
                    _ => {}
                }
                let look = Look {
                    disabled: self.disabled(short),
                    ..Look::default()
                };
                if w.draw != "W3DNoDraw" && !w.has("SEE_THRU") {
                    scene::draw_window(c, skin, w, &look);
                }
                Some(())
            },
        );
    }
    /// The enabled buttons under the cursor.
    fn button(&self, skin: &Skin) -> Option<&'static str> {
        let mut names: Vec<&'static str> = vec![];
        if self.frame_enabled() {
            names.extend(["ButtonSave", "ButtonLoad", "ButtonDelete", "ButtonBack"]);
        }
        names.extend(match self.confirm {
            Some(Confirm::Load) => ["ButtonLoadConfirm", "ButtonLoadCancel"],
            Some(Confirm::Overwrite) => ["ButtonOverwriteConfirm", "ButtonOverwriteCancel"],
            Some(Confirm::SaveDesc) => ["ButtonSaveDescConfirm", "ButtonSaveDescCancel"],
            Some(Confirm::Delete) => ["ButtonDeleteConfirm", "ButtonDeleteCancel"],
            None => ["", ""],
        });
        // The confirmations sit over the frame: theirs take the click first.
        names.into_iter().rev().find(|&name| {
            !name.is_empty()
                && !self.disabled(name)
                && bar_window(skin.bar, &format!("{}{name}", self.prefix))
                    .is_some_and(|w| inside(skin.cursor, rect(w)))
        })
    }
    /// A left click: the button's GBM_SELECTED or the list's GLM_SELECTED (a second
    /// click on the row within 12 frames is GLM_DOUBLE_CLICKED). The flag says a
    /// button was pressed.
    pub fn press(&mut self, skin: &Skin, frame: u32) -> (bool, Option<Outcome>) {
        if let Some(name) = self.button(skin) {
            return (true, self.select(name));
        }
        if self.confirm.is_some() {
            return (false, None);
        }
        let Some(w) = bar_window(skin.bar, &format!("{}ListboxGames", self.prefix)) else {
            return (false, None);
        };
        let g = geometry(skin.bar, w, self.entries.len());
        if let Some(Press::Row(row)) = self.scroll.press(&g, skin.cursor) {
            let double = self
                .last_click
                .is_some_and(|(f, r)| r == row && frame.saturating_sub(f) <= 12);
            self.last_click = Some((frame, row));
            self.selected = Some(row);
            if double {
                return (false, self.load_pressed());
            }
        }
        (false, None)
    }
    fn list(&self, bar: &ControlBar) -> Option<Geometry> {
        let w = bar_window(bar, &format!("{}ListboxGames", self.prefix))?;
        Some(geometry(bar, w, self.entries.len()))
    }
    pub fn wheel(&mut self, bar: &ControlBar, up: bool) {
        if let Some(g) = self.list(bar) {
            self.scroll.wheel(&g, up);
        }
    }
    /// The held left button moves the list's grabbed thumb.
    pub fn drag(&mut self, bar: &ControlBar, cursor: [f32; 2]) {
        if let Some(g) = self.list(bar) {
            self.scroll.drag(&g, cursor);
        }
    }
    pub fn release(&mut self) {
        self.scroll.release();
    }
    /// processLoadButtonPress: the shell loads at once, a game asks first.
    fn load_pressed(&mut self) -> Option<Outcome> {
        let save = self.selected_save()?;
        if self.layout == Layout::LoadOnly {
            return Some(Outcome::Load(self.dir.join(&save.file)));
        }
        self.confirm = Some(Confirm::Load);
        None
    }
    /// SaveLoadMenuSystem's GBM_SELECTED.
    fn select(&mut self, name: &str) -> Option<Outcome> {
        match name {
            "ButtonLoad" => return self.load_pressed(),
            "ButtonSave" => {
                // setEditDescription: the map name without its extension.
                self.confirm = Some(if self.selected_save().is_none() {
                    self.desc = self.default_desc.clone();
                    Confirm::SaveDesc
                } else {
                    Confirm::Overwrite
                });
            }
            "ButtonDelete" => {
                if self.selected_save().is_some() {
                    self.confirm = Some(Confirm::Delete);
                }
            }
            "ButtonBack" => return Some(Outcome::Close),
            "ButtonDeleteConfirm" => {
                if let Some(save) = self.selected_save() {
                    let _ = std::fs::remove_file(self.dir.join(&save.file));
                }
                self.populate();
                self.confirm = None;
            }
            "ButtonOverwriteConfirm" => {
                self.confirm = None;
                let save = self.selected_save()?;
                return Some(Outcome::Save {
                    file: Some(save.file.clone()),
                    description: save.info.description.clone(),
                });
            }
            "ButtonSaveDescConfirm" => {
                self.confirm = None;
                return Some(Outcome::Save {
                    file: self.selected_save().map(|s| s.file.clone()),
                    description: self.desc.clone(),
                });
            }
            "ButtonLoadConfirm" => {
                self.confirm = None;
                let save = self.selected_save()?;
                return Some(Outcome::Load(self.dir.join(&save.file)));
            }
            "ButtonDeleteCancel"
            | "ButtonOverwriteCancel"
            | "ButtonSaveDescCancel"
            | "ButtonLoadCancel" => self.confirm = None,
            _ => {}
        }
        None
    }
    /// A key: typing into EntryDesc (MAXLEN 128) while it has the focus; Escape is
    /// SaveLoadMenuInput's Back.
    pub fn key(&mut self, escape: bool, backspace: bool, text: Option<&str>) -> Option<Outcome> {
        if escape {
            return Some(Outcome::Close);
        }
        if self.confirm != Some(Confirm::SaveDesc) {
            return None;
        }
        if backspace {
            self.desc.pop();
        } else if let Some(text) = text {
            for ch in text.chars().filter(|c| !c.is_control()) {
                if self.desc.chars().count() < 128 {
                    self.desc.push(ch);
                }
            }
        }
        None
    }
}
