//! `LookAtTranslator`: the player's scrolling and the middle button's rotation. One
//! scroll runs at a time: the arrow keys, the screen edge (3 pixels) or holding the
//! right button, whose speed grows with the cursor's distance from where it was
//! pressed (the anchor following within half a screen, MoveRMBScrollAnchor). Each
//! client frame (`MSG_FRAME_TICK`) scrolls the view by Horizontal and
//! VerticalScrollSpeedFactor times SCROLL_AMT times the options' scroll factor
//! (`W3DView::scrollBy`). Dragging the middle button turns the camera 0.01 radians a
//! pixel; clicking it resets the angle and zoom. A wheel step zooms and stops a scroll
//! (`MSG_RAW_MOUSE_WHEEL` falls through to `MSG_META_OPTIONS`).
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use crate::camera::Camera;
use crate::render::WIDTH;
use winit::keyboard::KeyCode;

/// `SCROLL_AMT`.
const SCROLL_AMT: f32 = 100.0;
/// `edgeScrollSize`, in window pixels.
const EDGE: f32 = 3.0;
/// The middle button click: released within CLICK_DURATION client frames and
/// PIXEL_OFFSET pixels.
const CLICK_DURATION: u32 = 5;
const PIXEL_OFFSET: f32 = 5.0;
/// The middle drag's radians a pixel.
const ROTATE_FACTOR: f32 = 0.01;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Scroll {
    Rmb,
    Key,
    Edge,
}
#[derive(Debug, Clone, Default)]
pub struct LookAt {
    pub scroll: Option<Scroll>,
    /// `scrollDir`: up, down, left, right.
    dirs: [bool; 4],
    /// The right or middle button's anchor and the cursor, in window pixels.
    anchor: [f32; 2],
    original: [f32; 2],
    current: [f32; 2],
    rotating: bool,
    /// The client frame count and the middle button's press frame.
    frame: u32,
    pressed: u32,
    /// The fraction of a client frame carried to the next draw.
    carry: f32,
    /// The last frame's scroll (`InGameUI::getScrollAmount`).
    pub amount: [f32; 2],
}
impl LookAt {
    /// `setScrolling`: only while the game takes input.
    fn start(&mut self, scroll: Scroll, input: bool) {
        if input {
            self.scroll = Some(scroll);
        }
    }
    /// `LookAtTranslator::resetModes`: no scroll or rotation in progress.
    pub fn reset_modes(&mut self) {
        self.scroll = None;
        self.rotating = false;
    }
    /// `stopScrolling`.
    pub fn stop(&mut self) {
        self.scroll = None;
        self.amount = [0.0; 2];
    }
    /// MSG_RAW_KEY_DOWN/UP of an arrow key; whether it was one.
    pub fn key(&mut self, code: KeyCode, down: bool, selecting: bool, input: bool) -> bool {
        let dir = match code {
            KeyCode::ArrowUp => 0,
            KeyCode::ArrowDown => 1,
            KeyCode::ArrowLeft => 2,
            KeyCode::ArrowRight => 3,
            _ => return false,
        };
        self.dirs[dir] = down;
        if selecting || self.scroll.is_some_and(|s| s != Scroll::Key) {
            return true;
        }
        let any = self.dirs.iter().any(|&d| d);
        if any && self.scroll.is_none() {
            self.start(Scroll::Key, input);
        } else if !any && self.scroll.is_some() {
            self.stop();
        }
        true
    }
    /// Losing focus releases the keys and buttons.
    pub fn release(&mut self) {
        self.dirs = [false; 4];
        self.rotating = false;
        self.stop();
    }
    /// MSG_RAW_MOUSE_RIGHT_BUTTON_DOWN.
    pub fn right_down(&mut self, at: [f32; 2], selecting: bool, input: bool) {
        self.anchor = at;
        self.current = at;
        if !selecting && self.scroll.is_none() {
            self.start(Scroll::Rmb, input);
        }
    }
    /// MSG_RAW_MOUSE_RIGHT_BUTTON_UP.
    pub fn right_up(&mut self) {
        if self.scroll == Some(Scroll::Rmb) {
            self.stop();
        }
    }
    /// MSG_RAW_MOUSE_MIDDLE_BUTTON_DOWN.
    pub fn middle_down(&mut self, at: [f32; 2]) {
        self.rotating = true;
        self.anchor = at;
        self.original = at;
        self.current = at;
        self.pressed = self.frame;
    }
    /// MSG_RAW_MOUSE_MIDDLE_BUTTON_UP: whether it was a click, which resets the
    /// camera's angle and zoom.
    pub fn middle_up(&mut self) -> bool {
        self.rotating = false;
        let dx = (self.current[0] - self.original[0]).abs();
        let dy = self.current[1] - self.original[1];
        let moved = dx > PIXEL_OFFSET || dy > PIXEL_OFFSET;
        !moved && self.frame - self.pressed < CLICK_DURATION
    }
    /// MSG_RAW_MOUSE_POSITION in window pixels: the screen edge starts or stops its
    /// scroll and the middle button turns the camera. Without input, scrolling stops.
    pub fn mouse(&mut self, at: [f32; 2], camera: &mut Camera, input: bool) {
        self.current = at;
        if !input {
            if self.scroll.is_some() {
                self.stop();
            }
            return;
        }
        let [width, height] = camera.screen;
        let inside =
            at[0] >= EDGE && at[1] >= EDGE && at[1] < height - EDGE && at[0] < width - EDGE;
        match self.scroll {
            Some(Scroll::Edge) if inside => self.stop(),
            None if !inside => self.start(Scroll::Edge, input),
            _ => {}
        }
        if self.rotating {
            camera.set_angle(camera.angle() + ROTATE_FACTOR * (at[0] - self.anchor[0]));
            self.anchor = at;
        }
    }
    /// MSG_RAW_MOUSE_WHEEL: a zoom step a notch, then MSG_META_OPTIONS' stop.
    pub fn wheel(&mut self, spin: i32, camera: &mut Camera) {
        camera.zoom_steps(spin);
        self.stop();
    }
    /// The client frames since the last draw (`frames` may be fractional), each a
    /// MSG_FRAME_TICK scrolling the camera by `factor` (the options' scroll speed).
    /// The scroll moves by the fraction of a client frame each draw, so a display
    /// faster than the 30 client frames a second shows it moving evenly; the click
    /// timer counts whole frames.
    pub fn frame(&mut self, frames: f32, camera: &mut Camera, factor: f32) -> f32 {
        let total = self.carry + frames;
        let whole = total.floor();
        self.carry = total - whole;
        self.frame += whole as u32;
        self.tick(camera, factor, frames);
        camera.scrolling = self.scroll.is_some();
        frames
    }
    /// `frames` MSG_FRAME_TICKs' scroll.
    fn tick(&mut self, camera: &mut Camera, factor: f32, frames: f32) {
        let Some(scroll) = self.scroll else {
            self.amount = [0.0; 2];
            return;
        };
        let [h, v] = camera.control.scroll_speed;
        let mut offset = [0.0f32; 2];
        match scroll {
            Scroll::Rmb => {
                // shouldMoveRMBScrollAnchor: the anchor trails within half a screen.
                let [max_x, max_y] = camera.screen.map(|s| (s / 2.0).trunc());
                let [cx, cy] = self.current;
                self.anchor[0] = self.anchor[0].clamp(cx - max_x, cx + max_x);
                self.anchor[1] = self.anchor[1].clamp(cy - max_y, cy + max_y);
                // The cursor's distance in canvas pixels, square as scrollBy's.
                let scale = WIDTH / camera.screen[0];
                offset = [
                    h * (cx - self.anchor[0]) * scale,
                    v * (cy - self.anchor[1]) * scale,
                ];
                let length = offset[0].hypot(offset[1]);
                let unit = if length != 0.0 {
                    [offset[0] / length, offset[1] / length]
                } else {
                    offset
                };
                // The window scroll amount as the minimum.
                offset[0] += h * unit[0] * factor * factor;
                offset[1] += v * unit[1] * factor * factor;
            }
            Scroll::Key => {
                let [up, down, left, right] = self.dirs;
                let step =
                    |on: bool, speed: f32| if on { speed * SCROLL_AMT * factor } else { 0.0 };
                offset[1] += step(down, v) - step(up, v);
                offset[0] += step(right, h) - step(left, h);
            }
            Scroll::Edge => {
                let [width, height] = camera.screen;
                let [x, y] = self.current;
                let step =
                    |on: bool, speed: f32| if on { speed * SCROLL_AMT * factor } else { 0.0 };
                offset[1] += step(y >= height - EDGE, v) - step(y < EDGE, v);
                offset[0] += step(x >= width - EDGE, h) - step(x < EDGE, h);
            }
        }
        self.amount = offset;
        camera.scroll_by(offset, frames);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> Camera {
        let mut camera = Camera::looking_at([1000.0, 0.0, 1000.0], 0.0, 0.65, 150.0);
        camera.stock([37.5, 0.0, 232.0]);
        camera.screen = [800.0, 600.0];
        camera.control.scroll_speed = [1.6, 2.0];
        camera
    }

    /// Source-derived LookAtTranslator: an arrow key scrolls ScrollSpeedFactor times
    /// SCROLL_AMT times the scroll factor a client frame, twice as far at twice the
    /// factor, and stops when released.
    #[test]
    fn arrow_keys_scroll_by_the_scroll_factor() {
        let run = |factor: f32| {
            let mut look = LookAt::default();
            let mut camera = camera();
            look.key(KeyCode::ArrowRight, true, false, true);
            assert_eq!(look.frame(1.0, &mut camera, factor), 1.0);
            assert_eq!(look.amount, [1.6 * 100.0 * factor, 0.0]);
            let moved = camera.look_at()[0] - 1000.0;
            look.key(KeyCode::ArrowRight, false, false, true);
            look.frame(1.0, &mut camera, factor);
            assert_eq!(camera.look_at()[0] - 1000.0, moved);
            moved
        };
        let slow = run(0.5);
        assert!(slow > 0.0);
        assert!((run(1.0) - 2.0 * slow).abs() < 1e-3);
    }

    /// Two draws half a client frame apart scroll as far as one draw a whole frame
    /// later, each moving half, so a display faster than the client frame rate shows
    /// an even scroll.
    #[test]
    fn scrolling_spreads_a_client_frame_over_faster_draws() {
        let mut whole = camera();
        let mut look = LookAt::default();
        look.key(KeyCode::ArrowRight, true, false, true);
        look.frame(1.0, &mut whole, 1.0);
        let mut halves = camera();
        let mut look = LookAt::default();
        look.key(KeyCode::ArrowRight, true, false, true);
        look.frame(0.5, &mut halves, 1.0);
        let first = halves.look_at()[0] - 1000.0;
        look.frame(0.5, &mut halves, 1.0);
        let second = halves.look_at()[0] - 1000.0 - first;
        assert!(first > 0.0 && (first - second).abs() < 1e-3);
        assert!((halves.look_at()[0] - whole.look_at()[0]).abs() < 1e-3);
    }

    /// The arrow keys and a right drag of the same share of the window's width scroll
    /// each axis as far in a window four times the 800x600 canvas or a 16:9 one, and a
    /// fraction of a client frame keeps the whole frame's scroll amount (which holds
    /// the camera height).
    #[test]
    fn scrolling_speed_ignores_the_window_size() {
        let run = |screen: [f32; 2], code: KeyCode, key: bool| {
            let mut camera = camera();
            camera.screen = screen;
            camera.view_height = 0.8;
            let mut look = LookAt::default();
            let at = [screen[0] / 2.0, screen[1] / 2.0];
            if key {
                look.key(code, true, false, true);
            } else {
                let dx = screen[0] / 10.0;
                look.right_down(at, false, true);
                let to = match code {
                    KeyCode::ArrowRight => [at[0] + dx, at[1]],
                    _ => [at[0], at[1] - dx],
                };
                look.mouse(to, &mut camera, true);
            }
            look.frame(0.25, &mut camera, 0.5);
            assert_eq!(camera.scroll_amount, look.amount[0].hypot(look.amount[1]));
            assert!(camera.scroll_amount > 10.0);
            let [x, y] = camera.look_at();
            (x - 1000.0).hypot(y - 1000.0)
        };
        for key in [true, false] {
            for code in [KeyCode::ArrowRight, KeyCode::ArrowUp] {
                let small = run([800.0, 600.0], code, key);
                assert!(small > 0.0);
                for screen in [[3200.0, 2400.0], [1920.0, 1080.0]] {
                    assert!((run(screen, code, key) - small).abs() < 1e-3, "{screen:?}");
                }
            }
        }
    }

    /// Source-derived LookAtTranslator: holding the right button scrolls by the
    /// cursor's distance from the anchor plus the minimum, the anchor following
    /// within half a screen; the screen edge scrolls only while the cursor is there.
    #[test]
    fn right_drag_and_screen_edge_scroll() {
        let mut look = LookAt::default();
        let mut camera = camera();
        look.right_down([400.0, 300.0], false, true);
        look.mouse([410.0, 300.0], &mut camera, true);
        look.frame(1.0, &mut camera, 0.5);
        assert!((look.amount[0] - (1.6 * 10.0 + 1.6 * 0.25)).abs() < 1e-4);
        look.mouse([400.0 + 700.0, 300.0], &mut camera, true);
        look.frame(1.0, &mut camera, 0.5);
        assert!((look.amount[0] - (1.6 * 400.0 + 1.6 * 0.25)).abs() < 1e-3);
        look.right_up();
        assert_eq!(look.scroll, None);
        look.mouse([1.0, 300.0], &mut camera, true);
        assert_eq!(look.scroll, Some(Scroll::Edge));
        look.frame(1.0, &mut camera, 0.5);
        assert_eq!(look.amount, [-80.0, 0.0]);
        look.mouse([300.0, 300.0], &mut camera, true);
        assert_eq!(look.scroll, None);
    }

    /// Source-derived LookAtTranslator: a middle drag turns 0.01 radians a pixel; a
    /// quick still click is a reset, a slow or moved one is not.
    #[test]
    fn middle_button_turns_and_clicks() {
        let mut look = LookAt::default();
        let mut camera = camera();
        look.middle_down([100.0, 100.0]);
        look.mouse([150.0, 100.0], &mut camera, true);
        assert!((camera.angle() - 0.5).abs() < 1e-5);
        assert!(!look.middle_up());
        look.middle_down([100.0, 100.0]);
        look.frame(3.0, &mut camera, 0.5);
        assert!(look.middle_up());
        look.middle_down([100.0, 100.0]);
        look.frame(5.0, &mut camera, 0.5);
        assert!(!look.middle_up());
    }
}
