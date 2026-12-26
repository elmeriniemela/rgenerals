//! Script cinematic views. CAMERA_LETTERBOX_BEGIN/END (`ScriptActions::doLetterBoxMode`)
//! hide the control bar at once or slide it back in, and fade W3DDisplay's letterbox
//! bars in or out over a second of wall-clock time (`enableLetterBox`,
//! `renderLetterBox`). CAMERA_BW_MODE_BEGIN/END (`doBlackWhiteMode`) set the tactical
//! view's black-and-white filter, which `ScreenBWFilter::set` fades a drawn frame at a
//! time over the action's frames and switches off once faded out. The motion blur
//! actions (`doCameraMotionBlur`, `doCameraMotionBlurJump`) replace it with
//! ScreenMotionBlurFilter's zoom blur (CAMERA_MOTION_BLUR_FOLLOW and _END_FOLLOW: its pan
//! blur), and CAMERA_ADD_SHAKER_AT adds a C3 camera
//! shaker (`CameraShakeSystemClass`).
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

/// `ScreenMotionBlurFilter`'s MAX_COUNT and COUNT_STEP.
const BLUR_MAX_COUNT: i32 = 60;
const BLUR_COUNT_STEP: i32 = 5;
/// `ScreenMotionBlurFilter`'s DEFAULT_PAN_FACTOR.
const DEFAULT_PAN_FACTOR: i32 = 30;

/// The tactical view's filter slot (`m_viewFilter`): one filter at a time.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Slot {
    #[default]
    None,
    /// FT_VIEW_BW_FILTER with FM_VIEW_BW_BLACK_AND_WHITE.
    BlackWhite,
    /// FT_VIEW_MOTION_BLUR_FILTER.
    MotionBlur,
}

/// What the renderer draws over the tactical view this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ViewFilter {
    /// `monochrome.pso` blended into the view by the fade.
    BlackWhite(f32),
    /// `ScreenMotionBlurFilter::postRender`: `skip` reuses the last rendered scene,
    /// `count` (`m_maxCount`) zooms the image and its trailing copies, and `additive`
    /// saturates them; a pan draws the image unzoomed and its copies about the pan's
    /// texture-space center.
    MotionBlur {
        skip: bool,
        count: i32,
        additive: bool,
        pan: Option<[f32; 2]>,
    },
}

/// ScreenMotionBlurFilter's state (`setup` and `postRender`).
#[derive(Debug, Default)]
struct Blur {
    additive: bool,
    zoom_to: bool,
    pan: bool,
    /// FM_VIEW_MB_PAN_ALPHA (rather than FM_VIEW_MB_END_PAN_ALPHA) and `m_panFactor`.
    follow: bool,
    pan_factor: i32,
    /// `m_priorDelta`: the last followed pan's screen scroll.
    prior_delta: [f32; 2],
    count: i32,
    decrement: bool,
    skip_render: bool,
    /// The last drawn logic frame and its filter (`m_lastFrame`): the original
    /// draws once a logic frame, so later redraws of that frame repeat it.
    drawn: Option<(u32, ViewFilter)>,
    /// `m_zoomToPos` while `m_zoomToValid`.
    zoom_to_pos: Option<[f32; 3]>,
}

