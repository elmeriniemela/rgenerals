//! GadgetListBox's scrolling (presentation only): `displayPos` in pixels over rows of
//! `height + 1` (`computeTotalHeight`), `adjustDisplay`'s row-aligned steps from the
//! wheel (GadgetListBoxInput) and the up and down buttons (GadgetListBoxSystem's
//! GBM_SELECTED), and the GadgetVerticalSlider child: a fixed 21 by 22 thumb dragged
//! pixel by pixel (GGM_LEFT_DRAG, GSM_SLIDER_TRACK) and a track click paging it by a
//! fifth of the slider (GWM_LEFT_UP). The children's places are
//! GadgetListBoxCreateScrollbar's: 21 by 22 buttons two pixels in from the right edge,
//! the slider three pixels under the up button.

/// The scroll buttons' size (`buttonWidth`, `buttonHeight`); the thumb is as wide and
/// one pixel taller (`width + 1`).
const BUTTON: [f32; 2] = [21.0, 22.0];
/// The scroll bar's width, which the rows' text leaves free with 3 more pixels.
pub const WIDTH: f32 = BUTTON[0];
/// `TOTAL_OUTLINE_HEIGHT`.
const OUTLINE: i32 = 2;

/// One list box's layout this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    /// The list box window: the display area (`displayHeight`), without a title.
    pub rect: [f32; 4],
    /// A row's height plus its gap (`listData[i].height + 1`).
    pub line: f32,
    /// `endPos`.
    pub rows: usize,
}
impl Geometry {
    fn line(&self) -> i32 {
        (self.line.round() as i32).max(1)
    }
    /// `listData[row].listHeight`: the bottom of the row from the list's top.
    fn list_height(&self, row: usize) -> i32 {
        (row as i32 + 1) * self.line()
    }
    /// `totalHeight`.
    fn total(&self) -> i32 {
        self.rows as i32 * self.line()
    }
    /// `displayHeight`.
    fn display(&self) -> i32 {
        self.rect[3] as i32
    }
    pub fn up_button(&self) -> [f32; 4] {
        let [x, y, w, _] = self.rect;
        [x + w - BUTTON[0] - 2.0, y + 2.0, BUTTON[0], BUTTON[1]]
    }
    pub fn down_button(&self) -> [f32; 4] {
        let [x, y, w, h] = self.rect;
        [
            x + w - BUTTON[0] - 2.0,
            y + h - BUTTON[1] - 2.0,
            BUTTON[0],
            BUTTON[1],
        ]
    }
    pub fn slider(&self) -> [f32; 4] {
        let [x, y, w, h] = self.rect;
        [
            x + w - BUTTON[0] - 2.0,
            y + BUTTON[1] + 3.0,
            BUTTON[0],
            h - 2.0 * BUTTON[1] - 6.0,
        ]
    }
    fn thumb_height(&self) -> f32 {
        BUTTON[0] + 1.0
    }
    /// The slider's `maxVal`.
    fn max_val(&self) -> i32 {
        (self.total() - (self.display() - OUTLINE) + 1).max(0)
    }
    /// The slider's `numTicks`: thumb pixels per position.
    fn ticks(&self) -> f32 {
        (self.slider()[3] - self.thumb_height()) / self.max_val() as f32
    }
}

/// A click in a list box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Press {
    /// A row (GLM_SELECTED).
    Row(usize),
    /// The scroll bar's buttons, thumb or track.
    Bar,
    /// The list below its last row.
    Empty,
}

