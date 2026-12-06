//! Script cinematic views. CAMERA_LETTERBOX_BEGIN/END (`ScriptActions::doLetterBoxMode`)
//! hide the control bar at once or slide it back in, and fade W3DDisplay's letterbox
//! bars in or out over a second of wall-clock time (`enableLetterBox`,
//! `renderLetterBox`). CAMERA_BW_MODE_BEGIN/END (`doBlackWhiteMode`) set the tactical
//! view's black-and-white filter, which `ScreenBWFilter::set` fades a drawn frame at a
//! time over the action's frames and switches off once faded out.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.

/// `timeGetTime`: the client's wall clock in milliseconds.
pub fn now_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}

/// `LETTER_BOX_FADE_TIME`, in milliseconds.
const LETTER_BOX_FADE_MS: f32 = 1000.0;

/// The letterbox bars to draw this frame: their black's alpha, the bar height in
/// display pixels, and whether the bottom bar draws (a fade-out draws only the top).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bars {
    pub alpha: f32,
    pub height: f32,
    pub bottom: bool,
}

/// TheDisplay's letterbox and TheTacticalView's black-and-white view filter.
#[derive(Debug, Default)]
pub struct Cinematic {
    /// `m_letterBoxEnabled`, `m_letterBoxFadeLevel` and `m_letterBoxFadeStartTime`.
    letterbox: bool,
    level: f32,
    start_ms: u64,
    /// The view filter is FT_VIEW_BW_FILTER with FM_VIEW_BW_BLACK_AND_WHITE.
    filter: bool,
    /// ScreenBWFilter's `m_fadeFrames`, `m_fadeDirection`, `m_curFadeFrame` and
    /// `m_curFadeValue`.
    fade_frames: i32,
    fade_direction: i32,
    fade_frame: i32,
    fade_value: f32,
    /// The blend the last drawn frame's filter used (None: no filter).
    pub drawn: Option<f32>,
    /// HideControlBar(TRUE) (false) and ShowControlBar(FALSE) (true) calls in order,
    /// for the client's control bar.
    pub bar: Vec<bool>,
}
impl Cinematic {
    /// `doLetterBoxMode`: the control bar first, then `enableLetterBox`. Only a change
    /// restarts the fade; the return is the new `m_zoomLimited`, if it changed.
    pub fn letterbox(&mut self, on: bool, now_ms: u64) -> Option<bool> {
        self.bar.push(!on);
        if on == self.letterbox {
            return None;
        }
        self.letterbox = on;
        self.start_ms = now_ms;
        Some(!on)
    }
    /// `renderLetterBox`: the fade level moves with the time since the last change
    /// (restarting from either end), and a finished fade-out stops drawing.
    pub fn bars(&mut self, now_ms: u64, [width, height]: [f32; 2]) -> Option<Bars> {
        let elapsed = now_ms.saturating_sub(self.start_ms) as f32 / LETTER_BOX_FADE_MS;
        let bottom = if self.letterbox {
            if self.level != 1.0 {
                self.level = elapsed.min(1.0);
            }
            true
        } else {
            if self.level == 0.0 {
                return None;
            }
            self.level = (1.0 - elapsed).max(0.0);
            false
        };
        Some(Bars {
            alpha: (self.level * 255.0) as i32 as f32 / 255.0,
            height: ((height - 9.0 / 16.0 * width) * 0.5).max(0.0),
            bottom,
        })
    }
    /// `doBlackWhiteMode`: begin sets the filter and fades it in; end fades out an
    /// active black-and-white filter and otherwise does nothing.
    pub fn black_white(&mut self, begin: bool, frames: i32) {
        if begin {
            self.filter = true;
        } else if !self.filter {
            return;
        }
        // setFadeParameters keeps the current fade value until the next draw.
        self.fade_frame = 0;
        self.fade_frames = frames;
        self.fade_direction = if begin { 1 } else { -1 };
    }
    /// One drawn frame of `ScreenBWFilter::set`: the filter's blend into the image,
    /// None once off. A finished fade-out clears the view filter on that frame.
    pub fn filter_frame(&mut self) -> Option<f32> {
        self.drawn = self.filter_value();
        self.drawn
    }
    fn filter_value(&mut self) -> Option<f32> {
        if !self.filter {
            return None;
        }
        if self.fade_direction != 0 {
            self.fade_frame += 1;
            let ratio = self.fade_frame as f32 / self.fade_frames as f32;
            if self.fade_frame < self.fade_frames {
                self.fade_value = if self.fade_direction > 0 {
                    ratio
                } else {
                    1.0 - ratio
                };
            } else {
                self.fade_value = if self.fade_direction > 0 { 1.0 } else { 0.0 };
                if self.fade_direction < 0 {
                    self.filter = false;
                }
                self.fade_frame = 0;
                self.fade_direction = 0;
            }
        }
        Some(self.fade_value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived: renderLetterBox fades in over 1000 ms on 4:3 (75 of 600 rows
    /// at 800x600), a fade-out draws only the top bar, and repeating a state neither
    /// restarts the fade nor changes the zoom limit; the control bar still follows.
    #[test]
    fn letterbox_fades_from_its_last_change() {
        let mut c = Cinematic::default();
        assert_eq!(c.bars(0, [800.0, 600.0]), None);
        assert_eq!(c.letterbox(true, 1000), Some(false));
        let half = c.bars(1500, [800.0, 600.0]).unwrap();
        assert_eq!(half.height, 75.0);
        assert!(half.bottom && (half.alpha - 127.0 / 255.0).abs() < 1e-6);
        assert_eq!(c.letterbox(true, 1600), None);
        assert_eq!(c.bars(2000, [800.0, 600.0]).unwrap().alpha, 1.0);
        // A full level stays full however the clock moves.
        assert_eq!(c.bars(1000, [800.0, 600.0]).unwrap().alpha, 1.0);
        assert_eq!(c.letterbox(false, 3000), Some(true));
        let out = c.bars(3250, [800.0, 600.0]).unwrap();
        assert!(!out.bottom && (out.alpha - 191.0 / 255.0).abs() < 1e-6);
        assert_eq!(c.bars(4000, [800.0, 600.0]).unwrap().alpha, 0.0);
        assert_eq!(c.bars(4001, [800.0, 600.0]), None);
        assert_eq!(c.bar, [false, false, true]);
        // Wider than 16:9 leaves no bar height.
        c.letterbox(true, 5000);
        assert_eq!(c.bars(5100, [2560.0, 1080.0]).unwrap().height, 0.0);
    }

    /// Source-derived: re-enabling during a fade-out restarts the fade-in from zero.
    #[test]
    fn letterbox_reenable_restarts_from_zero() {
        let mut c = Cinematic::default();
        c.letterbox(true, 0);
        c.bars(1000, [800.0, 600.0]);
        c.letterbox(false, 2000);
        c.bars(2500, [800.0, 600.0]);
        c.letterbox(true, 2500);
        assert_eq!(c.bars(2500, [800.0, 600.0]).unwrap().alpha, 0.0);
    }

    /// Source-derived ScreenBWFilter::set: begin advances 1/frames a drawn frame to
    /// full; end fades from full and drops the filter on its last frame; end without
    /// frames (CAMERA_BW_MODE_END has no parameter) drops it on the next frame; a
    /// second begin restarts from frame zero; end without the filter does nothing.
    #[test]
    fn black_white_fades_a_frame_at_a_time() {
        let mut c = Cinematic::default();
        c.black_white(false, 4);
        assert_eq!(c.filter_frame(), None);
        c.black_white(true, 4);
        let values: Vec<_> = (0..5).map(|_| c.filter_frame()).collect();
        assert_eq!(
            values,
            [Some(0.25), Some(0.5), Some(0.75), Some(1.0), Some(1.0)]
        );
        c.black_white(false, 2);
        assert_eq!(c.filter_frame(), Some(0.5));
        assert_eq!(c.filter_frame(), Some(0.0));
        assert_eq!(c.filter_frame(), None);
        c.black_white(true, 3);
        c.filter_frame();
        c.black_white(true, 3);
        assert!((c.filter_frame().unwrap() - 1.0 / 3.0).abs() < 1e-6);
        c.black_white(false, 0);
        assert_eq!(c.filter_frame(), Some(0.0));
        assert_eq!(c.filter_frame(), None);
        c.black_white(true, 0);
        assert_eq!(c.filter_frame(), Some(1.0));
    }
}