/// TheDisplay's letterbox and TheTacticalView's view filters.
#[derive(Debug, Default)]
pub struct Cinematic {
    /// `m_letterBoxEnabled`, `m_letterBoxFadeLevel` and `m_letterBoxFadeStartTime`.
    letterbox: bool,
    level: f32,
    start_ms: u64,
    slot: Slot,
    /// ScreenBWFilter's `m_fadeFrames`, `m_fadeDirection`, `m_curFadeFrame` and
    /// `m_curFadeValue`.
    fade_frames: i32,
    fade_direction: i32,
    fade_frame: i32,
    fade_value: f32,
    blur: Blur,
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
            self.slot = Slot::BlackWhite;
        } else if self.slot != Slot::BlackWhite {
            return;
        }
        // setFadeParameters keeps the current fade value until the next draw.
        self.fade_frame = 0;
        self.fade_frames = frames;
        self.fade_direction = if begin { 1 } else { -1 };
    }
    /// `doCameraMotionBlur` and `doCameraMotionBlurJump`: the motion blur filter
    /// replaces the view's filter and `setup` restarts it for the mode; a jump zooms
    /// in and out (`FM_VIEW_MB_IN_AND_OUT_*`) around `setViewFilterPos`.
    pub fn motion_blur(&mut self, zoom_in: bool, saturate: bool, jump: Option<[f32; 3]>) {
        self.slot = Slot::MotionBlur;
        let out = jump.is_none() && !zoom_in;
        self.blur = Blur {
            additive: saturate,
            zoom_to: jump.is_some(),
            pan: false,
            follow: false,
            pan_factor: self.blur.pan_factor,
            prior_delta: self.blur.prior_delta,
            count: if out { BLUR_MAX_COUNT } else { 0 },
            decrement: out,
            skip_render: false,
            drawn: None,
            zoom_to_pos: jump.or(self.blur.zoom_to_pos),
        };
    }
    /// CAMERA_MOTION_BLUR_END_FOLLOW: FM_VIEW_MB_END_PAN_ALPHA's `setup` keeps the
    /// count, which each drawn frame lowers until it is under 2.
    pub fn motion_blur_end_follow(&mut self) {
        self.slot = Slot::MotionBlur;
        self.blur.additive = false;
        self.blur.zoom_to = false;
        self.blur.pan = true;
        self.blur.follow = false;
        self.blur.decrement = false;
        self.blur.skip_render = false;
        self.blur.drawn = None;
    }
    /// CAMERA_MOTION_BLUR_FOLLOW: FM_VIEW_MB_PAN_ALPHA plus `factor` (under 1 is
    /// DEFAULT_PAN_FACTOR); `setup` restarts the count, which each drawn frame sets
    /// from the view's scroll.
    pub fn motion_blur_follow(&mut self, factor: i32) {
        self.slot = Slot::MotionBlur;
        let b = &mut self.blur;
        b.additive = false;
        b.zoom_to = false;
        b.pan = true;
        b.follow = true;
        b.pan_factor = if factor < 1 {
            DEFAULT_PAN_FACTOR
        } else {
            factor
        };
        b.count = 0;
        b.decrement = false;
        b.skip_render = false;
        b.drawn = None;
    }
    /// One client frame of the black-and-white fade (`ScreenBWFilter::set`): the
    /// blend, None once off. A finished fade-out clears the view filter that frame.
    pub fn filter_frame(&mut self) -> Option<f32> {
        if self.slot != Slot::BlackWhite {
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
                    self.slot = Slot::None;
                }
                self.fade_frame = 0;
                self.fade_direction = 0;
            }
        }
        Some(self.fade_value)
    }
    /// The filter for one drawn frame at logic frame `tick`, and a jump's
    /// `lookAt`. Motion blur steps its count once per logic frame: up to MAX_COUNT
    /// (jumping there, or ending without a jump), then down below 1; every frame
    /// between ends skips the next scene render. Redraws within a logic frame
    /// repeat its step over the kept scene. A followed pan sets the count from the
    /// view's scroll since the last update in screen units (`calcDeltaScroll`):
    /// 200 times its length times the pan factor over 30, between half the factor
    /// and the factor; the end of a pan blurs toward the last scroll, one copy
    /// fewer a frame until under 2.
    pub fn draw(&mut self, tick: u32, scroll: [f32; 2]) -> (Option<ViewFilter>, Option<[f32; 3]>) {
        match self.slot {
            Slot::None => (None, None),
            Slot::BlackWhite => (Some(ViewFilter::BlackWhite(self.fade_value)), None),
            Slot::MotionBlur => {
                let b = &mut self.blur;
                if let Some((
                    frame,
                    ViewFilter::MotionBlur {
                        count,
                        additive,
                        pan,
                        ..
                    },
                )) = b.drawn
                    && frame == tick
                {
                    // A pan never skips the scene render.
                    let skip = pan.is_none();
                    return (
                        Some(ViewFilter::MotionBlur {
                            skip,
                            count,
                            additive,
                            pan,
                        }),
                        None,
                    );
                }
                let skip = b.skip_render;
                let mut go_on = true;
                let mut look = None;
                let mut center = None;
                b.skip_render = false;
                if b.pan && b.follow {
                    let len = scroll[0].hypot(scroll[1]);
                    let factor = b.pan_factor;
                    b.count = (len * 200.0 * factor as f32 / DEFAULT_PAN_FACTOR as f32) as i32;
                    if b.count < factor / 2 {
                        b.count = factor / 2;
                    }
                    if b.count > factor {
                        b.count = factor;
                    }
                    b.decrement = false;
                    b.prior_delta = scroll;
                    center = Some([0.5, 0.0]);
                } else if b.pan {
                    let [dx, dy] = b.prior_delta;
                    let len = dx.hypot(dy);
                    center = Some([0.5 + 0.5 * (dx / len), 0.5 - 0.5 * (dy / len)]);
                    b.decrement = false;
                    b.count -= 1;
                    go_on = b.count >= 2;
                } else if b.decrement {
                    b.count -= BLUR_COUNT_STEP;
                    if b.count < 1 {
                        b.decrement = false;
                        go_on = false;
                    } else {
                        b.skip_render = true;
                    }
                } else {
                    b.count += BLUR_COUNT_STEP;
                    if b.count >= BLUR_MAX_COUNT {
                        b.decrement = true;
                        match b.zoom_to_pos.filter(|_| b.zoom_to) {
                            Some(at) => look = Some(at),
                            None => go_on = false,
                        }
                    } else {
                        b.skip_render = true;
                    }
                }
                let filter = ViewFilter::MotionBlur {
                    skip,
                    count: b.count,
                    additive: b.additive,
                    pan: center,
                };
                b.drawn = Some((tick, filter));
                if !go_on {
                    b.zoom_to_pos = None;
                    self.slot = Slot::None;
                }
                (Some(filter), look)
            }
        }
    }
}

