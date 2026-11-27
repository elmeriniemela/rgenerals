//! PopupSaveLoad.cpp: the save and load menu, as the quit menu's PopupSaveLoad.wnd
//! (`SLLT_SAVE_AND_LOAD`) and the main menu's full-screen SaveLoad.wnd
//! (`SLLT_LOAD_ONLY`), with the list boxes the replay menus share.
use crate::persist::{self, SaveEntry};
use crate::render::Canvas;
use crate::scene::{self, Look, Skin, bar_font, bar_label, bar_window, inside, rect, rgba};
use rsage_assets::wnd::Window;
use rsage_scenario::templates::ControlBar;
use std::path::{Path, PathBuf};

/// A list box row: each column's text and the row's color.
pub type Row = (Vec<String>, [u8; 4]);

/// A list box's row height (its font, at least 11 pixels, and the row gap).
pub fn line(bar: &ControlBar, w: &Window) -> f32 {
    crate::text::height(&bar_font(bar, w)).max(11.0) + 1.0
}
/// The rows a list box shows at once.
pub fn visible(bar: &ControlBar, w: &Window) -> usize {
    (((rect(w)[3] - 4.0) / line(bar, w)).floor() as usize).max(1)
}
/// W3DGadgetListBoxImageDraw over `rows`: the box, the selection's hilite bar, each
/// column's text at its COLUMNSWIDTH percentage and the slider.
#[allow(clippy::too_many_arguments)]
pub fn draw_list(
    c: &mut Canvas,
    skin: &Skin,
    w: &Window,
    rows: &[Row],
    selected: Option<usize>,
    top: usize,
    disabled: bool,
) {
    let at = rect(w);
    let data = if disabled { &w.disabled } else { &w.enabled };
    if let Some(d) = data.first() {
        scene::box_and_border(c, at, d.color, d.border);
    }
    let font = bar_font(skin.bar, w);
    let line = line(skin.bar, w);
    let bar_w = crate::shell::scroll_width(skin, w);
    let width = at[2] - bar_w - 3.0;
    let widths = w.numbers("COLUMNSWIDTH");
    let shown = visible(skin.bar, w);
    for (n, (columns, color)) in rows.iter().enumerate().skip(top).take(shown) {
        let y = at[1] + 4.0 + (n - top) as f32 * line;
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
        for (i, text) in columns.iter().enumerate() {
            c.text_dropped(x, y, &font, text, [rgba(*color), [0.0, 0.0, 0.0, 1.0]]);
            let percent = widths.get(i).copied().unwrap_or(100) as f32;
            x += (width * percent / 100.0).trunc();
        }
    }
    crate::shell::scroll_bar(
        c,
        skin,
        w,
        [at[0] + at[2] - bar_w, at[1], bar_w, at[3]],
        top,
        rows.len(),
        shown,
    );
}
/// A click in a list box: a row, or the slider's upper or lower half.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ListClick {
    Row(usize),
    Up,
    Down,
}
pub fn list_click(skin: &Skin, w: &Window, rows: usize, top: usize) -> Option<ListClick> {
    let at = rect(w);
    if !inside(skin.cursor, at) {
        return None;
    }
    if skin.cursor[0] > at[0] + at[2] - crate::shell::scroll_width(skin, w) {
        return Some(if skin.cursor[1] < at[1] + at[3] / 2.0 {
            ListClick::Up
        } else {
            ListClick::Down
        });
    }
    let n = ((skin.cursor[1] - at[1] - 4.0) / line(skin.bar, w)).floor();
    (n >= 0.0)
        .then(|| top + n as usize)
        .filter(|&row| row < rows)
        .map(ListClick::Row)
}
/// Scrolls `top` by one row within the list.
pub fn scroll(top: &mut usize, up: bool, rows: usize, shown: usize) {
    if up {
        *top = top.saturating_sub(1);
    } else {
        *top = (*top + 1).min(rows.saturating_sub(shown));
    }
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
    top: usize,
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
            top: 0,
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
        self.top = 0;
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
                        draw_list(c, skin, w, &rows, self.selected, self.top, disabled);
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
        match list_click(skin, w, self.entries.len(), self.top) {
            Some(ListClick::Row(row)) => {
                let double = self
                    .last_click
                    .is_some_and(|(f, r)| r == row && frame.saturating_sub(f) <= 12);
                self.last_click = Some((frame, row));
                self.selected = Some(row);
                if double {
                    return (false, self.load_pressed());
                }
            }
            Some(click) => {
                let shown = visible(skin.bar, w);
                scroll(
                    &mut self.top,
                    click == ListClick::Up,
                    self.entries.len(),
                    shown,
                );
            }
            None => {}
        }
        (false, None)
    }
    pub fn wheel(&mut self, bar: &ControlBar, up: bool) {
        if let Some(w) = bar_window(bar, &format!("{}ListboxGames", self.prefix)) {
            let shown = visible(bar, w);
            scroll(&mut self.top, up, self.entries.len(), shown);
        }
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
