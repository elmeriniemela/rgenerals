//! W3DView's scripted camera path (`m_mcwpInfo`): `moveCameraTo` builds a two-point
//! waypoint path from the current look-at point, `setupWaypointPath` measures it and
//! eases its angles, `cameraModLookToward` turns the path's angles toward a point, and
//! `moveAlongWaypointPath` advances it TheW3DFrameLengthInMsec (33 ms) per update with
//! ParabolicEase, cutting corners with a quadratic curve. Angles are W3DView's
//! `m_angle`: 0 is the stock camera direction.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use rsage_sim::scripts::CameraRequest;
use std::f32::consts::PI;

/// `TheW3DFrameLengthInMsec`: 1000 / LOGICFRAMES_PER_SECOND in integer milliseconds.
pub const FRAME_MS: f32 = 33.0;

/// ParabolicEase: an accelerating start, constant middle and decelerating end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ease {
    ease_in: f32,
    out: f32,
}
impl Ease {
    /// `setEaseTimes` (fractions of the whole time), clamped and kept in order.
    pub fn new(ease_in: f32, ease_out: f32) -> Self {
        let ease_in = ease_in.clamp(0.0, 1.0);
        let out = (1.0 - ease_out).clamp(0.0, 1.0);
        Self {
            ease_in: ease_in.min(out),
            out,
        }
    }
    /// `ParabolicEase::operator()`.
    pub fn at(&self, param: f32) -> f32 {
        let p = param.clamp(0.0, 1.0);
        let (i, o) = (self.ease_in, self.out);
        let v0 = 1.0 + o - i;
        if p < i {
            p * p / (v0 * i)
        } else if p <= o {
            (i + 2.0 * (p - i)) / v0
        } else {
            (i + 2.0 * (o - i) + (2.0 * (p - o) + o * o - p * p) / (1.0 - o)) / v0
        }
    }
}

/// `normAngle`: into (-PI, PI].
fn norm(mut angle: f32) -> f32 {
    while angle > PI {
        angle -= 2.0 * PI;
    }
    while angle <= -PI {
        angle += 2.0 * PI;
    }
    angle
}
/// The heading of a direction, less the default camera's 90 degrees.
fn heading(dx: f32, dy: f32) -> Option<f32> {
    let length = dx.hypot(dy);
    if length <= 0.0 {
        return None;
    }
    let mut angle = (dx / length).clamp(-1.0, 1.0).acos();
    if dy < 0.0 {
        angle = -angle;
    }
    Some(norm(angle - PI / 2.0))
}
/// The quadratic corner curve between the midpoints around `mid`.
fn curve(start: [f32; 2], mid: [f32; 2], end: [f32; 2], factor: f32) -> [f32; 2] {
    std::array::from_fn(|k| {
        start[k]
            + factor * (end[k] - start[k])
            + (1.0 - factor) * factor * (mid[k] - end[k] + mid[k] - start[k])
    })
}
fn midpoint(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
}

