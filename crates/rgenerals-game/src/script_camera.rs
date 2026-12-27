//! W3DView's scripted camera path (`m_mcwpInfo`): `moveCameraTo` builds a two-point
//! waypoint path from the current look-at point, `setupWaypointPath` measures it and
//! eases its angles, `cameraModLookToward` turns the path's angles toward a point, and
//! `moveAlongWaypointPath` advances it TheW3DFrameLengthInMsec (33 ms) per update with
//! ParabolicEase, cutting corners with a quadratic curve. Angles are W3DView's
//! `m_angle`: 0 is the stock camera direction.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use rgenerals_sim::scripts::CameraRequest;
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
    ground: Vec<f32>,
    rolling_average: i32,
    total_ms: f32,
    elapsed_ms: f32,
    ease: Ease,
    segment: usize,
    distance: f32,
    total: f32,
    shutter: i32,
    shutter_left: i32,
    /// `m_mcwpInfo.timeMultiplier`: each point's time multiplier.
    multipliers: Vec<i32>,
}
impl Path {
    /// `moveCameraTo(destination, ms, shutter, orient = true, ease in, ease out)` from
    /// the look-at point `at` and camera angle `angle`; then `setupWaypointPath`.
    pub fn move_to(
        at: [f32; 3],
        angle: f32,
        destination: [f32; 3],
        milliseconds: f32,
        ease_in: f32,
        ease_out: f32,
    ) -> Self {
        let mut path = Self::from_points(
            [at[0], at[1]],
            angle,
            vec![[destination[0], destination[1]]],
            milliseconds,
            1,
            [ease_in, ease_out],
        );
        path.set_ground(at[2], destination[2]);
        path
    }
    fn from_points(
        at: [f32; 2],
        angle: f32,
        points: Vec<[f32; 2]>,
        ms: f32,
        shutter: i32,
        ease: [f32; 2],
    ) -> Self {
        let count = points.len() + 1;
        let mut waypoints = vec![at, at];
        waypoints.extend(points);
        waypoints.push([0.0; 2]);
        let total_ms = ms.trunc().max(1.0);
        let mut path = Self {
            waypoints,
            angles: vec![angle; count + 2],
            lengths: vec![0.0; count + 2],
            ground: vec![0.0; count + 2],
            rolling_average: 1,
            count,
            total_ms,
            elapsed_ms: 0.0,
            ease: Ease::new(ease[0] / total_ms, ease[1] / total_ms),
            segment: 1,
            distance: 0.0,
            total: 0.0,
            shutter,
            shutter_left: shutter,
            multipliers: vec![1; count + 2],
        };
        path.setup(angle);
        path
    }
    fn set_ground(&mut self, start: f32, end: f32) {
        let mut distance = 0.0;
        for i in 0..=self.count + 1 {
            let factor = distance / self.total;
            self.ground[i] = start * (1.0 - factor) + end * factor;
            distance += self.lengths[i];
        }
        self.ground[self.count + 1] = end;
    }
    /// `moveCameraAlongWaypointPath`: link zero, 25 points including the current
    /// position; points less than MAP_XY_FACTOR apart are dropped/pushed back.
    fn linked(
        core: &rgenerals_sim::objects::World,
        camera: &crate::terrain::Camera,
        first: usize,
        ms: f32,
        shutter: f32,
        ease: [f32; 2],
    ) -> Option<Self> {
        let mut points = vec![camera.look_at()];
        let mut next = Some(first);
        // Unlike the native loop, reject a cycle that never adds a distant point.
        let mut dropped = std::collections::BTreeSet::new();
        while let Some(w) = next.and_then(|i| core.waypoints().get(i).map(|w| (i, w))) {
            if points.len() >= 25 {
                break;
            }
            next = w.1.links.first().copied();
            let at = w.1.position;
            let prev = *points.last().unwrap();
            if (at[0] - prev[0]).hypot(at[1] - prev[1]) < 10.0 {
                if next.is_none() {
                    *points.last_mut().unwrap() = at;
                }
                if !dropped.insert(w.0) {
                    break;
                }
            } else {
                points.push(at);
                dropped.clear();
            }
        }
        if points.len() < 2 {
            return None;
        }
        let end = *points.last().unwrap();
        let at = points.remove(0);
        let mut path = Self::from_points(
            at,
            camera.angle(),
            points,
            ms,
            (shutter.trunc() / FRAME_MS).floor().max(1.0) as i32,
            ease,
        );
        path.set_ground(camera.target()[1], camera.ground_height(end[0], end[1]));
        Some(path)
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
    pub fn look_toward(&mut self, at: [f32; 2], final_only: bool) {
        let first = if final_only {
            self.count.saturating_sub(1).max(2)
        } else {
            2
        };
        for i in first..=self.count {
            let start = midpoint(self.waypoints[i - 1], self.waypoints[i]);
            let mid = self.waypoints[i];
            let end = midpoint(self.waypoints[i], self.waypoints[i + 1]);
            let result = curve(start, mid, end, 0.5);
            let (dx, dy) = (at[0] - result[0], at[1] - result[1]);
            if dx.hypot(dy) < 0.1 {
                continue;
            }
            if let Some(h) = heading(dx, dy) {
                self.angles[i] = if final_only && i != self.count {
                    norm(self.angles[i] + norm(h - self.angles[i]) / 2.0)
                } else {
                    h
                };
            }
        }
    }
    /// `setupWaypointPath`'s time multipliers: the view's current one at every point.
    fn set_multiplier(&mut self, multiplier: i32) {
        self.multipliers.fill(multiplier);
    }
    /// `cameraModFinalTimeMultiplier` on a path: each later point blends toward
    /// `value` by its distance along the path.
    fn final_multiplier(&mut self, value: i32) {
        let mut distance = 0.0;
        for i in 0..self.count {
            distance += self.lengths[i];
            let factor2 = distance / self.total;
            let factor1 = 1.0 - factor2;
            let blended = self.multipliers[i + 1] as f32 * factor1 + value as f32 * factor2;
            self.multipliers[i + 1] = (0.5 + blended).floor() as i32;
        }
    }
    /// `cameraModFinalMoveTo`: the path's points after the first move by the offset
    /// from its end to `at` (lengths and angles stay as set up).
    fn final_move_to(&mut self, at: [f32; 2]) {
        let end = self.waypoints[self.count];
        let delta = [at[0] - end[0], at[1] - end[1]];
        for point in &mut self.waypoints[2..=self.count] {
            point[0] += delta[0];
            point[1] += delta[1];
        }
    }
    /// Whether a one-millisecond move happens at once (`moveAlongWaypointPath(1)`).
    pub fn instant(&self) -> bool {
        self.total_ms == 1.0
    }
    /// `moveAlongWaypointPath(ms)`: the new look-at point and angle, or None while the
    /// shutter holds the camera. `done` is set once the path has finished.
    pub fn advance(&mut self, ms: f32, angle: f32) -> (Option<Pose>, bool) {
        self.elapsed_ms += ms;
        let n = self.count;
        if self.elapsed_ms > self.total_ms {
            return (
                Some(Pose {
                    at: self.waypoints[n],
                    angle: self.angles[n],
                    ground: self.ground[n],
                    multiplier: None,
                }),
                true,
            );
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
        let mut average = 1.0 / self.rolling_average as f32;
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
        (
            Some(Pose {
                at: result,
                angle: new_angle,
                ground: self.ground[s] * factor1 + self.ground[s + 1] * factor2,
                multiplier: Some(
                    (0.5 + self.multipliers[s] as f32 * factor1
                        + self.multipliers[s + 1] as f32 * factor2)
                        .floor() as i32,
                ),
            }),
            false,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    at: [f32; 2],
    angle: f32,
    ground: f32,
    /// The view's new time multiplier, if it changes.
    multiplier: Option<i32>,
}

/// Zoom/pitch/rotation use integer frame counts, unlike waypoint movement's ms.
#[derive(Debug)]
struct Tween {
    start: f32,
    end: f32,
    frame: i32,
    frames: i32,
    ease: Ease,
}
impl Tween {
    fn new(start: f32, end: f32, ms: f32, ease_in: f32, ease_out: f32) -> Self {
        let ms = ms.trunc().max(1.0);
        Self {
            start,
            end,
            frame: 0,
            frames: (ms / FRAME_MS).floor().max(1.0) as i32,
            ease: Ease::new(ease_in / ms, ease_out / ms),
        }
    }
    fn step(&mut self) -> (f32, bool) {
        self.frame += 1;
        let done = self.frame >= self.frames;
        let factor = self.ease.at(self.frame as f32 / self.frames as f32);
        (
            if done {
                self.end
            } else {
                self.start + (self.end - self.start) * factor
            },
            done,
        )
    }
}
#[derive(Debug)]
struct Rotation {
    tween: Tween,
    track: bool,
    object: Option<u32>,
    last_position: [f32; 2],
    hold: i32,
    /// `m_rcInfo.startTimeMultiplier` and `endTimeMultiplier`.
    multipliers: [i32; 2],
}
impl Rotation {
    /// `m_timeMultiplier` at `factor` of the turn.
    fn multiplier(&self, factor: f32) -> i32 {
        let [start, end] = self.multipliers;
        start + (0.5 + (end - start) as f32 * factor).floor() as i32
    }
}
#[derive(Debug)]
struct Lock {
    object: u32,
    tether: Option<f32>,
}
/// W3DView's `m_timeMultiplier`, 1 by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeMultiplier(pub i32);
impl Default for TimeMultiplier {
    fn default() -> Self {
        Self(1)
    }
}
/// Client-only W3DView state. Locks update before zoom, pitch, then rotation OR path.
#[derive(Debug, Default)]
pub struct State {
    handled: usize,
    tick: u32,
    path: Option<Path>,
    rotation: Option<Rotation>,
    zoom: Option<Tween>,
    pitch: Option<Tween>,
    lock: Option<Lock>,
    follow_factor: f32,
    snap_immediate: bool,
    /// The client's wall clock (`timeGetTime`) in milliseconds, set before `frame`.
    pub clock_ms: u64,
    /// TheDisplay's letterbox and the view filter.
    pub cinematic: crate::cinematic::Cinematic,
    /// The C3 camera shakers.
    pub shakers: crate::cinematic::Shakers,
    /// SCREEN_SHAKE's CameraShakeType requests for `W3DView::shake` at the view.
    pub screen_shakes: Vec<usize>,
    /// `m_timeMultiplier`: above 1 the client draws one frame in this many and runs
    /// the logic unlimited (W3DDisplay::draw, GameEngine::update).
    pub time_multiplier: TimeMultiplier,
    /// `m_previousLookAtPosition`, for the pan blur's scroll.
    previous_look_at: [f32; 2],
    /// The mean position of the client's selected drawables, set before `frame`.
    pub selection_center: Option<[f32; 2]>,
    /// `m_isCameraSlaved` with its object and bone name.
    pub slave: Option<(u32, String)>,
}
impl State {
    /// A loaded game: the earlier camera requests stay handled (View::xfer keeps
    /// only the angle and position; paths, locks and filters in progress end).
    pub fn skip_to(&mut self, core: &rgenerals_sim::objects::World) {
        self.handled = core.script_engine().map_or(0, |e| e.camera.len());
        self.tick = core.steps();
    }
    /// `W3DView::isCameraMovementFinished`: no path, rotation, pitch or zoom runs.
    pub fn movement_finished(&self) -> bool {
        self.path.is_none()
            && self.rotation.is_none()
            && self.zoom.is_none()
            && self.pitch.is_none()
    }
    fn active(&self) -> bool {
        self.lock.is_some()
            || self.path.is_some()
            || self.rotation.is_some()
            || self.zoom.is_some()
            || self.pitch.is_some()
    }
    fn start_move(
        &mut self,
        camera: &mut crate::terrain::Camera,
        destination: [f32; 3],
        ms: f32,
        ease_in: f32,
        ease_out: f32,
    ) {
        let at = camera.look_at();
        let mut path = Path::move_to(
            [at[0], at[1], camera.target()[1]],
            camera.angle(),
            destination,
            ms,
            ease_in,
            ease_out,
        );
        path.set_multiplier(self.time_multiplier.0);
        if path.instant() {
            apply(&mut path, 1.0, camera, &mut self.time_multiplier);
        }
        self.path = Some(path);
        self.rotation = None;
    }
    /// `moveCameraTo(position, 0, 0, FALSE, 0, 0)` (OBJECT_FORCE_SELECT's centering):
    /// an unoriented move that keeps the angle.
    pub fn move_to_now(&mut self, camera: &mut crate::terrain::Camera, destination: [f32; 3]) {
        let angle = camera.angle();
        self.start_move(camera, destination, 0.0, 0.0, 0.0);
        if let Some(path) = &mut self.path {
            path.angles.fill(angle);
        }
    }
    fn final_scalar(
        &mut self,
        camera: &crate::terrain::Camera,
        zoom: bool,
        value: f32,
        ease_in: f32,
        ease_out: f32,
    ) {
        let movement = if let Some(r) = &self.rotation {
            Some((
                (r.tween.frames + r.hold - r.tween.frame) as f32 * FRAME_MS,
                camera.look_at(),
            ))
        } else {
            self.path
                .as_ref()
                .map(|p| (p.total_ms - p.elapsed_ms, p.waypoints[p.count]))
        };
        if let Some((ms, at)) = movement {
            if zoom {
                self.zoom = Some(Tween::new(
                    camera.zoom_ratio(),
                    value * camera.script_default_zoom(at),
                    ms,
                    ms * ease_in,
                    ms * ease_out,
                ));
            } else {
                self.pitch = Some(Tween::new(
                    camera.fx_pitch(),
                    value,
                    ms,
                    ms * ease_in,
                    ms * ease_out,
                ));
            }
        }
    }
    fn request(
        &mut self,
        request: CameraRequest,
        core: &rgenerals_sim::objects::World,
        camera: &mut crate::terrain::Camera,
    ) {
        match request {
            CameraRequest::Lock {
                object,
                snap,
                tether,
            } => {
                self.lock = Some(Lock { object, tether });
                // setCameraLock does not reset either the pending snap or followFactor.
                self.snap_immediate |= snap;
            }
            CameraRequest::Unlock => self.lock = None,
            CameraRequest::MoveTo {
                destination,
                milliseconds,
                ease_in,
                ease_out,
                ..
            } => self.start_move(camera, destination, milliseconds, ease_in, ease_out),
            CameraRequest::MoveAlongPath {
                first,
                milliseconds,
                shutter,
                ease_in,
                ease_out,
            } => {
                self.path = Path::linked(
                    core,
                    camera,
                    first,
                    milliseconds,
                    shutter,
                    [ease_in, ease_out],
                );
                if let Some(path) = &mut self.path {
                    path.set_multiplier(self.time_multiplier.0);
                }
                self.rotation = None;
            }
            CameraRequest::LookToward { at } | CameraRequest::FinalLookToward { at } => {
                if let Some(path) = &mut self.path {
                    let final_only = matches!(request, CameraRequest::FinalLookToward { .. });
                    path.look_toward([at[0], at[1]], final_only);
                    if !final_only && path.instant() {
                        apply(path, 1.0, camera, &mut self.time_multiplier);
                    }
                }
            }
            CameraRequest::Setup {
                destination,
                look_toward,
                zoom,
                pitch,
            } => {
                self.start_move(camera, destination, 0.0, 0.0, 0.0);
                self.request(CameraRequest::LookToward { at: look_toward }, core, camera);
                self.final_scalar(camera, false, pitch, 0.0, 0.0);
                self.final_scalar(camera, true, zoom, 0.0, 0.0);
            }
            CameraRequest::Reset {
                destination,
                milliseconds,
                ease_in,
                ease_out,
            } => {
                self.start_move(camera, destination, milliseconds, ease_in, ease_out);
                // resetCamera uses orient=false and explicitly writes the default end angle.
                let path = self.path.as_mut().unwrap();
                path.angles[2] = 0.0;
                self.zoom = Some(Tween::new(
                    camera.zoom_ratio(),
                    camera.script_default_zoom([destination[0], destination[1]]),
                    milliseconds,
                    ease_in,
                    ease_out,
                ));
                self.pitch = Some(Tween::new(
                    camera.fx_pitch(),
                    1.0,
                    milliseconds,
                    ease_in,
                    ease_out,
                ));
            }
            CameraRequest::Rotate {
                rotations,
                milliseconds,
                ease_in,
                ease_out,
            } => {
                self.rotation = Some(Rotation {
                    tween: Tween::new(
                        camera.angle(),
                        camera.angle() + 2.0 * PI * rotations,
                        milliseconds,
                        ease_in,
                        ease_out,
                    ),
                    track: false,
                    object: None,
                    last_position: [0.0; 2],
                    hold: 0,
                    multipliers: [self.time_multiplier.0; 2],
                });
                self.path = None;
            }
            CameraRequest::RotateToward {
                at,
                milliseconds,
                ease_in,
                ease_out,
                reverse,
            } => {
                let pos = camera.look_at();
                let (dx, dy) = (at[0] - pos[0], at[1] - pos[1]);
                if dx.hypot(dy) < 0.1 {
                    return;
                }
                let mut end = heading(dx, dy).unwrap();
                if reverse {
                    end += if camera.angle() < end {
                        -2.0 * PI
                    } else {
                        2.0 * PI
                    };
                }
                self.rotation = Some(Rotation {
                    tween: Tween::new(camera.angle(), end, milliseconds, ease_in, ease_out),
                    track: false,
                    object: None,
                    last_position: [0.0; 2],
                    hold: 0,
                    multipliers: [self.time_multiplier.0; 2],
                });
                self.path = None;
            }
            CameraRequest::RotateTowardObject {
                object,
                milliseconds,
                hold,
                ease_in,
                ease_out,
            } => {
                let pos = core
                    .object(object)
                    .map_or([0.0; 2], |o| [o.position[0], o.position[1]]);
                self.rotation = Some(Rotation {
                    tween: Tween::new(
                        camera.angle(),
                        camera.angle(),
                        milliseconds,
                        ease_in,
                        ease_out,
                    ),
                    track: true,
                    object: Some(object),
                    last_position: pos,
                    hold: (hold.trunc().max(0.0) / FRAME_MS).floor() as i32,
                    multipliers: [self.time_multiplier.0; 2],
                });
                self.path = None;
            }
            CameraRequest::Zoom {
                value,
                milliseconds,
                ease_in,
                ease_out,
            } => {
                self.zoom = Some(Tween::new(
                    camera.zoom_ratio(),
                    value,
                    milliseconds,
                    ease_in,
                    ease_out,
                ))
            }
            CameraRequest::Pitch {
                value,
                milliseconds,
                ease_in,
                ease_out,
            } => {
                self.pitch = Some(Tween::new(
                    camera.fx_pitch(),
                    value,
                    milliseconds,
                    ease_in,
                    ease_out,
                ))
            }
            CameraRequest::FinalZoom {
                value,
                ease_in,
                ease_out,
            } => self.final_scalar(camera, true, value, ease_in, ease_out),
            CameraRequest::FinalPitch {
                value,
                ease_in,
                ease_out,
            } => self.final_scalar(camera, false, value, ease_in, ease_out),
            CameraRequest::FreezeAngle => {
                if let Some(r) = &mut self.rotation {
                    if r.track {
                        r.object = None;
                    } else {
                        r.tween.start = camera.angle();
                        r.tween.end = camera.angle();
                    }
                }
                if let Some(p) = &mut self.path {
                    for i in 1..=p.count {
                        p.angles[i] = p.angles[0];
                    }
                }
            }
            CameraRequest::RollingAverage { frames } => {
                if let Some(p) = &mut self.path {
                    p.rolling_average = frames.max(1);
                }
            }
            CameraRequest::LetterBox { on } => {
                if let Some(limited) = self.cinematic.letterbox(on, self.clock_ms) {
                    camera.zoom_limited = limited;
                }
            }
            CameraRequest::BlackWhite { begin, frames } => {
                self.cinematic.black_white(begin, frames);
            }
            CameraRequest::Shaker {
                at,
                radius,
                seconds,
                degrees,
            } => self.shakers.add(at, radius, seconds, degrees),
            CameraRequest::ScreenShake { intensity } => {
                self.screen_shakes.push(intensity.clamp(0, 5) as usize);
            }
            CameraRequest::MotionBlur {
                zoom_in,
                saturate,
                jump,
            } => self.cinematic.motion_blur(zoom_in, saturate, jump),
            CameraRequest::MotionBlurEndFollow => self.cinematic.motion_blur_end_follow(),
            CameraRequest::MotionBlurFollow { factor } => self.cinematic.motion_blur_follow(factor),
            CameraRequest::Default { max_height } => camera.set_default_view(max_height),
            CameraRequest::TimeMultiplier { value } => self.time_multiplier.0 = value,
            // The zoom and pitch end multipliers are never read.
            CameraRequest::FinalTimeMultiplier { value } => {
                if let Some(r) = &mut self.rotation {
                    r.multipliers[1] = value;
                } else if let Some(p) = &mut self.path {
                    p.final_multiplier(value);
                } else {
                    self.time_multiplier.0 = value;
                }
            }
            // A rotation about a point keeps its place.
            // A missing object ends slave mode at the next update.
            CameraRequest::Slave { object, bone } => {
                self.slave = object.map(|o| (o, bone));
            }
            CameraRequest::Unslave => self.slave = None,
            CameraRequest::FinalMoveToSelection => {
                if let (None, Some(path), Some(at)) =
                    (&self.rotation, &mut self.path, self.selection_center)
                {
                    path.final_move_to(at);
                }
            }
        }
    }
    fn update_lock(
        &mut self,
        core: &rgenerals_sim::objects::World,
        camera: &mut crate::terrain::Camera,
        running: bool,
    ) {
        let Some(lock) = &self.lock else {
            self.follow_factor = 0.0;
            return;
        };
        // Even a missing target cancels a path before the lock is released.
        self.path = None;
        let Some(object) = core.object(lock.object) else {
            self.lock = None;
            self.follow_factor = 0.0;
            return;
        };
        self.follow_factor = (self.follow_factor + 0.05).min(1.0);
        let at = camera.look_at();
        // Paused or script-frozen time keeps the previous position.
        if running && !core.script_engine().is_some_and(|e| e.freeze_by_script) {
            self.previous_look_at = at;
        }
        let [x, y, z] = object.position;
        let (dx, dy) = (x - at[0], y - at[1]);
        let ratio = if let Some(play) = lock.tether {
            let distance_squared = dx * dx + dy * dy;
            let threshold_squared = core.partition_cell_size().powi(2);
            if distance_squared >= threshold_squared {
                (1.0 - threshold_squared / distance_squared) * 0.5
            } else {
                0.01 * play
            }
        } else {
            self.follow_factor
        };
        camera.lock_position(if self.snap_immediate {
            [x, y, z]
        } else {
            [at[0] + dx * ratio, at[1] + dy * ratio, z]
        });
        if lock.tether.is_none()
            && core.using_airborne_locomotor(lock.object)
            && core.above_terrain_or_water(lock.object)
        {
            let ideal = norm(core.orientation(lock.object).unwrap() - PI / 2.0);
            let angle = if self.snap_immediate {
                ideal
            } else {
                norm(camera.angle() + norm(ideal - norm(camera.angle())) * 0.1)
            };
            camera.script_angle(angle);
        }
        self.snap_immediate = false;
    }
    fn step(&mut self, core: &rgenerals_sim::objects::World, camera: &mut crate::terrain::Camera) {
        self.update_lock(core, camera, true);
        if let Some(z) = &mut self.zoom {
            let (v, done) = z.step();
            camera.script_zoom(v);
            if done {
                self.zoom = None;
            }
        }
        if let Some(p) = &mut self.pitch {
            let (v, done) = p.step();
            camera.script_pitch(v);
            if done {
                self.pitch = None;
            }
        }
        if self.rotation.is_some() || self.path.is_some() {
            self.previous_look_at = camera.look_at();
        }
        if let Some(r) = &mut self.rotation {
            let (value, done) = r.tween.step();
            if r.track {
                if let Some(o) = r.object.and_then(|id| core.object(id)) {
                    r.last_position = [o.position[0], o.position[1]];
                }
                let at = camera.look_at();
                let (dx, dy) = (r.last_position[0] - at[0], r.last_position[1] - at[1]);
                if dx.hypot(dy) >= 0.1 {
                    let angle = heading(dx, dy).unwrap();
                    let value = if r.tween.frame <= r.tween.frames {
                        let factor = r
                            .tween
                            .ease
                            .at(r.tween.frame as f32 / r.tween.frames as f32);
                        self.time_multiplier.0 = r.multiplier(factor);
                        norm(camera.angle() + norm(angle - camera.angle()) * factor)
                    } else {
                        angle
                    };
                    camera.script_angle(value);
                }
            } else {
                if r.tween.frame <= r.tween.frames {
                    let factor = r
                        .tween
                        .ease
                        .at(r.tween.frame as f32 / r.tween.frames as f32);
                    self.time_multiplier.0 = r.multiplier(factor);
                }
                camera.script_angle(if done { value } else { norm(value) });
            }
            if r.tween.frame >= r.tween.frames + r.hold {
                self.rotation = None;
            }
        } else if let Some(path) = &mut self.path
            && apply(path, FRAME_MS, camera, &mut self.time_multiplier)
        {
            self.path = None;
        }
    }
}
/// Consume requests at their world step, then advance 33 ms per step. Paused
/// clients consume same-tick requests without advancing effects. Locks still update
/// once per client draw (also while paused), or per logic frame in a batched update.
pub fn frame(
    state: &mut State,
    core: &rgenerals_sim::objects::World,
    camera: &mut crate::terrain::Camera,
    tracking: Option<[f32; 2]>,
) -> bool {
    let engine = core.script_engine();
    // World steps, which keep counting while time is frozen (the view still moves).
    let now = core.steps();
    let first = if now > state.tick { state.tick } else { now };
    let mut scripted = state.active();
    for tick in first..=now {
        while let Some((at, request)) = engine.and_then(|e| e.camera.get(state.handled)) {
            if *at > tick {
                break;
            }
            state.request(request.clone(), core, camera);
            state.handled += 1;
        }
        // GameClient selection tracking calls lookAt before Display updates views.
        // lookAt interrupts paths and rotation, but leaves the object lock intact.
        if let Some(at) = tracking.filter(|_| tick < now || first == now) {
            state.path = None;
            state.rotation = None;
            camera.set_look_at(at);
        }
        // World executes scripts before incrementing its tick.
        if tick < now {
            scripted |= state.active();
            state.step(core, camera);
        }
    }
    if first == now {
        state.update_lock(core, camera, false);
    }
    state.tick = now;
    scripted || state.active()
}
/// One drawn frame's view filter; a motion blur jump's `lookAt` at its peak drops
/// any path or rotation, as selection tracking's does.
pub fn view_filter(
    state: &mut State,
    tick: u32,
    camera: &mut crate::terrain::Camera,
) -> Option<crate::cinematic::ViewFilter> {
    let scroll = delta_scroll(state.previous_look_at, camera);
    let (filter, look) = state.cinematic.draw(tick, scroll);
    if let Some(at) = look {
        state.path = None;
        state.rotation = None;
        camera.set_look_at([at[0], at[1]]);
    }
    filter
}
/// `calcDeltaScroll`: the screen movement (in normalized device units) from the
/// previous look-at point to the current one, both on the ground level plane;
/// zero if either is outside the view.
fn delta_scroll(previous: [f32; 2], camera: &crate::terrain::Camera) -> [f32; 2] {
    let ground = camera.target()[1];
    let rows = camera.view_rows();
    let device = |[x, y]: [f32; 2]| {
        let [px, py] = camera.project([x, ground, y])?;
        let inside = (0.0..=crate::render::WIDTH).contains(&px) && (0.0..=rows).contains(&py);
        inside.then(|| [px / crate::render::WIDTH * 2.0 - 1.0, 1.0 - py / rows * 2.0])
    };
    match (device(previous), device(camera.look_at())) {
        (Some(a), Some(b)) => [b[0] - a[0], b[1] - a[1]],
        _ => [0.0; 2],
    }
}
fn apply(
    path: &mut Path,
    ms: f32,
    camera: &mut crate::terrain::Camera,
    multiplier: &mut TimeMultiplier,
) -> bool {
    let (moved, done) = path.advance(ms, camera.angle());
    if let Some(p) = moved {
        camera.script_pose(p.at, p.ground, p.angle);
        if let Some(m) = p.multiplier {
            multiplier.0 = m;
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> rgenerals_sim::objects::World {
        world_with_locomotor(None)
    }
    fn world_with_locomotor(surfaces: Option<u32>) -> rgenerals_sim::objects::World {
        use rgenerals_sim::objects::{
            AimInputs, ModuleData, ModuleSpec, Scenario, Setup, TerrainSetup, ThingTemplate, World,
        };
        use rgenerals_sim::players::{Kind, Player, Registry, Team};
        use rgenerals_sim::scheduler::Phase;
        let terrain = surfaces.map(|_| {
            std::sync::Arc::new(
                rgenerals_sim::terrain::Terrain::new(
                    102,
                    102,
                    1,
                    vec![0; 102 * 102],
                    vec![0; 13 * 102],
                    vec![[100, 100]],
                    0,
                )
                .unwrap(),
            )
        });
        let mut scenario = Scenario {
            schema_version: 2,
            rules: rgenerals_sim::RULES.into(),
            tick_limit: 100,
            terrain: terrain.as_ref().map(|_| TerrainSetup {
                map: "synthetic.map".into(),
                active_boundary: 0,
            }),
            objects: vec![Setup {
                id: Some(1),
                player: 1,
                unit: "Rock".into(),
                position: [100.0, 0.0, 0.0],
                angle: 0.0,
                aim_inputs: AimInputs {
                    relative_angle: 0.0,
                    aim_delta: 0.0,
                    preventing_aim: false,
                },
                module_tags: None,
                team: None,
            }],
            players: Some(Registry {
                players: vec![Player {
                    id: 1,
                    name: "p".into(),
                    key: "p".into(),
                    display_name: None,
                    faction: String::new(),
                    side: String::new(),
                    base_side: String::new(),
                    beacon: None,
                    playable: true,
                    kind: Kind::Human,
                    skirmish: false,
                    difficulty: Default::default(),
                    start_index: None,
                    default_team: 0,
                }],
                teams: vec![Team {
                    name: "teamp".into(),
                    owner: 1,
                    singleton: true,
                    attitude: 0,
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut second = scenario.objects[0].clone();
        second.id = Some(2);
        second.position = [0.0, 100.0, 10.0];
        scenario.objects.push(second);
        let module = |data, interfaces, phase| ModuleSpec {
            data,
            interfaces,
            phase,
            construct: vec![],
            created: vec![],
            helper: false,
        };
        let mut modules = vec![module(
            ModuleData::ActiveBody {
                tag: "body".into(),
                max_health: 100.0,
                initial_health: 100.0,
                hive: vec![],
                swallow: vec![],
                subdual: None,
                life: Default::default(),
            },
            rgenerals_sim::objects::MODULEINTERFACE_BODY,
            Phase::Normal,
        )];
        if surfaces.is_some() {
            modules.extend([
                module(
                    ModuleData::AiUpdate {
                        tag: "ai".into(),
                        dozer_bored_frames: None,
                        dozer: None,
                        forbid_player_commands: false,
                        locomotor_sleep: rgenerals_sim::scheduler::SLEEP_FOREVER,
                        force_idle_frames: 1,
                        mood: None,
                        turrets: vec![],
                        jet: None,
                        chinook: None,
                        hack: None,
                        deploy: None,
                        assault: None,
                        wander: false,
                        deliver: false,
                        script_delivery: None,
                        railed: None,
                        flight_deck: false,
                        transport: false,
                    },
                    rgenerals_sim::objects::MODULEINTERFACE_UPDATE,
                    Phase::Initial,
                ),
                module(
                    ModuleData::Physics {
                        tag: "physics".into(),
                        bounce: false,
                    },
                    rgenerals_sim::objects::MODULEINTERFACE_UPDATE,
                    Phase::Physics,
                ),
            ]);
        }
        let mut world = World::with_terrain(
            &scenario,
            vec![ThingTemplate {
                name: "Rock".into(),
                modules,
                ..Default::default()
            }]
            .into(),
            terrain.clone(),
        )
        .unwrap();
        if let Some(surfaces) = surfaces {
            use rgenerals_sim::{
                locomotor,
                objects::MoveSpec,
                partition::{Geometry, Shape},
                pathfinding::{GroundGrid, Water, WaterPolygon},
            };
            world
                .enable_partition(
                    100.0,
                    &[Geometry {
                        shape: Shape::Cylinder,
                        small: true,
                        major: 1.0,
                        minor: 1.0,
                    }],
                )
                .unwrap();
            world
                .enable_physics(&[Some(rgenerals_sim::physics::Definition {
                    mass: 5.0,
                    gravity: -0.1,
                    forward_friction: 0.15,
                    lateral_friction: 0.15,
                    aerodynamic_friction: 0.0,
                    min_fall_speed: 2.0,
                    fall_damage_factor: 1.0,
                    allow_bounce: false,
                    kill_when_resting: false,
                    pitch_roll_yaw_factor: 2.0,
                    shock: rgenerals_sim::physics::DEFAULT_SHOCK,
                    center_of_mass_offset: 0.0,
                    ground_stiffness: 0.5,
                    no_collide_force: false,
                })])
                .unwrap();
            let grid = GroundGrid::new(
                terrain.unwrap(),
                Water::new(vec![WaterPolygon {
                    id: 1,
                    points: vec![
                        [200, 200, 20],
                        [400, 200, 20],
                        [400, 400, 20],
                        [200, 400, 20],
                    ],
                    name: String::new(),
                }])
                .unwrap(),
            )
            .unwrap();
            world
                .enable_movement(
                    &[Some(MoveSpec {
                        locomotor: locomotor::Definition {
                            speed: 1.0,
                            damaged_speed: 0.5,
                            turn_rate: 0.3,
                            damaged_turn_rate: 0.1,
                            acceleration: 0.1,
                            damaged_acceleration: 0.05,
                            braking: 0.1,
                            wander_width: 0.0,
                            wander_length: 1.0,
                            wander_about_point_radius: 0.0,
                            downhill_only: false,
                            allow_airborne_motive: true,
                            stick_to_ground: false,
                            airborne_friction: false,
                            extra_2d_friction: 0.0,
                            works_when_dead: false,
                            slide_into_place: 0.0,
                            airborne_targeting_height: locomotor::never_airborne(),
                            air: None,
                            thrust: None,
                            ground_hover: None,
                            wheels: None,
                            treads: false,
                            climber: false,
                            tread_pivot: None,
                            sway: Default::default(),
                        },
                        crusher: false,
                        crusher_level: 0,
                        close_enough: 1.0,
                        close_enough_3d: false,
                        group_priority: 1,
                        surfaces,
                        alternates: Vec::new(),
                        bounding_radius: 1.0,
                        infantry: false,
                        line_of_sight: false,
                        taxi: None,
                        upgraded: None,
                        panic: None,
                        supersonic: None,
                        sluggish: None,
                        freefall: None,
                        wander: None,
                    })],
                    &[[2.0, 1.0]],
                    &grid,
                )
                .unwrap();
        }
        world
    }
    fn camera() -> crate::terrain::Camera {
        let mut camera = crate::terrain::Camera::looking_at([0.0, 20.0, 0.0], 0.0, 0.6, 300.0);
        camera.stock([37.5, 0.0, 232.0]);
        camera
    }
    fn close(actual: f32, expected: f32) {
        assert!((actual - expected).abs() < 1e-4, "{actual} != {expected}");
    }

    /// Source-derived View lock setters and W3DView update: smoothing ramps across
    /// replacements; an observed unlock resets it, but a pending snap survives setters.
    #[test]
    fn follow_locks_ramp_snap_and_retain_pending_state() {
        let core = world();
        let mut camera = camera();
        let height = camera.eye()[1];
        let mut state = State::default();
        let follow = |object, snap| CameraRequest::Lock {
            object,
            snap,
            tether: None,
        };
        state.request(follow(1, false), &core, &mut camera);
        state.step(&core, &mut camera);
        assert_eq!(camera.target(), [5.0, 0.0, 0.0]);
        close(camera.eye()[1], height);
        state.step(&core, &mut camera);
        close(camera.look_at()[0], 14.5);
        state.request(follow(2, false), &core, &mut camera);
        state.step(&core, &mut camera);
        close(camera.look_at()[0], 12.325);
        close(camera.look_at()[1], 15.0);
        close(camera.target()[1], 10.0);
        close(camera.eye()[1], height);
        state.request(CameraRequest::Unlock, &core, &mut camera);
        state.request(follow(1, false), &core, &mut camera);
        state.step(&core, &mut camera);
        close(state.follow_factor, 0.2);
        state.request(CameraRequest::Unlock, &core, &mut camera);
        state.step(&core, &mut camera);
        assert!(!state.active());
        state.request(follow(1, false), &core, &mut camera);
        state.step(&core, &mut camera);
        close(state.follow_factor, 0.05);
        state.request(follow(1, true), &core, &mut camera);
        state.request(CameraRequest::Unlock, &core, &mut camera);
        state.request(follow(2, false), &core, &mut camera);
        state.step(&core, &mut camera);
        assert_eq!(camera.look_at(), [0.0, 100.0]);
        assert!(!state.snap_immediate);
        for _ in 0..25 {
            state.step(&core, &mut camera);
        }
        close(state.follow_factor, 1.0);
    }

    /// Source-derived tether: PartitionCellSize is the radius, play scales only the
    /// inside-cell recentering, and exactly on the threshold there is no movement.
    #[test]
    fn tether_uses_partition_distance_and_unclamped_inside_play() {
        let mut core =
            world_with_locomotor(Some(rgenerals_sim::pathfinding::LOCOMOTORSURFACE_GROUND));
        let mut camera = camera();
        let mut state = State::default();
        let tether = |play, snap| CameraRequest::Lock {
            object: 1,
            snap,
            tether: Some(play),
        };
        core.set_position(1, [200.0, 0.0, 30.0]).unwrap();
        state.request(tether(5.0, false), &core, &mut camera);
        state.step(&core, &mut camera);
        close(camera.look_at()[0], 75.0);
        close(camera.target()[1], 30.0);
        camera.lock_position([0.0; 3]);
        core.set_position(1, [100.0, 0.0, 30.0]).unwrap();
        state.step(&core, &mut camera);
        close(camera.look_at()[0], 0.0);
        core.set_position(1, [50.0, 0.0, 30.0]).unwrap();
        state.step(&core, &mut camera);
        close(camera.look_at()[0], 2.5);
        state.request(tether(0.0, false), &core, &mut camera);
        state.step(&core, &mut camera);
        close(camera.look_at()[0], 2.5);
        state.request(tether(200.0, false), &core, &mut camera);
        state.step(&core, &mut camera);
        close(camera.look_at()[0], 97.5);
        state.request(tether(0.0, true), &core, &mut camera);
        state.step(&core, &mut camera);
        assert_eq!(camera.look_at(), [50.0, 0.0]);
    }

    /// Source-derived lock cancellation precedes object lookup, death alone does not
    /// release a lock, and scalar/rotation effects continue after lock positioning.
    #[test]
    fn lock_lifetime_and_effect_order_match_view_updates() {
        use rgenerals_sim::scripts::{Action, Condition, Difficulty, List, Script};
        let mut core = world();
        core.name_object(1, "target");
        core.enable_scripts(vec![List {
            player: 1,
            difficulty: Difficulty::Normal,
            groups: vec![],
            scripts: vec![Script {
                name: "kill".into(),
                active: true,
                one_shot: true,
                easy: true,
                normal: true,
                hard: true,
                subroutine: false,
                delay_seconds: 0,
                conditions: vec![vec![Condition::True]],
                actions: vec![Action::NamedKill {
                    unit: "target".into(),
                }],
                false_actions: vec![],
                frame_to_evaluate: 0,
            }],
        }])
        .unwrap();
        core.step(|_| {});
        assert_eq!(core.object(1).unwrap().actor.health, 0.0);
        let mut camera = camera();
        let mut state = State::default();
        state.request(
            CameraRequest::Lock {
                object: 1,
                snap: true,
                tether: None,
            },
            &core,
            &mut camera,
        );
        state.start_move(&mut camera, [900.0, 900.0, 90.0], 330.0, 0.0, 0.0);
        state.request(
            CameraRequest::Zoom {
                value: 2.0,
                milliseconds: 66.0,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            &core,
            &mut camera,
        );
        state.request(
            CameraRequest::Pitch {
                value: 0.5,
                milliseconds: 66.0,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            &core,
            &mut camera,
        );
        state.step(&core, &mut camera);
        assert!(state.lock.is_some() && state.path.is_none());
        assert_eq!(camera.look_at(), [100.0, 0.0]);
        close(camera.zoom_ratio(), 1.5);
        close(camera.fx_pitch(), 0.75);
        state.request(
            CameraRequest::Rotate {
                rotations: 0.5,
                milliseconds: 66.0,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            &core,
            &mut camera,
        );
        state.step(&core, &mut camera);
        close(camera.angle(), PI / 2.0);
        assert!(state.lock.is_some());
        core.destroy(1).unwrap();
        state.start_move(&mut camera, [900.0, 900.0, 90.0], 330.0, 0.0, 0.0);
        state.step(&core, &mut camera);
        assert!(state.lock.is_none() && state.path.is_none());
        close(state.follow_factor, 0.0);
        state.start_move(&mut camera, [900.0, 900.0, 90.0], 330.0, 0.0, 0.0);
        state.request(
            CameraRequest::Lock {
                object: 2,
                snap: false,
                tether: None,
            },
            &core,
            &mut camera,
        );
        state.request(CameraRequest::Unlock, &core, &mut camera);
        state.step(&core, &mut camera);
        assert!(state.path.is_some());
    }

    /// Source-derived aircraft heading uses the active AIR locomotor and height
    /// above terrain or water, turns by the short arc and never applies to tether.
    #[test]
    fn follow_heading_requires_an_air_locomotor_above_the_surface() {
        use rgenerals_sim::pathfinding::{LOCOMOTORSURFACE_AIR, LOCOMOTORSURFACE_GROUND};
        let mut core = world_with_locomotor(Some(LOCOMOTORSURFACE_AIR));
        let mut camera = camera();
        let mut state = State::default();
        let follow = |snap| CameraRequest::Lock {
            object: 1,
            snap,
            tether: None,
        };
        core.set_position(1, [100.0, 0.0, 30.0]).unwrap();
        core.set_orientation(1, -PI / 2.0).unwrap();
        camera.script_angle(-PI + 0.2);
        state.request(follow(false), &core, &mut camera);
        state.step(&core, &mut camera);
        close(camera.angle(), -PI + 0.18);
        core.set_orientation(1, 0.0).unwrap();
        for z in [10.0, 20.0] {
            core.set_position(1, [300.0, 300.0, z]).unwrap();
            camera.script_angle(0.0);
            state.request(follow(true), &core, &mut camera);
            state.step(&core, &mut camera);
            close(camera.angle(), 0.0);
        }
        core.set_position(1, [300.0, 300.0, 30.0]).unwrap();
        state.request(follow(true), &core, &mut camera);
        state.step(&core, &mut camera);
        close(camera.angle(), -PI / 2.0);
        camera.script_angle(0.0);
        state.request(
            CameraRequest::Lock {
                object: 1,
                snap: true,
                tether: Some(1.0),
            },
            &core,
            &mut camera,
        );
        state.step(&core, &mut camera);
        close(camera.angle(), 0.0);
        core.set_position(1, [100.0, 0.0, 0.0]).unwrap();
        state.request(follow(true), &core, &mut camera);
        state.step(&core, &mut camera);
        close(camera.angle(), 0.0);
        let mut ground = world_with_locomotor(Some(LOCOMOTORSURFACE_GROUND));
        ground.set_position(1, [100.0, 0.0, 30.0]).unwrap();
        state.request(follow(true), &ground, &mut camera);
        state.step(&ground, &mut camera);
        close(camera.angle(), 0.0);
    }

    /// Synthetic client integration: locks advance on same-tick/paused draws while
    /// effects hold. GameClient selection lookAt precedes locks and clears movements.
    #[test]
    fn paused_locks_and_selection_tracking_keep_client_update_order() {
        let mut core = world();
        let mut camera = camera();
        let mut state = State::default();
        assert!(!frame(&mut state, &core, &mut camera, Some([50.0, 0.0])));
        assert_eq!(camera.look_at(), [50.0, 0.0]); // Works without a script engine.
        state.request(
            CameraRequest::Lock {
                object: 1,
                snap: false,
                tether: None,
            },
            &core,
            &mut camera,
        );
        state.request(
            CameraRequest::Zoom {
                value: 2.0,
                milliseconds: 66.0,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            &core,
            &mut camera,
        );
        assert!(frame(&mut state, &core, &mut camera, Some([50.0, 0.0])));
        close(camera.look_at()[0], 52.5);
        close(camera.zoom_ratio(), 1.0);
        frame(&mut state, &core, &mut camera, None);
        close(camera.look_at()[0], 57.25);
        close(camera.zoom_ratio(), 1.0);
        core.step(|_| {});
        frame(&mut state, &core, &mut camera, Some([50.0, 0.0]));
        close(camera.look_at()[0], 57.5);
        close(camera.zoom_ratio(), 1.5);
        state.request(
            CameraRequest::Rotate {
                rotations: 0.5,
                milliseconds: 66.0,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            &core,
            &mut camera,
        );
        frame(&mut state, &core, &mut camera, Some([50.0, 0.0]));
        assert!(state.rotation.is_none());
        close(camera.look_at()[0], 60.0);
        state.start_move(&mut camera, [900.0, 900.0, 0.0], 330.0, 0.0, 0.0);
        state.request(CameraRequest::Unlock, &core, &mut camera);
        frame(&mut state, &core, &mut camera, Some([50.0, 0.0]));
        assert!(state.path.is_none());
        assert_eq!(camera.look_at(), [50.0, 0.0]);
    }

    /// Source-derived setupWaypointPath/moveAlongWaypointPath: ground follows total
    /// segment distance, corners use the quadratic curve, and rolling average affects
    /// only the angle. Intermediate terrain heights never enter this interpolation.
    #[test]
    fn linked_path_blends_endpoint_ground_and_rounds_corners() {
        let mut path = Path::from_points(
            [0.0; 2],
            0.4,
            vec![[100.0, 0.0], [100.0, 300.0]],
            400.0,
            1,
            [0.0; 2],
        );
        path.set_ground(20.0, 100.0);
        assert_eq!(&path.ground[1..=3], &[20.0, 40.0, 100.0]);
        let mut averaged = path.clone();
        averaged.rolling_average = 4;
        let (first, _) = path.advance(50.0, 0.4);
        let (smooth, _) = averaged.advance(50.0, 0.4);
        let (first, smooth) = (first.unwrap(), smooth.unwrap());
        assert_eq!(first.at, smooth.at);
        close(first.ground, 30.0);
        close(smooth.angle, 0.4 + norm(first.angle - 0.4) / 4.0);
        let (corner, _) = path.advance(50.0, first.angle);
        let corner = corner.unwrap();
        assert_eq!(corner.at, [87.5, 37.5]);
        close(corner.ground, 40.0);
        let before = path.angles.clone();
        path.look_toward([500.0, 300.0], true);
        assert_eq!(path.angles[1], before[1]);
        close(path.angles[3], -PI / 2.0);
        let (end, done) = path.advance(301.0, corner.angle);
        assert!(done);
        assert_eq!(end.unwrap().at, [100.0, 300.0]);
        close(end.unwrap().ground, 100.0);
    }

    /// Source-derived link-zero traversal, MAP_XY_FACTOR point dropping/push-back,
    /// MAX_WAYPOINTS and integer shutter. A malformed near-point cycle terminates.
    #[test]
    fn linked_path_uses_first_links_caps_points_and_holds_the_shutter() {
        use rgenerals_sim::triggers::Waypoint;
        let waypoint = |position, links| Waypoint {
            position,
            links,
            name: String::new(),
            labels: Default::default(),
        };
        let mut core = world();
        core.enable_waypoints(vec![
            waypoint([5.0, 0.0], vec![1]),
            waypoint([100.0, 0.0], vec![2, 0]),
            waypoint([100.0, 200.0], vec![3]),
            waypoint([101.0, 200.0], vec![]),
        ]);
        let camera = camera();
        let mut path = Path::linked(&core, &camera, 0, 1000.0, 99.9, [0.0; 2]).unwrap();
        assert_eq!(path.count, 3);
        assert_eq!(
            &path.waypoints[1..=3],
            &[[0.0, 0.0], [100.0, 0.0], [101.0, 200.0]]
        );
        assert!(path.advance(FRAME_MS, 0.0).0.is_none());
        assert!(path.advance(FRAME_MS, 0.0).0.is_none());
        assert!(path.advance(FRAME_MS, 0.0).0.is_some());
        core.enable_waypoints(vec![
            waypoint([100.0, 0.0], vec![1]),
            waypoint([200.0, 0.0], vec![0]),
        ]);
        assert_eq!(
            Path::linked(&core, &camera, 0, 1000.0, 0.0, [0.0; 2])
                .unwrap()
                .count,
            25
        );
        core.enable_waypoints(vec![waypoint([5.0, 0.0], vec![0])]);
        assert!(Path::linked(&core, &camera, 0, 1000.0, 0.0, [0.0; 2]).is_none());
    }

    /// Source-derived independent zoom/pitch frame counts, final modifiers over the
    /// remaining move, and rotation/path replacement without cancelling scalar FX.
    #[test]
    fn modifiers_share_remaining_time_and_survive_movement_interruptions() {
        let core = world();
        let mut camera = camera();
        let mut state = State::default();
        state.start_move(&mut camera, [300.0, 0.0, 80.0], 100.9, 0.0, 0.0);
        state.request(
            CameraRequest::Zoom {
                value: 2.0,
                milliseconds: 100.9,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            &core,
            &mut camera,
        );
        state.request(
            CameraRequest::Pitch {
                value: 0.4,
                milliseconds: 100.9,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            &core,
            &mut camera,
        );
        state.step(&core, &mut camera);
        close(camera.zoom_ratio(), 4.0 / 3.0);
        close(camera.fx_pitch(), 0.8);
        close(camera.target()[1], 39.8);
        state.request(
            CameraRequest::FinalPitch {
                value: 0.2,
                ease_in: 0.25,
                ease_out: 0.5,
            },
            &core,
            &mut camera,
        );
        assert_eq!(state.pitch.as_ref().unwrap().frames, 2); // 67 ms remaining.
        assert_eq!(state.pitch.as_ref().unwrap().ease, Ease::new(0.25, 0.5));
        let position = camera.look_at();
        state.request(
            CameraRequest::Rotate {
                rotations: 1.0,
                milliseconds: 66.0,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            &core,
            &mut camera,
        );
        assert!(state.path.is_none());
        state.step(&core, &mut camera);
        assert_eq!(camera.look_at(), position);
        state.step(&core, &mut camera);
        close(camera.angle(), 2.0 * PI); // Native completion retains the raw end angle.
        close(camera.zoom_ratio(), 2.0);
        close(camera.fx_pitch(), 0.2);
        assert!(!state.active());
        state.start_move(&mut camera, [600.0, 0.0, 40.0], 99.0, 0.0, 0.0);
        state.request(
            CameraRequest::FinalZoom {
                value: 0.5,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            &core,
            &mut camera,
        );
        let desired = camera.script_default_zoom([600.0, 0.0]) * 0.5;
        for _ in 0..4 {
            state.step(&core, &mut camera);
        }
        close(camera.zoom_ratio(), desired);
        assert_eq!(camera.look_at(), [600.0, 0.0]);
    }

    /// Source-derived W3DView time multiplier: set alone it applies at once; a
    /// rotation eases from its start to the final multiplier, a path blends each
    /// point's multiplier by distance (`cameraModFinalTimeMultiplier`).
    #[test]
    fn time_multipliers_follow_rotations_and_paths() {
        let core = world();
        let mut camera = camera();
        let mut state = State::default();
        assert_eq!(state.time_multiplier.0, 1);
        let request = |state: &mut State, camera: &mut crate::terrain::Camera, r| {
            state.request(r, &core, camera);
        };
        request(
            &mut state,
            &mut camera,
            CameraRequest::FinalTimeMultiplier { value: 3 },
        );
        assert_eq!(state.time_multiplier.0, 3);
        request(
            &mut state,
            &mut camera,
            CameraRequest::TimeMultiplier { value: 1 },
        );
        let rotate = CameraRequest::Rotate {
            rotations: 0.25,
            milliseconds: 330.0,
            ease_in: 0.0,
            ease_out: 0.0,
        };
        request(&mut state, &mut camera, rotate);
        request(
            &mut state,
            &mut camera,
            CameraRequest::FinalTimeMultiplier { value: 5 },
        );
        for _ in 0..5 {
            state.step(&core, &mut camera);
        }
        assert_eq!(state.time_multiplier.0, 3); // 1 + floor(0.5 + 4 * 0.5)
        for _ in 0..5 {
            state.step(&core, &mut camera);
        }
        assert_eq!(state.time_multiplier.0, 5);
        assert!(state.rotation.is_none());
        request(
            &mut state,
            &mut camera,
            CameraRequest::TimeMultiplier { value: 1 },
        );
        state.start_move(&mut camera, [300.0, 0.0, 0.0], 330.0, 0.0, 0.0);
        request(
            &mut state,
            &mut camera,
            CameraRequest::FinalTimeMultiplier { value: 4 },
        );
        assert_eq!(state.path.as_ref().unwrap().multipliers[1..3], [1, 4]);
        for _ in 0..4 {
            state.step(&core, &mut camera);
        }
        assert_eq!(state.time_multiplier.0, 2); // floor(0.5 + 0.6 + 1.6)
        for _ in 0..5 {
            state.step(&core, &mut camera);
        }
        assert_eq!(state.time_multiplier.0, 4); // floor(0.5 + 0.1 + 3.6)
    }

    /// Source-derived `cameraModFinalMoveTo` (MOVE_CAMERA_TO_SELECTION): a path ends
    /// at the selection's mean, a rotation or an empty selection ignores it; and
    /// `setDefaultView` scales MaxCameraHeight, at least MinCameraHeight.
    #[test]
    fn selection_retargets_paths_and_default_view_scales_the_height() {
        let core = world();
        let mut camera = camera();
        let mut state = State::default();
        state.start_move(&mut camera, [300.0, 0.0, 0.0], 330.0, 0.0, 0.0);
        state.request(CameraRequest::FinalMoveToSelection, &core, &mut camera);
        assert_eq!(state.path.as_ref().unwrap().waypoints[2], [300.0, 0.0]);
        state.selection_center = Some([300.0, 100.0]);
        state.request(CameraRequest::FinalMoveToSelection, &core, &mut camera);
        for _ in 0..12 {
            state.step(&core, &mut camera);
        }
        assert_eq!(camera.look_at(), [300.0, 100.0]);
        let rotate = CameraRequest::Rotate {
            rotations: 0.25,
            milliseconds: 330.0,
            ease_in: 0.0,
            ease_out: 0.0,
        };
        state.request(rotate, &core, &mut camera);
        state.selection_center = Some([0.0; 2]);
        state.request(CameraRequest::FinalMoveToSelection, &core, &mut camera);
        assert_eq!(camera.look_at(), [300.0, 100.0]);

        // Slave mode keeps its object and bone; a missing object or disabling ends it.
        let slave = |object| CameraRequest::Slave {
            object,
            bone: "CAMERA".into(),
        };
        state.request(slave(Some(7)), &core, &mut camera);
        assert_eq!(state.slave, Some((7, "CAMERA".into())));
        state.request(CameraRequest::Unslave, &core, &mut camera);
        assert_eq!(state.slave, None);
        state.request(slave(Some(7)), &core, &mut camera);
        state.request(slave(None), &core, &mut camera);
        assert_eq!(state.slave, None);

        camera.control.heights = [120.0, 310.0];
        let zoom = |camera: &crate::terrain::Camera| camera.script_default_zoom([0.0; 2]);
        let full = zoom(&camera);
        state.request(
            CameraRequest::Default { max_height: 0.5 },
            &core,
            &mut camera,
        );
        let half = zoom(&camera);
        state.request(
            CameraRequest::Default { max_height: 0.1 },
            &core,
            &mut camera,
        );
        let least = zoom(&camera);
        close((full - half) / (half - least), 155.0 / 35.0);
    }

    /// Source-derived setup's zero-ms move/look/final modifiers, reset's default
    /// orientation and FX, and reverse rotation's deliberately longer arc.
    #[test]
    fn setup_reset_and_reverse_rotation_keep_native_completion_rules() {
        let core = world();
        let mut camera = camera();
        let mut state = State::default();
        let setup_zoom = camera.script_default_zoom([100.0, 0.0]) * 0.5;
        state.request(
            CameraRequest::Setup {
                destination: [100.0, 0.0, 40.0],
                look_toward: [500.0, 0.0, 0.0],
                zoom: 0.5,
                pitch: 0.3,
            },
            &core,
            &mut camera,
        );
        // Reaching exactly totalTimeMilliseconds marks completion for the next update.
        assert_eq!(camera.look_at(), [0.0, 0.0]);
        state.step(&core, &mut camera);
        assert_eq!(camera.look_at(), [100.0, 0.0]);
        close(camera.angle(), -PI / 2.0);
        close(camera.fx_pitch(), 0.3);
        close(camera.zoom_ratio(), setup_zoom);
        let reset_zoom = camera.script_default_zoom([200.0, 100.0]);
        state.request(
            CameraRequest::Reset {
                destination: [200.0, 100.0, 60.0],
                milliseconds: 66.0,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            &core,
            &mut camera,
        );
        for _ in 0..3 {
            state.step(&core, &mut camera);
        }
        assert_eq!(camera.look_at(), [200.0, 100.0]);
        close(camera.angle(), 0.0);
        close(camera.fx_pitch(), 1.0);
        close(camera.zoom_ratio(), reset_zoom);
        state.request(
            CameraRequest::RotateToward {
                at: [300.0, 100.0, 0.0],
                milliseconds: 66.0,
                ease_in: 0.0,
                ease_out: 0.0,
                reverse: true,
            },
            &core,
            &mut camera,
        );
        state.step(&core, &mut camera);
        close(camera.angle(), 3.0 * PI / 4.0);
        state.step(&core, &mut camera);
        close(camera.angle(), 3.0 * PI / 2.0);
    }

    /// Source-derived rotateCameraTowardObject repeatedly eases from the current
    /// angle, tracks during hold, and keeps its last position after death/freeze.
    #[test]
    fn object_rotation_tracks_holds_and_keeps_the_last_position() {
        let mut core = world();
        let mut camera = camera();
        let mut state = State::default();
        state.request(
            CameraRequest::RotateTowardObject {
                object: 1,
                milliseconds: 99.0,
                hold: 66.0,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            &core,
            &mut camera,
        );
        state.step(&core, &mut camera);
        close(camera.angle(), -PI / 6.0);
        state.step(&core, &mut camera);
        close(camera.angle(), -7.0 * PI / 18.0);
        state.step(&core, &mut camera);
        close(camera.angle(), -PI / 2.0);
        core.set_position(1, [0.0, 100.0, 0.0]).unwrap();
        state.step(&core, &mut camera);
        close(camera.angle(), 0.0);
        core.destroy(1).unwrap();
        state.step(&core, &mut camera);
        close(camera.angle(), 0.0);
        assert!(!state.active());
        let core = world();
        state.request(
            CameraRequest::RotateTowardObject {
                object: 1,
                milliseconds: 66.0,
                hold: 0.0,
                ease_in: 0.0,
                ease_out: 0.0,
            },
            &core,
            &mut camera,
        );
        state.step(&core, &mut camera);
        state.request(CameraRequest::FreezeAngle, &core, &mut camera);
        state.step(&core, &mut camera);
        close(camera.angle(), -PI / 2.0); // Freezes target position, not interpolation.
    }

    /// Synthetic client integration: processing several logic ticks in one render
    /// retains request timing and does not advance again on a paused/same-tick draw.
    #[test]
    fn batched_ticks_preserve_request_order_and_same_tick_draws_hold() {
        use rgenerals_sim::scripts::{Action, Condition, Difficulty, List, Script};
        let mut core = world();
        let make = |name: &str, conditions, actions| Script {
            name: name.into(),
            active: true,
            one_shot: true,
            easy: true,
            normal: true,
            hard: true,
            subroutine: false,
            delay_seconds: 0,
            conditions: vec![conditions],
            actions,
            false_actions: vec![],
            frame_to_evaluate: 0,
        };
        core.enable_scripts(vec![List {
            player: 1,
            difficulty: Difficulty::Normal,
            groups: vec![],
            scripts: vec![
                make(
                    "start",
                    vec![Condition::True],
                    vec![
                        Action::SetTimer {
                            counter: "rotate".into(),
                            frames: 2,
                        },
                        Action::Camera {
                            request: CameraRequest::Zoom {
                                value: 2.0,
                                milliseconds: 330.0,
                                ease_in: 0.0,
                                ease_out: 0.0,
                            },
                        },
                        Action::Camera {
                            request: CameraRequest::Rotate {
                                rotations: 1.0,
                                milliseconds: 330.0,
                                ease_in: 0.0,
                                ease_out: 0.0,
                            },
                        },
                    ],
                ),
                make(
                    "replace",
                    vec![Condition::TimerExpired {
                        counter: "rotate".into(),
                    }],
                    vec![Action::Camera {
                        request: CameraRequest::Rotate {
                            rotations: -0.5,
                            milliseconds: 99.0,
                            ease_in: 0.0,
                            ease_out: 0.0,
                        },
                    }],
                ),
            ],
        }])
        .unwrap();
        let mut stepped_camera = camera();
        let mut stepped = State::default();
        for _ in 0..8 {
            core.step(|_| {});
            frame(&mut stepped, &core, &mut stepped_camera, None);
        }
        let mut batched_camera = camera();
        let mut batched = State::default();
        assert!(frame(&mut batched, &core, &mut batched_camera, None));
        close(batched_camera.angle(), stepped_camera.angle());
        close(batched_camera.zoom_ratio(), stepped_camera.zoom_ratio());
        let before = batched_camera.location();
        frame(&mut batched, &core, &mut batched_camera, None);
        assert_eq!(batched_camera.location(), before);
        assert_eq!(batched.handled, core.script_engine().unwrap().camera.len());
        // A loaded save neither replays the rotations nor moves the restored view.
        let mut loaded_camera = camera();
        let mut loaded = State::default();
        loaded.skip_to(&core);
        let angle = loaded_camera.angle();
        assert!(!frame(&mut loaded, &core, &mut loaded_camera, None));
        assert_eq!(loaded_camera.angle(), angle);
    }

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
        let mut path = Path::move_to([0.0; 3], 0.3, [300.0, 0.0, 0.0], 1000.0, 0.0, 0.0);
        let mut at = [0.0; 2];
        let mut angle = 0.3;
        let mut steps = 0;
        loop {
            steps += 1;
            let (moved, done) = path.advance(FRAME_MS, angle);
            if let Some(p) = moved {
                at = p.at;
                angle = p.angle;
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
        let mut path = Path::move_to([0.0; 3], 0.0, [100.0, 0.0, 0.0], 500.0, 0.0, 0.0);
        path.look_toward([100.0, 500.0], false);
        let mut angle = 0.0;
        loop {
            let (moved, done) = path.advance(FRAME_MS, angle);
            if let Some(p) = moved {
                angle = p.angle;
            }
            if done {
                break;
            }
        }
        assert!(angle.abs() < 1e-3, "{angle}");
        let mut path = Path::move_to([0.0; 3], 0.0, [100.0, 0.0, 0.0], 500.0, 0.0, 0.0);
        path.look_toward([600.0, 0.0], false);
        let (moved, _) = path.advance(1000.0, 0.0);
        assert!((moved.unwrap().angle + PI / 2.0).abs() < 1e-3);
    }
}