/// `CameraShakeSystemClass`'s AXIS_ROTATION and its omega range, in radians.
const AXIS_ROTATION: [f32; 3] = [7.5f32.to_radians(), 15f32.to_radians(), 5f32.to_radians()];
const MIN_OMEGA: f32 = 12.5 * 360.0 * std::f32::consts::PI / 180.0;
const MAX_OMEGA: f32 = 15.0 * 360.0 * std::f32::consts::PI / 180.0;
const END_OMEGA: f32 = 2.0 * std::f32::consts::PI;

#[derive(Debug)]
struct Shaker {
    position: [f32; 3],
    radius: f32,
    duration: f32,
    intensity: f32,
    elapsed: f32,
    omega: [f32; 3],
    phi: [f32; 3],
}

/// `CameraShakerSystem` (CAMERA_ADD_SHAKER_AT): each shaker turns the camera by
/// sinusoids whose frequency slows over its life, scaled by the camera's distance
/// inside the radius and the time left, plus random jitter.
#[derive(Debug, Default)]
pub struct Shakers {
    shakers: Vec<Shaker>,
    seed: u32,
}
impl Shakers {
    /// `WWMath::Random_Float`, a client-only generator.
    fn random(&mut self, lo: f32, hi: f32) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        lo + (hi - lo) * (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }
    /// `Add_Camera_Shake`: power in degrees of amplitude.
    pub fn add(&mut self, position: [f32; 3], radius: f32, seconds: f32, degrees: f32) {
        let omega = std::array::from_fn(|_| self.random(MIN_OMEGA, MAX_OMEGA));
        let phi = std::array::from_fn(|_| self.random(0.0, 2.0 * std::f32::consts::PI));
        self.shakers.push(Shaker {
            position,
            radius,
            duration: seconds,
            intensity: degrees.to_radians(),
            elapsed: 0.0,
            omega,
            phi,
        });
    }
    /// `buildCameraTransform`'s `Timestep(1/30)` and `Update_Camera_Shaker` for the
    /// camera at `eye` (game coordinates): the pitch, yaw and roll to add. The
    /// original's clamp discards its result, so the sum is unclamped.
    pub fn step(&mut self, eye: [f32; 3]) -> [f32; 3] {
        for s in &mut self.shakers {
            s.elapsed += 1.0 / 30.0;
        }
        self.shakers.retain(|s| s.elapsed < s.duration);
        let mut angles = [0.0f32; 3];
        for index in 0..self.shakers.len() {
            let s = &self.shakers[index];
            let d: [f32; 3] = std::array::from_fn(|i| eye[i] - s.position[i]);
            let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            if len2 > s.radius * s.radius {
                continue;
            }
            let intensity =
                s.intensity * (1.0 - len2.sqrt() / s.radius) * (1.0 - s.elapsed / s.duration);
            let (omega, phi, elapsed) = (s.omega, s.phi, s.elapsed);
            for i in 0..3 {
                let w = omega[i] + (END_OMEGA - omega[i]) * elapsed;
                angles[i] += AXIS_ROTATION[i] * intensity * (w * elapsed + phi[i]).sin();
                // The secondary jitter lands on all three axes once per axis.
                let minor = intensity * 0.5;
                for angle in &mut angles {
                    *angle += self.random(-minor, minor);
                }
            }
        }
        angles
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

    fn blur(filter: Option<ViewFilter>) -> (bool, i32) {
        match filter {
            Some(ViewFilter::MotionBlur { skip, count, .. }) => (skip, count),
            other => panic!("{other:?}"),
        }
    }

    /// Source-derived ScreenMotionBlurFilter::postRender: a jump steps 5 a logic
    /// frame (not a draw) to 60, freezing the scene between ends, looks at the
    /// waypoint at the peak, renders it fresh once and zooms back out to end.
    #[test]
    fn motion_blur_jump_zooms_in_jumps_and_zooms_out() {
        let mut c = Cinematic::default();
        c.motion_blur(true, false, Some([10.0, 20.0, 0.0]));
        assert_eq!(blur(c.draw(1, [0.0; 2]).0), (false, 5));
        // A second draw in the same logic frame holds the count.
        assert_eq!(blur(c.draw(1, [0.0; 2]).0), (true, 5));
        let mut tick = 2;
        let mut look = None;
        while look.is_none() {
            let (filter, at) = c.draw(tick, [0.0; 2]);
            assert!(blur(filter).0, "frozen between the ends");
            look = at;
            tick += 1;
        }
        assert_eq!((tick, look), (13, Some([10.0, 20.0, 0.0])));
        // The peak leaves the next scene to render, then freezes it again.
        assert_eq!(blur(c.draw(tick, [0.0; 2]).0), (false, 55));
        for t in tick + 1..tick + 11 {
            assert!(blur(c.draw(t, [0.0; 2]).0).0);
        }
        let (last, at) = c.draw(tick + 11, [0.0; 2]);
        assert_eq!((blur(last), at), ((true, 0), None));
        assert_eq!(c.draw(tick + 12, [0.0; 2]), (None, None));
    }

    /// Source-derived: zoom-in alone ends at the peak without a jump; zoom-out
    /// starts at 60; motion blur takes the filter slot from black and white, so
    /// CAMERA_BW_MODE_END no longer applies; END_FOLLOW keeps the count and steps
    /// it every draw until under 2.
    #[test]
    fn motion_blur_modes_and_filter_slot() {
        let mut c = Cinematic::default();
        c.black_white(true, 10);
        c.motion_blur(true, true, None);
        c.black_white(false, 10);
        for tick in 1..12 {
            assert_eq!(blur(c.draw(tick, [0.0; 2]).0).1, tick as i32 * 5);
        }
        assert_eq!(
            c.draw(12, [0.0; 2]),
            (
                Some(ViewFilter::MotionBlur {
                    skip: true,
                    count: 60,
                    additive: true,
                    pan: None,
                }),
                None
            )
        );
        assert_eq!(c.draw(13, [0.0; 2]), (None, None));
        c.motion_blur(false, false, None);
        assert_eq!(blur(c.draw(14, [0.0; 2]).0), (false, 55));
        c.motion_blur_end_follow();
        assert_eq!(blur(c.draw(14, [0.0; 2]).0), (false, 54));
        for count in (2..54).rev() {
            assert_eq!(blur(c.draw(68 - count as u32, [0.0; 2]).0).1, count);
        }
        assert_eq!(blur(c.draw(67, [0.0; 2]).0).1, 1);
        assert_eq!(c.draw(68, [0.0; 2]), (None, None));
    }

    /// Source-derived FM_VIEW_MB_PAN_ALPHA and FM_VIEW_MB_END_PAN_ALPHA: a followed
    /// pan's count follows the scroll between half the factor and the factor about
    /// the top center; ending it blurs toward the last scroll one copy fewer a frame.
    #[test]
    fn motion_blur_follow_tracks_the_scroll_and_ends_toward_it() {
        let mut c = Cinematic::default();
        c.motion_blur_follow(0);
        let pan = |filter: Option<ViewFilter>| match filter {
            Some(ViewFilter::MotionBlur {
                skip: false,
                count,
                additive: false,
                pan: Some(center),
            }) => (count, center),
            other => panic!("{other:?}"),
        };
        // No scroll: half of DEFAULT_PAN_FACTOR.
        assert_eq!(pan(c.draw(1, [0.0; 2]).0), (15, [0.5, 0.0]));
        // 0.125 * 200 * 30 / 30 = 25.
        assert_eq!(pan(c.draw(2, [0.0, 0.125]).0), (25, [0.5, 0.0]));
        assert_eq!(pan(c.draw(3, [0.6, 0.8]).0).0, 30);
        c.motion_blur_follow(8);
        assert_eq!(pan(c.draw(4, [0.5, 0.0]).0).0, 8);
        c.motion_blur_end_follow();
        assert_eq!(pan(c.draw(5, [0.0; 2]).0), (7, [1.0, 0.5]));
        for (tick, count) in (6..11).zip((2..7).rev()) {
            assert_eq!(pan(c.draw(tick, [0.0; 2]).0).0, count);
        }
        assert_eq!(pan(c.draw(11, [0.0; 2]).0).0, 1);
        assert_eq!(c.draw(12, [0.0; 2]), (None, None));
    }

    /// Source-derived CameraShakeSystemClass: a shaker reaches a camera within its
    /// radius only, fades with distance and time, and expires after its duration
    /// in 1/30 s steps.
    #[test]
    fn shakers_reach_inside_their_radius_until_they_expire() {
        let mut s = Shakers::default();
        s.add([0.0; 3], 100.0, 0.09, 5.0);
        assert_eq!(s.step([150.0, 0.0, 0.0]), [0.0; 3]);
        let near = s.step([10.0, 0.0, 0.0]);
        assert!(near.iter().any(|a| *a != 0.0));
        // Each axis: AXIS_ROTATION times the intensity, plus three jitters of half.
        let intensity = 5f32.to_radians() * 0.9 * (1.0 - 2.0 / 30.0 / 0.09);
        for (angle, axis) in near.iter().zip(AXIS_ROTATION) {
            assert!(angle.abs() <= axis * intensity + 1.5 * intensity + 1e-6);
        }
        assert_eq!(s.step([0.0; 3]), [0.0; 3]);
        assert!(s.shakers.is_empty());
    }
}