/// One scripted camera move in progress.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    waypoints: Vec<[f32; 2]>,
    angles: Vec<f32>,
    lengths: Vec<f32>,
    count: usize,
    total_ms: f32,
    elapsed_ms: f32,
    ease: Ease,
    segment: usize,
    distance: f32,
    total: f32,
    shutter: i32,
    shutter_left: i32,
}
impl Path {
    /// `moveCameraTo(destination, ms, shutter, orient = true, ease in, ease out)` from
    /// the look-at point `at` and camera angle `angle`; then `setupWaypointPath`.
    pub fn move_to(
        at: [f32; 2],
        angle: f32,
        destination: [f32; 2],
        milliseconds: f32,
        ease_in: f32,
        ease_out: f32,
    ) -> Self {
        let total_ms = milliseconds.max(1.0);
        let mut path = Path {
            waypoints: vec![at, at, destination, [0.0; 2]],
            angles: vec![angle, 0.0, 0.0, 0.0],
            lengths: vec![0.0; 4],
            count: 2,
            total_ms,
            elapsed_ms: 0.0,
            ease: Ease::new(ease_in / total_ms, ease_out / total_ms),
            segment: 1,
            distance: 0.0,
            total: 0.0,
            shutter: 1,
            shutter_left: 1,
        };
        path.setup(angle);
        path
    }
    /// `setupWaypointPath(true)`.
    fn setup(&mut self, angle: f32) {
        let n = self.count;
        self.segment = 1;
        self.distance = 0.0;
        self.total = 0.0;
        let mut current = angle;
        for i in 1..n {
            let (a, b) = (self.waypoints[i], self.waypoints[i + 1]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            self.lengths[i] = dx.hypot(dy);
            self.total += self.lengths[i];
            if let Some(h) = heading(dx, dy) {
                current = h;
            }
            self.angles[i] = current;
        }
        self.angles[1] = angle;
        self.angles[n] = self.angles[n - 1];
        for i in (2..n).rev() {
            self.angles[i] = (self.angles[i] + self.angles[i - 1]) / 2.0;
        }
        self.lengths[n + 1] = self.lengths[n];
        if self.total < 1.0 {
            self.lengths[n - 1] += 1.0 - self.total;
            self.total = 1.0;
        }
        let (cur, prev) = (self.waypoints[n], self.waypoints[n - 1]);
        self.waypoints[n + 1] = [cur[0] + cur[0] - prev[0], cur[1] + cur[1] - prev[1]];
        self.angles[n + 1] = self.angles[n];
        let (cur, prev) = (self.waypoints[2], self.waypoints[1]);
        self.waypoints[0][0] -= cur[0] - prev[0];
        self.waypoints[0][1] -= cur[1] - prev[1];
        self.elapsed_ms = 0.0;
        self.shutter_left = self.shutter;
    }
    /// `cameraModLookToward`: each later point's angle faces `at` from the path's curve
    /// through it.
    pub fn look_toward(&mut self, at: [f32; 2]) {
        for i in 2..=self.count {
            let start = midpoint(self.waypoints[i - 1], self.waypoints[i]);
            let mid = self.waypoints[i];
            let end = midpoint(self.waypoints[i], self.waypoints[i + 1]);
            let result = curve(start, mid, end, 0.5);
            let (dx, dy) = (at[0] - result[0], at[1] - result[1]);
            if dx.hypot(dy) < 0.1 {
                continue;
            }
            if let Some(h) = heading(dx, dy) {
                self.angles[i] = h;
            }
        }
    }
    /// Whether a one-millisecond move happens at once (`moveAlongWaypointPath(1)`).
    pub fn instant(&self) -> bool {
        self.total_ms == 1.0
    }
    /// `moveAlongWaypointPath(ms)`: the new look-at point and angle, or None while the
    /// shutter holds the camera. `done` is set once the path has finished.
    pub fn advance(&mut self, ms: f32, angle: f32) -> (Option<([f32; 2], f32)>, bool) {
        self.elapsed_ms += ms;
        let n = self.count;
        if self.elapsed_ms > self.total_ms {
            return (Some((self.waypoints[n], self.angles[n])), true);
        }
        let total = self.total_ms;
        let delta =
            self.ease.at(self.elapsed_ms / total) - self.ease.at((self.elapsed_ms - ms) / total);
        self.distance += delta * self.total;
        while self.distance >= self.lengths[self.segment] {
            self.distance -= self.lengths[self.segment];
            self.segment += 1;
            if self.segment >= n {
                self.total_ms = 0.0; // Will end following next frame.
                return (None, false);
            }
        }
        // 1 / rollingAverageFrames, which setupWaypointPath sets to 1.
        let mut average = 1.0;
        self.shutter_left -= 1;
        if self.shutter_left > 0 {
            return (None, false);
        }
        self.shutter_left = self.shutter;
        let s = self.segment;
        let mut factor = self.distance / self.lengths[s];
        if s == n - 1 {
            average += (1.0 - average) * factor;
        }
        let (factor1, factor2) = (1.0 - factor, factor);
        let (mut a1, a2) = (self.angles[s], self.angles[s + 1]);
        if a2 - a1 > PI {
            a1 += 2.0 * PI;
        }
        if a2 - a1 < -PI {
            a1 -= 2.0 * PI;
        }
        let target = norm(a1 * factor1 + a2 * factor2);
        let new_angle = norm(angle + average * norm(target - angle));
        let w = &self.waypoints;
        let result = if factor < 0.5 {
            factor += 0.5;
            curve(
                midpoint(w[s - 1], w[s]),
                w[s],
                midpoint(w[s], w[s + 1]),
                factor,
            )
        } else {
            factor -= 0.5;
            curve(
                midpoint(w[s], w[s + 1]),
                w[s + 1],
                midpoint(w[s + 1], w[s + 2]),
                factor,
            )
        };
        (Some((result, new_angle)), false)
    }
}

/// W3DView::updateCameraMovements for the script camera requests: new requests start
/// or turn the move, which then advances one TheW3DFrameLengthInMsec per logic frame
/// (the original's 30 fps client frame), standing still while the game is paused.
pub fn frame(
    (handled, path, tick): &mut (usize, Option<Path>, u32),
    core: &rsage_sim::objects::World,
    camera: &mut crate::terrain::Camera,
) -> bool {
    let Some(engine) = core.script_engine() else {
        return false;
    };
    let now = core.tick();
    let frames = now.saturating_sub(*tick);
    *tick = now;
    for (_, request) in engine.camera.iter().skip(*handled) {
        match *request {
            CameraRequest::MoveTo {
                destination,
                milliseconds,
                ease_in,
                ease_out,
                ..
            } => {
                let mut move_to = Path::move_to(
                    camera.look_at(),
                    camera.angle(),
                    [destination[0], destination[1]],
                    milliseconds,
                    ease_in,
                    ease_out,
                );
                if move_to.instant() {
                    apply(&mut move_to, 1.0, camera);
                }
                *path = Some(move_to);
            }
            CameraRequest::LookToward { at } => {
                if let Some(path) = path {
                    path.look_toward([at[0], at[1]]);
                }
            }
        }
    }
    *handled = engine.camera.len();
    for _ in 0..frames {
        let Some(moving) = path else {
            break;
        };
        if apply(moving, FRAME_MS, camera) {
            *path = None;
        }
    }
    // W3DView::update's didScriptedMovement.
    path.is_some()
}
/// One `moveAlongWaypointPath` step onto the camera; whether the move finished.
fn apply(path: &mut Path, ms: f32, camera: &mut crate::terrain::Camera) -> bool {
    let (moved, done) = path.advance(ms, camera.angle());
    if let Some((at, angle)) = moved {
        camera.set_look_at(at);
        camera.set_angle(angle);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived ParabolicEase: no easing is linear; easing starts and ends slow.
    #[test]
    fn parabolic_ease_runs_linear_without_easing_and_slow_at_the_ends() {
        let linear = Ease::new(0.0, 0.0);
        assert!((linear.at(0.25) - 0.25).abs() < 1e-6);
        let eased = Ease::new(0.25, 0.25);
        assert!(eased.at(0.1) < 0.1 && eased.at(0.9) > 0.9);
        assert!((eased.at(0.5) - 0.5).abs() < 1e-6 && (eased.at(1.0) - 1.0).abs() < 1e-6);
    }

    /// Source-derived moveCameraTo / moveAlongWaypointPath: a one-second move keeps the
    /// camera angle, eases along the line and ends on the destination.
    #[test]
    fn camera_moves_to_a_waypoint_and_keeps_its_angle() {
        let mut path = Path::move_to([0.0, 0.0], 0.3, [300.0, 0.0], 1000.0, 0.0, 0.0);
        let mut at = [0.0; 2];
        let mut angle = 0.3;
        let mut steps = 0;
        loop {
            steps += 1;
            let (moved, done) = path.advance(FRAME_MS, angle);
            if let Some((p, a)) = moved {
                at = p;
                angle = a;
            }
            if done {
                break;
            }
            assert!(
                at[1].abs() < 1e-3 && (angle - 0.3).abs() < 1e-5,
                "{at:?} {angle}"
            );
        }
        assert_eq!(at, [300.0, 0.0]);
        assert!((30..=33).contains(&steps), "{steps}");
    }

    /// Source-derived cameraModLookToward: the move ends facing the point (less the
    /// default camera's 90 degrees).
    #[test]
    fn look_toward_turns_the_path_to_face_a_point() {
        let mut path = Path::move_to([0.0, 0.0], 0.0, [100.0, 0.0], 500.0, 0.0, 0.0);
        path.look_toward([100.0, 500.0]);
        let mut angle = 0.0;
        loop {
            let (moved, done) = path.advance(FRAME_MS, angle);
            if let Some((_, a)) = moved {
                angle = a;
            }
            if done {
                break;
            }
        }
        assert!(angle.abs() < 1e-3, "{angle}");
        let mut path = Path::move_to([0.0, 0.0], 0.0, [100.0, 0.0], 500.0, 0.0, 0.0);
        path.look_toward([600.0, 0.0]);
        let (moved, _) = path.advance(1000.0, 0.0);
        assert!((moved.unwrap().1 + PI / 2.0).abs() < 1e-3);
    }
}
