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
        core: &rsage_sim::objects::World,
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
}
/// Client-only W3DView movement state. Zoom, pitch, then rotation OR path advance.
#[derive(Debug, Default)]
pub struct State {
    handled: usize,
    tick: u32,
    path: Option<Path>,
    rotation: Option<Rotation>,
    zoom: Option<Tween>,
    pitch: Option<Tween>,
}
impl State {
    fn active(&self) -> bool {
        self.path.is_some()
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
        if path.instant() {
            apply(&mut path, 1.0, camera);
        }
        self.path = Some(path);
        self.rotation = None;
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
        core: &rsage_sim::objects::World,
        camera: &mut crate::terrain::Camera,
    ) {
        match request {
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
                self.rotation = None;
            }
            CameraRequest::LookToward { at } | CameraRequest::FinalLookToward { at } => {
                if let Some(path) = &mut self.path {
                    let final_only = matches!(request, CameraRequest::FinalLookToward { .. });
                    path.look_toward([at[0], at[1]], final_only);
                    if !final_only && path.instant() {
                        apply(path, 1.0, camera);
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
        }
    }
    fn step(&mut self, core: &rsage_sim::objects::World, camera: &mut crate::terrain::Camera) {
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
                        norm(
                            camera.angle()
                                + norm(angle - camera.angle())
                                    * r.tween
                                        .ease
                                        .at(r.tween.frame as f32 / r.tween.frames as f32),
                        )
                    } else {
                        angle
                    };
                    camera.script_angle(value);
                }
            } else {
                camera.script_angle(if done { value } else { norm(value) });
            }
            if r.tween.frame >= r.tween.frames + r.hold {
                self.rotation = None;
            }
        } else if let Some(path) = &mut self.path
            && apply(path, FRAME_MS, camera)
        {
            self.path = None;
        }
    }
}
/// Consume requests at their logic tick, then advance 33 ms per logic frame. Paused
/// clients consume same-tick requests without advancing. This also handles batched ticks.
pub fn frame(
    state: &mut State,
    core: &rsage_sim::objects::World,
    camera: &mut crate::terrain::Camera,
) -> bool {
    let Some(engine) = core.script_engine() else {
        return false;
    };
    let now = core.tick();
    let first = if now > state.tick { state.tick } else { now };
    let mut scripted = state.active();
    for tick in first..=now {
        while let Some((at, request)) = engine.camera.get(state.handled) {
            if *at > tick {
                break;
            }
            state.request(*request, core, camera);
            state.handled += 1;
        }
        // World executes scripts before incrementing its tick.
        if tick < now {
            scripted |= state.active();
            state.step(core, camera);
        }
    }
    state.tick = now;
    scripted || state.active()
}
fn apply(path: &mut Path, ms: f32, camera: &mut crate::terrain::Camera) -> bool {
    let (moved, done) = path.advance(ms, camera.angle());
    if let Some(p) = moved {
        camera.script_pose(p.at, p.ground, p.angle);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> rsage_sim::objects::World {
        use rsage_sim::objects::{AimInputs, Scenario, Setup, ThingTemplate, World};
        use rsage_sim::players::{Kind, Player, Registry, Team};
        let scenario = Scenario {
            schema_version: 2,
            rules: rsage_sim::RULES.into(),
            content_fingerprint: "synthetic".into(),
            tick_limit: 100,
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
        World::new(
            &scenario,
            vec![ThingTemplate {
                name: "Rock".into(),
                ..Default::default()
            }]
            .into(),
            "synthetic",
        )
        .unwrap()
    }
    fn camera() -> crate::terrain::Camera {
        let mut camera = crate::terrain::Camera::looking_at([0.0, 20.0, 0.0], 0.0, 0.6, 300.0);
        camera.stock([37.5, 0.0, 232.0]);
        camera
    }
    fn close(actual: f32, expected: f32) {
        assert!((actual - expected).abs() < 1e-4, "{actual} != {expected}");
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
        use rsage_sim::triggers::Waypoint;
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
        use rsage_sim::scripts::{Action, Condition, Difficulty, List, Script};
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
            frame(&mut stepped, &core, &mut stepped_camera);
        }
        let mut batched_camera = camera();
        let mut batched = State::default();
        assert!(frame(&mut batched, &core, &mut batched_camera));
        close(batched_camera.angle(), stepped_camera.angle());
        close(batched_camera.zoom_ratio(), stepped_camera.zoom_ratio());
        let before = batched_camera.location();
        frame(&mut batched, &core, &mut batched_camera);
        assert_eq!(batched_camera.location(), before);
        assert_eq!(batched.handled, core.script_engine().unwrap().camera.len());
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