/// One list box's scroll state.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Scroll {
    /// `displayPos`: the pixels scrolled off the top.
    pub pos: i32,
    /// The thumb's offset in the slider; `None` while `maxVal` is 0, where
    /// GSM_SET_SLIDER moves it out of sight (0 times an infinite `numTicks`).
    thumb: Option<f32>,
    /// The cursor's offset from the dragged thumb's top.
    grab: Option<f32>,
    /// The rows, row height and display height last laid out.
    laid_out: Option<(usize, i32, i32)>,
}
impl Scroll {
    /// `computeTotalHeight`'s `adjustDisplay(0)` when the rows or their layout changed.
    pub fn synced(mut self, g: &Geometry) -> Scroll {
        let key = (g.rows, g.line(), g.display());
        if self.laid_out != Some(key) {
            self.laid_out = Some(key);
            self.adjust(g, 0);
        }
        self
    }
    /// `getListboxTopEntry`: the first row whose bottom is below `displayPos`.
    pub fn top(&self, g: &Geometry) -> usize {
        let row = (self.pos.max(0) / g.line()) as usize;
        if row < g.rows { row } else { 0 }
    }
    /// `adjustDisplay`: the top row moved by `delta`, `displayPos` just inside it, and
    /// the slider set to match.
    fn adjust(&mut self, g: &Geometry, delta: i32) {
        let mut entry = self.top(g) as i32 + delta;
        if entry < 0 {
            entry = 0;
        } else if entry >= g.rows as i32 {
            entry = g.rows as i32 - 1;
        }
        self.pos = if entry > 0 {
            g.list_height(entry as usize - 1) + 1
        } else {
            0
        };
        self.set_slider(g, g.max_val() - self.pos);
    }
    /// GSM_SET_SLIDER: positions outside the slider's range leave the thumb.
    fn set_slider(&mut self, g: &Geometry, position: i32) {
        let max = g.max_val();
        if (0..=max).contains(&position) {
            self.thumb = (max > 0).then(|| ((max - position) as f32 * g.ticks()).trunc());
        }
    }
    /// The thumb's screen rectangle, if shown.
    pub fn thumb(&self, g: &Geometry) -> Option<[f32; 4]> {
        let s = g.slider();
        self.thumb
            .map(|t| [s[0], s[1] + t, BUTTON[0], g.thumb_height()])
    }
    /// GadgetListBoxInput's wheel: down while the last row ends below the display, up
    /// a row at a time.
    pub fn wheel(&mut self, g: &Geometry, up: bool) {
        *self = self.synced(g);
        if g.rows == 0 {
            return;
        }
        if up {
            self.adjust(g, -1);
        } else if g.total() > g.display() + self.pos {
            self.adjust(g, 1);
        }
    }
    /// The up and down buttons' GBM_SELECTED.
    fn step(&mut self, g: &Geometry, up: bool) {
        if up {
            if self.pos > 0 {
                self.adjust(g, -1);
            }
        } else if self.pos + g.display() <= g.total() {
            self.adjust(g, 1);
        }
    }
    /// A left press at `cursor`: the buttons step, the thumb is grabbed, the track
    /// pages, and a row is the first whose bottom is below the cursor's height plus
    /// `displayPos` (measured from the window's top, not the text's).
    pub fn press(&mut self, g: &Geometry, cursor: [f32; 2]) -> Option<Press> {
        *self = self.synced(g);
        let inside = |r: [f32; 4]| {
            cursor[0] >= r[0]
                && cursor[0] < r[0] + r[2]
                && cursor[1] >= r[1]
                && cursor[1] < r[1] + r[3]
        };
        if !inside(g.rect) {
            return None;
        }
        if inside(g.up_button()) {
            self.step(g, true);
            return Some(Press::Bar);
        }
        if inside(g.down_button()) {
            self.step(g, false);
            return Some(Press::Bar);
        }
        let slider = g.slider();
        if inside(slider) {
            match self.thumb(g) {
                Some(t) if inside(t) => self.grab = Some(cursor[1] - t[1]),
                _ => self.page(g, cursor[1]),
            }
            return Some(Press::Bar);
        }
        if cursor[0] >= slider[0] {
            return Some(Press::Bar);
        }
        Some(self.row_at(g, cursor).map_or(Press::Empty, Press::Row))
    }
    /// The row under `cursor`, left of the scroll bar.
    pub fn row_at(&self, g: &Geometry, cursor: [f32; 2]) -> Option<usize> {
        let s = self.synced(g);
        let r = g.rect;
        if cursor[0] < r[0]
            || cursor[0] >= g.slider()[0]
            || cursor[1] < r[1]
            || cursor[1] >= r[1] + r[3]
        {
            return None;
        }
        let at = (cursor[1] - r[1]) as i32 + s.pos;
        for row in 0..g.rows {
            if row > 0 && g.list_height(row - 1) > s.pos + g.display() {
                break;
            }
            if g.list_height(row) > at {
                return Some(row);
            }
        }
        None
    }
    /// The slider's GWM_LEFT_UP off the thumb: the thumb's center jumps a fifth of the
    /// slider toward the cursor, at most to it, then tracks as a drag.
    fn page(&mut self, g: &Geometry, mouse_y: f32) {
        let [_, y, _, h] = g.slider();
        let (size, thumb) = (h as i32, g.thumb_height() as i32);
        let center = self.thumb.unwrap_or(0.0) as i32 + thumb / 2;
        let page = size / 5;
        let click = (mouse_y - y) as i32;
        let mut at = if click >= center {
            (center + page).min(click)
        } else {
            (center - page).max(click)
        };
        // The lower bound mixes in the slider's screen height, as the original does.
        if at > y as i32 + size - thumb / 2 {
            at = y as i32 + size - thumb / 2;
        }
        if at < thumb / 2 {
            at = thumb / 2;
        }
        self.thumb = Some((at - thumb / 2) as f32);
        self.track(g, mouse_y);
    }
    /// The grabbed thumb follows the cursor within the slider.
    pub fn drag(&mut self, g: &Geometry, cursor: [f32; 2]) {
        let Some(grab) = self.grab else {
            return;
        };
        *self = self.synced(g);
        let [_, y, _, h] = g.slider();
        let most = (h - g.thumb_height()).max(0.0);
        self.thumb = Some((cursor[1] - grab - y).round().clamp(0.0, most));
        self.track(g, cursor[1]);
    }
    pub fn release(&mut self) {
        self.grab = None;
    }
    pub fn dragging(&self) -> bool {
        self.grab.is_some()
    }
    /// GadgetVerticalSliderSystem's GGM_LEFT_DRAG, then the list's GSM_SLIDER_TRACK.
    fn track(&mut self, g: &Geometry, mouse_y: f32) {
        let [_, y, _, h] = g.slider();
        let max = g.max_val();
        let thumb_h = g.thumb_height();
        let position = if mouse_y > y + h {
            self.set_slider(g, 0);
            0
        } else if mouse_y < y {
            self.set_slider(g, max);
            max
        } else {
            let t = self.thumb.unwrap_or(0.0);
            if t <= 0.0 {
                self.thumb = Some(0.0);
                max
            } else if t + thumb_h >= h {
                self.thumb = Some(h - thumb_h);
                0
            } else {
                max - ((t / g.ticks()) as i32).min(max)
            }
        };
        self.pos = (max - position).min(g.total() - g.display() + 1).max(0);
    }
    /// GadgetListBoxAddEntry's AUTOSCROLL for a newly added last row: a row at a time
    /// while its bottom reaches the display's.
    pub fn autoscroll(&mut self, g: &Geometry) {
        *self = self.synced(g);
        if g.rows == 0 {
            return;
        }
        while g.list_height(g.rows - 1) >= self.pos + g.display() {
            let before = self.pos;
            self.adjust(g, 1);
            if self.pos == before {
                break;
            }
        }
    }
    /// GLM_UPDATE_DISPLAY: the row at the top unless that passes the list's end.
    pub fn show(&mut self, g: &Geometry, row: usize) {
        *self = self.synced(g);
        self.pos = if row > 0 {
            g.list_height(row - 1) + 1
        } else {
            0
        };
        if self.pos + g.display() >= g.total() {
            self.pos = g.total() - g.display();
        }
        self.pos = self.pos.max(0);
        self.adjust(g, 0);
    }
    /// The rows drawn and each one's offset from the text's top (`drawY`), to be
    /// clipped to the window between one pixel in from its top and bottom.
    pub fn shown(&self, g: &Geometry) -> impl Iterator<Item = (usize, f32)> + '_ {
        let g = *g;
        (0..g.rows)
            .take_while(move |&row| row == 0 || g.list_height(row - 1) <= self.pos + g.display())
            .filter(move |&row| g.list_height(row) >= self.pos)
            .map(move |row| (row, (row as i32 * g.line() - self.pos) as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Twenty rows of 12 pixels in a 150 pixel list, its slider 100 pixels tall.
    fn list() -> Geometry {
        Geometry {
            rect: [0.0, 0.0, 200.0, 150.0],
            line: 12.0,
            rows: 20,
        }
    }

    /// Source-derived `adjustDisplay` and the wheel: each step lands one pixel inside
    /// the next row, and wheeling down stops once the last row's bottom is shown.
    #[test]
    fn wheel_steps_whole_rows_until_the_end_shows() {
        let g = list();
        let mut s = Scroll::default().synced(&g);
        assert_eq!((s.pos, s.top(&g)), (0, 0));
        s.wheel(&g, false);
        assert_eq!((s.pos, s.top(&g)), (13, 1));
        for _ in 0..30 {
            s.wheel(&g, false);
        }
        // 240 > 150 + pos holds through pos 85 (row 7), so the last step reaches row 8.
        assert_eq!((s.pos, s.top(&g)), (97, 8));
        s.wheel(&g, true);
        assert_eq!(s.top(&g), 7);
        // The buttons step while displayPos + 150 <= 240: also from row 7 to 8.
        let mut b = Scroll::default().synced(&g);
        for _ in 0..30 {
            b.step(&g, false);
        }
        assert_eq!(b.top(&g), 8);
    }

    /// Source-derived slider: the thumb sits at displayPos times numTicks, a drag
    /// maps its offset back through maxVal, and leaving the slider's top or bottom
    /// pins the list's start or end.
    #[test]
    fn thumb_drag_tracks_pixels() {
        let g = list();
        let mut s = Scroll::default().synced(&g);
        let slider = g.slider();
        assert_eq!(slider, [177.0, 25.0, 21.0, 100.0]);
        // maxVal = 240 - 148 + 1 = 93; numTicks = (100 - 22) / 93.
        let t = s.thumb(&g).unwrap();
        assert_eq!((t[1], t[3]), (25.0, 22.0));
        assert_eq!(s.press(&g, [180.0, 30.0]), Some(Press::Bar));
        assert!(s.dragging());
        s.drag(&g, [180.0, 30.0 + 39.0]);
        let ticks = 78.0 / 93.0;
        assert_eq!(s.pos, (39.0 / ticks) as i32);
        assert_eq!(s.thumb(&g).unwrap()[1], 25.0 + 39.0);
        s.drag(&g, [180.0, 500.0]);
        assert_eq!(s.pos, 240 - 150 + 1);
        s.drag(&g, [180.0, -5.0]);
        assert_eq!((s.pos, s.thumb(&g).unwrap()[1]), (0, 25.0));
        s.release();
        s.drag(&g, [180.0, 90.0]);
        assert_eq!(s.pos, 0);
    }

    /// Source-derived track click: the thumb's center jumps 100 / 5 pixels toward the
    /// cursor; a row click counts from the window's top plus displayPos.
    #[test]
    fn track_pages_and_rows_hit_through_the_scroll() {
        let g = list();
        let mut s = Scroll::default().synced(&g);
        s.press(&g, [180.0, 110.0]);
        assert_eq!(s.thumb(&g).unwrap()[1], 25.0 + 20.0);
        assert!(!s.dragging());
        assert_eq!(s.pos, (20.0 / (78.0 / 93.0)) as i32);
        let mut s = Scroll::default().synced(&g);
        s.wheel(&g, false);
        assert_eq!(s.press(&g, [10.0, 0.0]), Some(Press::Row(1)));
        assert_eq!(s.press(&g, [10.0, 11.0]), Some(Press::Row(2)));
        assert_eq!(s.press(&g, [300.0, 11.0]), None);
        let rows: Vec<_> = s.shown(&g).take(2).collect();
        assert_eq!(rows, [(1, -1.0), (2, 11.0)]);
    }

    /// Source-derived AUTOSCROLL and a list short enough to show whole: the last row
    /// stays in view, and a list with maxVal 0 has no thumb.
    #[test]
    fn autoscroll_follows_the_last_row() {
        let mut g = list();
        let mut s = Scroll::default();
        s.autoscroll(&g);
        assert!(g.list_height(19) < s.pos + g.display());
        assert_eq!(s.top(&g), 8);
        g.rows = 3;
        let s = Scroll::default().synced(&g);
        assert_eq!(s.thumb(&g), None);
    }
}
