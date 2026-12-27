//! `W3DView`'s tactical camera. It looks at `m_pos` on the map's fixed ground level
//! (`initHeightForMap`) from `m_cameraOffset` (GameData CameraPitch, CameraYaw and
//! CameraHeight above that level) scaled by `m_zoom`, turned by `m_angle`. The player
//! picks a height above the ground (`setHeightAboveGround`, between Min and
//! MaxCameraHeight); `update` eases the zoom toward it over the terrain under the
//! camera by CameraAdjustSpeed each client frame, and while scrolling only when
//! scrolling slowly or too low. The look-at point stays far enough inside the map that
//! the view's lower edge never shows past it (`calcCameraConstraints`).
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use crate::render::{HEIGHT, WIDTH};
use rgenerals_assets::map::{HEIGHT_SCALE, HeightMap, XY_SCALE};
use rgenerals_scenario::templates::CameraControl;
use std::f32::consts::PI;
use std::sync::Arc;

/// `initHeightForMap`'s MAX_GROUND_LEVEL.
const MAX_GROUND_LEVEL: f32 = 120.0;
/// `getHeightAroundPos`' TERRAIN_SAMPLE_SIZE.
const TERRAIN_SAMPLE_SIZE: f32 = 40.0;
/// `scrollBy`'s SCROLL_RESOLUTION.
const SCROLL_RESOLUTION: f32 = 250.0;
/// `View::init`'s m_minZoom and m_maxZoom, which `setZoom` keeps to.
const ZOOM_RANGE: [f32; 2] = [0.2, 1.3];
/// `View::zoomIn`/`zoomOut`: ten units of height above the ground a step.
const ZOOM_STEP: f32 = 10.0;

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn normalized(a: [f32; 3]) -> [f32; 3] {
    let len = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    [a[0] / len, a[1] / len, a[2] / len]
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

/// `maxf(lo)` then `minf(hi)` (the high side wins when they cross).
fn clamp_to(v: f32, [lo, hi]: [[f32; 2]; 2], k: usize) -> f32 {
    v.max(lo[k]).min(hi[k])
}

/// A camera bookmark (`ViewLocation`): look-at point, yaw, elevation and zoom.
pub type Location = ([f32; 3], f32, f32, f32);

#[derive(Clone, Debug)]
pub struct Camera {
    pub shake_intensity: f32,
    pub shake_direction: [f32; 2],
    shake_offset: [f32; 2],
    /// `m_pos` in view space: game x, the ground level, game y.
    target: [f32; 3],
    yaw: f32,
    elevation: f32,
    span: f32,
    /// A stock W3DView camera, drawn between its own clip planes (`w3d_planes`).
    stock: bool,
    /// The keypad's rotate left/right and zoom in/out keys (InGameUI).
    keys: [bool; 4],
    /// The window size in pixels.
    pub screen: [f32; 2],
    /// The tactical view's share of the display height: `ShowControlBar` and
    /// `setDefaultControlBarConfig` set 0.8, and hiding or lowering the control bar
    /// the whole height (`W3DView::setHeight`). The view keeps the top of the display.
    pub view_height: f32,
    /// The C3 camera shakers' pitch, yaw and roll (`m_shakerAngles`), applied to
    /// the camera transform after `Look_At`.
    pub shaker_angles: [f32; 3],
    /// `m_zoomLimited`: `setHeightAboveGround` keeps to Min and MaxCameraHeight;
    /// `enableLetterBox` lifts the limit while letterboxed.
    pub zoom_limited: bool,
    /// The yaw at W3DView angle 0 (the stock camera's).
    base_yaw: f32,
    /// `m_zoom`, the chosen `m_heightAboveGround`, `m_cameraOffset.z` (the ground level
    /// plus CameraHeight) and CameraHeight.
    zoom: f32,
    fx_pitch: f32,
    /// `m_cameraConstraint` while valid (`m_cameraConstraintValid`), with the window
    /// size it was built for: rebuilt only when a zoom or the ground level is set, so
    /// easing, rotation and pitch keep it and script moves widen it until then.
    constraint: Option<([f32; 2], [[f32; 2]; 2])>,
    height: f32,
    offset_z: f32,
    camera_height: f32,
    pub control: CameraControl,
    /// CAMERA_ENABLE_SLAVE_MODE's bone transform in game space (`m_isCameraSlaved`),
    /// which replaces the built camera transform.
    slave: Option<[[f32; 4]; 3]>,
    /// `m_maxHeightAboveGround` once `setDefaultView` scaled it (else MaxCameraHeight).
    max_height: Option<f32>,
    /// `InGameUI::isScrolling` and the last scroll's length (`m_scrollAmount`).
    pub scrolling: bool,
    pub scroll_amount: f32,
    /// TerrainLogic's ground heights and extent.
    terrain: Option<Arc<rgenerals_sim::terrain::Terrain>>,
}
impl Camera {
    /// The ground point the camera looks at (the audio microphone's ground end).
    pub fn target(&self) -> [f32; 3] {
        self.target
    }
    /// The camera position, in view space like the target.
    pub fn eye(&self) -> [f32; 3] {
        let v = self.vectors()[0];
        [v[0], v[1], v[2]]
    }
    pub fn new(map: &HeightMap) -> Self {
        let span = map.width.max(map.height) as f32 * XY_SCALE;
        let min = *map.samples.iter().min().unwrap() as f32 * HEIGHT_SCALE;
        let max = *map.samples.iter().max().unwrap() as f32 * HEIGHT_SCALE;
        let ground = (min + max) / 2.0;
        let mut camera = Self::looking_at(
            [
                ((map.width - 1) as f32 / 2.0 - map.border as f32) * XY_SCALE,
                ground,
                ((map.height - 1) as f32 / 2.0 - map.border as f32) * XY_SCALE,
            ],
            0.8,
            0.85,
            span * 1.25,
        );
        camera.span = span;
        camera
    }
    /// A camera at zoom 1 `distance` from `target`.
    pub fn looking_at(target: [f32; 3], yaw: f32, elevation: f32, distance: f32) -> Self {
        let camera_height = distance * elevation.sin();
        Self {
            shake_intensity: 0.0,
            shake_direction: [0.0; 2],
            shake_offset: [0.0; 2],
            target,
            yaw,
            elevation,
            span: distance.max(1000.0),
            stock: false,
            keys: [false; 4],
            screen: [WIDTH, HEIGHT],
            view_height: 1.0,
            zoom_limited: true,
            shaker_angles: [0.0; 3],
            base_yaw: yaw,
            zoom: 1.0,
            fx_pitch: 1.0,
            constraint: None,
            height: camera_height,
            offset_z: target[1] + camera_height,
            camera_height,
            control: CameraControl::default(),
            max_height: None,
            slave: None,
            scrolling: false,
            scroll_amount: 0.0,
            terrain: None,
        }
    }
    pub fn terrain_arc(&self) -> Option<Arc<rgenerals_sim::terrain::Terrain>> {
        self.terrain.clone()
    }
    /// The terrain whose heights the camera follows and whose extent bounds it.
    pub fn set_terrain(&mut self, terrain: Option<Arc<rgenerals_sim::terrain::Terrain>>) {
        self.terrain = terrain;
        self.constraint = None;
    }
    /// The eye's distance from the look-at point: `m_cameraOffset * m_zoom` scaled by
    /// `buildCameraTransform`'s `1 - groundLevel / sourcePos.z`.
    fn distance(&self) -> f32 {
        let sin = self.elevation.sin().max(1e-3);
        ((self.zoom * self.offset_z - self.target[1]) / sin).max(1.0)
    }
    /// TerrainLogic::getGroundHeight.
    pub(crate) fn ground_height(&self, x: f32, y: f32) -> f32 {
        self.terrain
            .as_ref()
            .and_then(|t| t.sample(x, y).ok())
            .map_or(self.target[1], |s| s.height)
    }
    /// `getHeightAroundPos`: the highest of the point and four around it.
    fn height_around(&self, x: f32, y: f32) -> f32 {
        let s = TERRAIN_SAMPLE_SIZE;
        [[0.0, 0.0], [s, -s], [-s, -s], [s, s], [-s, s]]
            .iter()
            .map(|[dx, dy]| self.ground_height(x + dx, y + dy))
            .fold(f32::MIN, f32::max)
    }
    /// InGameUI's BEGIN/END_CAMERA_ROTATE_LEFT, _RIGHT, _ZOOM_IN and _ZOOM_OUT.
    pub fn key(&mut self, index: usize, down: bool) {
        self.keys[index] = down;
    }
    pub fn clear_keys(&mut self) {
        self.keys = [false; 4];
    }
    /// `W3DView::update`'s shake decay, then InGameUI::update's keyboard rotation and
    /// zoom for the `frames` client frames that passed.
    pub fn advance(&mut self, seconds: f32, frames: f32) {
        let _ = seconds;
        if self.shake_intensity > 0.01 {
            self.shake_offset = self.shake_direction.map(|x| x * self.shake_intensity);
            self.shake_intensity *= 0.75;
            self.shake_direction = self.shake_direction.map(|x| -x);
        } else {
            self.shake_intensity = 0.0;
            self.shake_offset = [0.0; 2];
        }
        let [left, right, zoom_in, zoom_out] = self.keys;
        let rotate = self.control.rotate_speed * frames;
        if left && !right {
            self.set_angle(self.angle() - rotate);
        }
        if right && !left {
            self.set_angle(self.angle() + rotate);
        }
        if zoom_in && !zoom_out {
            self.set_height_above_ground(self.height - ZOOM_STEP * frames);
        }
        if zoom_out && !zoom_in {
            self.set_height_above_ground(self.height + ZOOM_STEP * frames);
        }
    }
    /// `W3DView::update`'s height keeping over `frames` client frames: the zoom eases
    /// toward the chosen height above the terrain under the camera; while scrolling
    /// only when the scroll is slow or the camera too low (or too high with
    /// EnforceMaxCameraHeight). A scripted move keeps its height instead.
    pub fn settle(&mut self, frames: f32, scripted: bool) {
        if frames <= 0.0 {
            return;
        }
        let [x, y] = self.look_at();
        let under = self.height_around(x, y);
        let current = self.offset_z * self.zoom - under;
        if scripted {
            self.height = current;
        }
        let desired = (under + self.height) / self.offset_z;
        let speed = 1.0 - (1.0 - self.control.adjust_speed.clamp(0.0, 1.0f32)).powf(frames);
        let (min, max) = (self.control.heights[0], self.max_height());
        let adjust = !scripted
            && (!self.scrolling
                || self.scroll_amount < self.control.scroll_cutoff
                || current < min
                || (self.control.enforce_max && current > max));
        let step = (desired - self.zoom) * speed;
        if adjust && step.abs() >= 0.0001 {
            self.zoom += step;
            self.constrain();
        }
    }
    /// `View::xfer`'s saved state: the angle and the look-at point.
    pub fn view_state(&self) -> [f32; 3] {
        [self.angle(), self.target[0], self.target[2]]
    }
    /// `View::xfer`'s load: setAngle, then lookAt of the saved point.
    pub fn restore_view(&mut self, [angle, x, y]: [f32; 3]) {
        self.set_angle(angle);
        self.set_look_at([x, y]);
        self.constrain();
    }
    /// `View::getLocation`: the look-at point, angle, pitch and zoom (a bookmark).
    pub fn location(&self) -> Location {
        (self.target, self.yaw, self.elevation, self.zoom)
    }
    /// `View::setLocation`: the zoom within `setZoom`'s range.
    pub fn set_location(&mut self, (target, yaw, elevation, zoom): Location) {
        (self.target, self.yaw, self.elevation) = (target, yaw, elevation);
        self.zoom = zoom.clamp(ZOOM_RANGE[0], ZOOM_RANGE[1]);
        self.constraint = None;
        self.constrain();
    }
    /// `View::getAngle`: the rotation from the stock camera direction.
    pub fn angle(&self) -> f32 {
        self.yaw - self.base_yaw
    }
    /// `W3DView::setAngle`, normalized to +-PI.
    pub fn set_angle(&mut self, angle: f32) {
        self.yaw = self.base_yaw + norm(angle);
        self.constrain();
    }
    /// The ground point looked at, in game x and y.
    pub fn look_at(&self) -> [f32; 2] {
        [self.target[0], self.target[2]]
    }
    pub fn set_look_at(&mut self, [x, y]: [f32; 2]) {
        self.target[0] = x;
        self.target[2] = y;
        self.constrain();
    }
    /// `View::getZoom`.
    pub fn zoom_ratio(&self) -> f32 {
        self.zoom
    }
    /// Script movements write W3DView's fields directly, bypassing player zoom limits
    /// and expanding the camera constraint to include their positions ("assuming that
    /// the scripter knows what he is doing") until it is next rebuilt.
    pub(crate) fn script_pose(&mut self, at: [f32; 2], ground: f32, angle: f32) {
        self.target = [at[0], ground, at[1]];
        self.script_angle(angle);
        self.valid_constraint();
        if let Some((_, bounds)) = &mut self.constraint {
            for k in 0..2 {
                bounds[0][k] = bounds[0][k].min(at[k]);
                bounds[1][k] = bounds[1][k].max(at[k]);
            }
        }
    }
    pub(crate) fn script_angle(&mut self, angle: f32) {
        self.yaw = self.base_yaw + angle;
    }
    /// Camera locks write View::m_pos directly and use the object's Z as
    /// m_groundLevel. They neither constrain nor expand the script bounds.
    pub(crate) fn lock_position(&mut self, [x, y, z]: [f32; 3]) {
        self.target = [x, z, y];
    }
    pub(crate) fn script_zoom(&mut self, zoom: f32) {
        self.zoom = zoom;
    }
    pub(crate) fn script_pitch(&mut self, pitch: f32) {
        self.fx_pitch = pitch;
    }
    pub(crate) fn fx_pitch(&self) -> f32 {
        self.fx_pitch
    }
    /// `cameraModFinalZoom` and `resetCamera` use MaxCameraHeight at the destination.
    pub(crate) fn script_default_zoom(&self, at: [f32; 2]) -> f32 {
        (self.height_around(at[0], at[1]) + self.max_height()) / self.offset_z
    }
    /// W3DView's slave mode: the bone's transform is "slammed into the camera" and
    /// its translation becomes the view's position; None stops it.
    pub(crate) fn set_slave(&mut self, transform: Option<[[f32; 4]; 3]>) {
        if let Some(m) = transform {
            self.target = [m[0][3], m[2][3], m[1][3]];
        }
        self.slave = transform;
    }
    /// `m_maxHeightAboveGround`.
    fn max_height(&self) -> f32 {
        self.max_height.unwrap_or(self.control.heights[1])
    }
    /// `W3DView::setDefaultView`: MaxCameraHeight times `scale`, at least the minimum.
    pub(crate) fn set_default_view(&mut self, scale: f32) {
        let [min, max] = self.control.heights;
        let max = max * scale;
        self.max_height = Some(if min > max { min } else { max });
    }
    /// `W3DView::setHeightAboveGround` within Min and MaxCameraHeight (`m_zoomLimited`).
    pub fn set_height_above_ground(&mut self, height: f32) {
        let (min, max) = (self.control.heights[0], self.max_height());
        self.height = if self.zoom_limited {
            height.clamp(min, max.max(min))
        } else {
            height
        };
        self.constraint = None;
        self.constrain();
    }
    /// The tactical view's height in window pixels (`(Int)(getHeight() * 0.80f)`).
    pub fn view_pixels(&self) -> f32 {
        if self.view_height < 1.0 {
            (self.screen[1] * self.view_height).trunc().max(1.0)
        } else {
            self.screen[1]
        }
    }
    /// The tactical view's height in logical canvas rows.
    pub fn view_rows(&self) -> f32 {
        self.view_pixels() * HEIGHT / self.screen[1]
    }
    /// `View::zoomIn` (positive steps) and `zoomOut`.
    pub fn zoom_steps(&mut self, steps: i32) {
        self.set_height_above_ground(self.height - ZOOM_STEP * steps as f32);
    }
    /// `W3DView::init`'s camera offset from GameData `CameraPitch`, `CameraYaw` (degrees)
    /// and `CameraHeight` at angle 0: behind the target toward -y, looking toward +y.
    pub fn stock(&mut self, [pitch, yaw, height]: [f32; 3]) {
        let z = height;
        let y = -(z / pitch.to_radians().tan());
        let x = -(y * yaw.to_radians().tan());
        if !(z > 0.0 && y.is_finite() && x.is_finite()) {
            return;
        }
        self.yaw = y.atan2(x);
        self.base_yaw = self.yaw;
        self.elevation = z.atan2(x.hypot(y));
        self.camera_height = height;
        self.offset_z = self.target[1] + height;
        self.zoom = 1.0;
        self.fx_pitch = 1.0;
        self.height = height;
        self.constraint = None;
        self.stock = true;
    }
    /// W3DView::setCameraTransform's clip planes: MAP_XY_FACTOR and 1200, the far one
    /// ten times as deep while pitched or zoomed out.
    fn w3d_planes(&self) -> (f32, f32) {
        let deep = self.fx_pitch < 0.95 || self.zoom_ratio() > 1.05;
        (10.0, if deep { 12_000.0 } else { 1200.0 })
    }
    /// `initHeightForMap`: the ground level under the look-at point (at most 120) that
    /// the camera looks at for the whole game, and the offset above it.
    pub fn init_height_for_map(&mut self) {
        let [x, y] = self.look_at();
        self.target[1] = self.ground_height(x, y).min(MAX_GROUND_LEVEL);
        self.offset_z = self.target[1] + self.camera_height;
        self.constraint = None;
        self.constrain();
    }
    /// `setAngleAndPitchToDefault`.
    pub fn angle_to_default(&mut self) {
        self.set_angle(0.0);
    }
    /// `setZoomToDefault`: MaxCameraHeight above the highest terrain around.
    pub fn zoom_to_default(&mut self) {
        let [x, y] = self.look_at();
        let max = self.max_height();
        self.zoom = (self.height_around(x, y) + max) / self.offset_z;
        self.height = max;
        self.constraint = None;
        self.constrain();
    }
    /// `W3DView::scrollBy` of a client frame's offset in logical canvas pixels, moved
    /// `frames` of it: the offset times SCROLL_RESOLUTION, from the screen's corner,
    /// carried onto the view plane one unit before the eye (`Device_To_World_Space`),
    /// moves the look-at point by that plane's ground-plane part. The resolution is
    /// the 800x600 canvas the game's windows lay out on, so the speed does not fall
    /// with the window's size or shape; `m_scrollAmount` keeps the whole frame's offset.
    pub fn scroll_by(&mut self, delta: [f32; 2], frames: f32) {
        self.scroll_amount = delta[0].hypot(delta[1]);
        if delta == [0.0; 2] {
            return;
        }
        let delta = delta.map(|v| v * frames);
        // The view's height on that canvas scaled to the window's shape, so a wide
        // window's shorter view plane moves as far a pixel as 800x600's.
        let (width, height) = (WIDTH, self.view_pixels() * WIDTH / self.screen[0]);
        // `getWidth()/getHeight()` divides the views' integer sizes: 800/480 and
        // 800/600 are both 1.
        let aspect = 1.0;
        let [_, right, up, _, projection] = self.vectors();
        // The view plane spans 2 / focal at unit distance; device y runs down.
        let dx = delta[0] * SCROLL_RESOLUTION / width * 2.0 / projection[0];
        let dy = -delta[1] * SCROLL_RESOLUTION * aspect / height * 2.0 / projection[1];
        self.target[0] += right[0] * dx + up[0] * dy;
        self.target[2] += right[2] * dx + up[2] * dy;
        self.constrain();
    }
    /// `calcCameraConstraints`: the look-at point keeps the ground distance between
    /// the screen's center and 95% down (on the ground level plane) inside the map's
    /// extent, as (low, high) corners.
    fn calc_constraints(&self) -> Option<[[f32; 2]; 2]> {
        let extent = self.terrain.as_ref()?.info().extent;
        let ground = self.target[1];
        let at = |cursor: [f32; 2]| {
            let (eye, dir) = self.ray(cursor);
            let t = (ground - eye[1]) / dir[1];
            (dir[1] < 0.0).then(|| [eye[0] + dir[0] * t, eye[2] + dir[2] * t])
        };
        let center = at([WIDTH * 0.5, self.view_rows() * 0.5])?;
        let bottom = at([WIDTH * 0.5, self.view_rows() * 0.95])?;
        let offset = (center[0] - bottom[0]).hypot(center[1] - bottom[1]);
        Some([
            [extent.lo[0] + offset, extent.lo[1] + offset],
            [extent.hi[0] - offset, extent.hi[1] - offset],
        ])
    }
    /// `setCameraTransform`: the constraint, rebuilt from the current pose when
    /// invalid (or the window changed size).
    fn valid_constraint(&mut self) {
        if self
            .constraint
            .is_some_and(|(screen, _)| screen != self.screen)
        {
            self.constraint = None;
        }
        if self.constraint.is_none() {
            // Built without the old constraint's clamp of the drawn position.
            self.constraint = self.calc_constraints().map(|c| (self.screen, c));
        }
    }
    /// `setCameraTransform`'s clamp of the look-at point to the constraint.
    fn constrain(&mut self) {
        self.valid_constraint();
        if let Some((_, bounds)) = self.constraint {
            self.target[0] = clamp_to(self.target[0], bounds, 0);
            self.target[2] = clamp_to(self.target[2], bounds, 1);
        }
    }
    /// terrain.wgsl's projection of a view-space point to logical canvas pixels.
    pub fn project(&self, point: [f32; 3]) -> Option<[f32; 2]> {
        let [eye, right, up, forward, projection] = self.vectors();
        let delta = sub(point, [eye[0], eye[1], eye[2]]);
        let dot = |a: [f32; 4]| delta[0] * a[0] + delta[1] * a[1] + delta[2] * a[2];
        let z = dot(forward);
        if z <= projection[2] {
            return None;
        }
        let (x, y) = (dot(right) * projection[0] / z, dot(up) * projection[1] / z);
        Some([(x + 1.0) * 0.5 * WIDTH, (1.0 - y) * 0.5 * self.view_rows()])
    }
    /// Whether a view-space sphere reaches inside the view frustum.
    pub fn sees(&self, center: [f32; 3], radius: f32) -> bool {
        let [eye, right, up, forward, projection] = self.vectors();
        let delta = sub(center, [eye[0], eye[1], eye[2]]);
        let dot = |a: [f32; 4]| delta[0] * a[0] + delta[1] * a[1] + delta[2] * a[2];
        let z = dot(forward);
        if z + radius < projection[2] || z - radius > projection[3] {
            return false;
        }
        // Each side plane's distance: (focal * lateral - z) / |(focal, -1)|.
        let outside = |lateral: f32, focal: f32| {
            (focal * lateral.abs() - z) / (focal * focal + 1.0).sqrt() > radius
        };
        !outside(dot(right), projection[0]) && !outside(dot(up), projection[1])
    }
    /// `BaseHeightMapRenderObjClass::getMaximumVisibleBox`: the view-space box around
    /// the frustum's corners, each side edge clipped where it crosses the ground plane
    /// at `floor` (the terrain's lowest height), as (low, high) corners.
    pub fn visible_box(&self, floor: f32) -> [[f32; 3]; 2] {
        let [eye, right, up, forward, projection] = self.vectors();
        let corner = |d: f32, sx: f32, sy: f32| -> [f32; 3] {
            std::array::from_fn(|i| {
                eye[i]
                    + forward[i] * d
                    + right[i] * sx * d / projection[0]
                    + up[i] * sy * d / projection[1]
            })
        };
        let (near_z, far_z) = self.w3d_planes();
        let mut out = [[f32::MAX; 3], [f32::MIN; 3]];
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let near = corner(near_z, sx, sy);
            let mut far = corner(far_z, sx, sy);
            let (a, b) = (near[1] - floor, far[1] - floor);
            if a * b < 0.0 {
                let t = a / (a - b);
                far = std::array::from_fn(|i| near[i] + (far[i] - near[i]) * t);
            }
            for p in [near, far] {
                for i in 0..3 {
                    out[0][i] = out[0][i].min(p[i]);
                    out[1][i] = out[1][i].max(p[i]);
                }
            }
        }
        out
    }
    /// The view-space ray (eye, direction) through a logical canvas pixel.
    pub fn ray(&self, cursor: [f32; 2]) -> ([f32; 3], [f32; 3]) {
        let [eye, right, up, forward, projection] = self.vectors();
        let x = cursor[0] / WIDTH * 2.0 - 1.0;
        let y = 1.0 - cursor[1] / self.view_rows() * 2.0;
        let direction = std::array::from_fn(|i| {
            forward[i] + right[i] * x / projection[0] + up[i] * y / projection[1]
        });
        ([eye[0], eye[1], eye[2]], direction)
    }
    /// The camera vectors followed by the scene lights (`lights`).
    pub fn uniform(&self, lights: &crate::terrain::Lights) -> [[f32; 4]; 19] {
        let mut out = [[0.0; 4]; 19];
        out[..5].copy_from_slice(&self.vectors());
        out[5..].copy_from_slice(lights);
        out
    }
    /// The eye, right and up vectors in view space (particle billboards).
    pub fn basis(&self) -> [[f32; 3]; 3] {
        let v = self.vectors();
        [0, 1, 2].map(|i| [v[i][0], v[i][1], v[i][2]])
    }
    pub fn vectors(&self) -> [[f32; 4]; 5] {
        let mut target = [
            self.target[0] + self.shake_offset[0],
            self.target[1],
            self.target[2] + self.shake_offset[1],
        ];
        // buildCameraTransform clamps the shaken (or locked) position to the valid
        // constraint, so a shake at the map's edge only pushes inward.
        if let Some((_, bounds)) = self.constraint.filter(|(s, _)| *s == self.screen) {
            target[0] = clamp_to(target[0], bounds, 0);
            target[2] = clamp_to(target[2], bounds, 1);
        }
        let distance = self.distance();
        let mut eye = [
            target[0] + distance * self.yaw.cos() * self.elevation.cos(),
            target[1] + distance * self.elevation.sin(),
            target[2] + distance * self.yaw.sin() * self.elevation.cos(),
        ];
        // W3DView::buildCameraTransform's non-real-zoom FX pitch.
        if self.fx_pitch <= 1.0 {
            target[1] = eye[1] - (eye[1] - target[1]) * self.fx_pitch;
        } else {
            eye[0] = target[0] + (eye[0] - target[0]) / self.fx_pitch;
            eye[2] = target[2] + (eye[2] - target[2]) / self.fx_pitch;
        }
        let mut forward = normalized(sub(target, eye));
        // View space is game (x, z, y), a left-handed frame: this keeps game +x on the
        // right when looking toward +y, as in the game and on the radar.
        let mut right = normalized(cross([0.0, 1.0, 0.0], forward));
        let mut up = cross(forward, right);
        if self.shaker_angles != [0.0; 3] {
            // Rotate_X, Rotate_Y then Rotate_Z in camera space (right, up, back).
            let [a, b, c] = self.shaker_angles;
            let (sa, ca, sb, cb, sc, cc) = (a.sin(), a.cos(), b.sin(), b.cos(), c.sin(), c.cos());
            let rx = [[1.0, 0.0, 0.0], [0.0, ca, -sa], [0.0, sa, ca]];
            let ry = [[cb, 0.0, sb], [0.0, 1.0, 0.0], [-sb, 0.0, cb]];
            let rz = [[cc, -sc, 0.0], [sc, cc, 0.0], [0.0, 0.0, 1.0]];
            let mul = |m: [[f32; 3]; 3], n: [[f32; 3]; 3]| -> [[f32; 3]; 3] {
                std::array::from_fn(|i| {
                    std::array::from_fn(|j| (0..3).map(|k| m[i][k] * n[k][j]).sum())
                })
            };
            let r = mul(mul(rx, ry), rz);
            let back = forward.map(|v| -v);
            let column = |j: usize| -> [f32; 3] {
                std::array::from_fn(|i| right[i] * r[0][j] + up[i] * r[1][j] + back[i] * r[2][j])
            };
            let (new_right, new_up, new_back) = (column(0), column(1), column(2));
            right = new_right;
            up = new_up;
            forward = new_back.map(|v| -v);
        }
        // A slaved camera's W3D transform: x right, y up and z back, in game space.
        if let Some(m) = self.slave {
            let column = |j: usize| [m[0][j], m[2][j], m[1][j]];
            eye = column(3);
            right = column(0);
            up = column(1);
            forward = column(2).map(|v| -v);
        }
        let v = |a: [f32; 3]| [a[0], a[1], a[2], 0.0];
        // W3DView's 50-degree horizontal field of view; the vertical follows the
        // tactical view's aspect (`setHeight`'s Set_Aspect_Ratio).
        let focal = 1.0 / 25f32.to_radians().tan();
        let (near, far) = if self.stock {
            self.w3d_planes()
        } else {
            ((distance * 0.001).min(self.span * 0.001), self.span * 20.0)
        };
        [
            v(eye),
            v(right),
            v(up),
            v(forward),
            [
                focal,
                focal * self.screen[0] / self.view_pixels(),
                near,
                far,
            ],
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived W3DView slave mode: the bone's W3D transform (looking down its
    /// -z) replaces the camera, its translation becomes the view position, and
    /// clearing it restores the built camera.
    #[test]
    fn slaved_camera_uses_the_bone_transform() {
        let mut camera = Camera::looking_at([500.0, 20.0, 500.0], 0.0, 0.6, 300.0);
        let built = camera.vectors();
        let bone = [
            [1.0, 0.0, 0.0, 100.0],
            [0.0, 1.0, 0.0, 200.0],
            [0.0, 0.0, 1.0, 300.0],
        ];
        camera.set_slave(Some(bone));
        assert_eq!(camera.eye(), [100.0, 300.0, 200.0]);
        assert_eq!(camera.look_at(), [100.0, 200.0]);
        let [x, y] = camera.project([100.0, 0.0, 200.0]).unwrap();
        assert!((x - WIDTH / 2.0).abs() < 1e-3);
        assert!((y - camera.view_rows() / 2.0).abs() < 1e-3);
        // Game +y is up on the screen, +x to the right.
        let up = camera.project([100.0, 0.0, 250.0]).unwrap();
        let right = camera.project([150.0, 0.0, 200.0]).unwrap();
        assert!(up[1] < y && right[0] > x);
        camera.set_slave(None);
        let forward = camera.vectors()[3];
        assert!((0..3).all(|k| (forward[k] - built[3][k]).abs() < 1e-5));
    }

    /// Source-derived W3DView::buildCameraTransform: ground interpolation keeps the
    /// map's camera offset fixed, FX pitch raises the look direction or shortens its
    /// horizontal offset, and scripts can expand camera constraints beyond terrain
    /// until a zoom rebuilds them.
    #[test]
    fn scripted_ground_pitch_and_bounds_use_the_native_transform() {
        let mut camera = Camera::looking_at([500.0, 20.0, 500.0], 0.0, 0.6, 300.0);
        camera.stock([37.5, 0.0, 232.0]);
        camera.set_terrain(Some(Arc::new(
            rgenerals_sim::terrain::Terrain::new(
                101,
                101,
                0,
                vec![32; 101 * 101],
                vec![0; 13 * 101],
                vec![],
                0,
            )
            .unwrap(),
        )));
        let eye_height = camera.eye()[1];
        camera.script_pose([-200.0, 1300.0], 60.0, 0.0);
        assert!((camera.eye()[1] - eye_height).abs() < 1e-4);
        camera.set_angle(0.5);
        assert_eq!(camera.look_at(), [-200.0, 1300.0]);
        let normal = camera.vectors();
        camera.script_pitch(0.0);
        let horizontal = camera.vectors();
        assert_eq!(horizontal[0], normal[0]);
        assert!(horizontal[3][1].abs() < 1e-5);
        camera.script_pitch(2.0);
        let steep = camera.vectors();
        assert_eq!(steep[0][1], normal[0][1]);
        for k in [0, 2] {
            assert!(
                (steep[0][k] - camera.target[k] - (normal[0][k] - camera.target[k]) / 2.0).abs()
                    < 1e-4
            );
        }
        camera.script_zoom(4.0);
        assert_eq!(camera.zoom_ratio(), 4.0);
        // zoomCameraOneFrame keeps the widened constraint; the player's next zoom
        // (setHeightAboveGround) rebuilds it and pulls the view back toward the map
        // (this terrain's extent is empty, so onto its crossed high corner).
        camera.script_pitch(1.0);
        camera.script_zoom(1.0);
        camera.set_angle(0.0);
        assert_eq!(camera.look_at(), [-200.0, 1300.0]);
        camera.set_height_above_ground(300.0);
        let [x, y] = camera.look_at();
        assert!(x > -200.0 && y < 1300.0 && x == y, "{x} {y}");
    }

    /// Source-derived View::xfer: a save keeps the angle and look-at point, and
    /// loading turns and looks there again.
    #[test]
    fn saved_view_restores_the_angle_and_look_at() {
        let mut camera = Camera::looking_at([500.0, 20.0, 500.0], 0.0, 0.6, 300.0);
        camera.stock([37.5, 0.0, 232.0]);
        camera.set_angle(0.7);
        camera.set_look_at([320.0, 410.0]);
        let saved = camera.view_state();
        let mut loaded = Camera::looking_at([500.0, 20.0, 500.0], 0.0, 0.6, 300.0);
        loaded.stock([37.5, 0.0, 232.0]);
        loaded.restore_view(saved);
        assert!((loaded.angle() - 0.7).abs() < 1e-6);
        assert_eq!(loaded.look_at(), [320.0, 410.0]);
    }

    /// Synthetic: the particle cull box holds the look-at point, stops at the ground
    /// plane below and reaches no deeper than W3DView's 1200 far plane.
    #[test]
    fn visible_box_clips_the_frustum_at_the_lowest_ground() {
        let camera = Camera::looking_at([500.0, 20.0, 500.0], 0.8, 0.65, 300.0);
        let [lo, hi] = camera.visible_box(20.0);
        for i in 0..3 {
            assert!(lo[i] <= camera.target[i] && camera.target[i] <= hi[i]);
        }
        assert!((lo[1] - 20.0).abs() < 1e-3, "{lo:?}");
        let eye = camera.eye();
        assert!((0..3).all(|i| hi[i] - lo[i] <= 2.0 * 1200.0 + (eye[i] - lo[i]).abs()));
    }

    /// Source-derived W3DView::setCameraTransform: a stock camera draws from
    /// MAP_XY_FACTOR to 1200 ahead, ten times as far while zoomed out or pitched.
    #[test]
    fn stock_camera_draws_between_the_w3d_clip_planes() {
        let mut camera = Camera::looking_at([500.0, 20.0, 500.0], 0.8, 0.65, 300.0);
        camera.stock([37.5, 0.0, 232.0]);
        let [eye, _, _, forward, projection] = camera.vectors();
        assert_eq!([projection[2], projection[3]], [10.0, 1200.0]);
        let ahead = |d: f32| std::array::from_fn(|i| eye[i] + forward[i] * d);
        assert!(!camera.sees(ahead(5.0), 1.0) && camera.sees(ahead(15.0), 1.0));
        assert!(!camera.sees(ahead(1300.0), 10.0));
        camera.zoom = 1.2;
        assert_eq!(camera.vectors()[4][3], 12_000.0);
        camera.zoom = 1.0;
        camera.fx_pitch = 0.9;
        assert_eq!(camera.vectors()[4][3], 12_000.0);
    }

    #[test]
    fn camera_sees_only_inside_its_frustum() {
        let camera = Camera::looking_at([0.0; 3], 0.8, 0.65, 150.0);
        let [eye, right, _, forward, _] = camera.vectors();
        let along = |d: f32, side: f32| {
            std::array::from_fn(|i| camera.target[i] + forward[i] * d + right[i] * side)
        };
        assert!(camera.sees(camera.target, 1.0));
        // Behind the eye, past the far plane, and far off to the side.
        assert!(!camera.sees(std::array::from_fn(|i| eye[i] - forward[i] * 50.0), 10.0));
        assert!(!camera.sees(along(30_000.0, 0.0), 10.0));
        assert!(!camera.sees(along(0.0, 900.0), 10.0));
        // A sphere just past the right edge reaches in with enough radius.
        let edge = 150.0 * 25f32.to_radians().tan();
        assert!(!camera.sees(along(0.0, edge + 40.0), 20.0));
        assert!(camera.sees(along(0.0, edge + 40.0), 60.0));
        // Every point the camera projects onto the canvas is seen.
        for side in [-edge * 0.9, 0.0, edge * 0.9] {
            let p = along(0.0, side);
            assert!(camera.project(p).is_some() && camera.sees(p, 0.0));
        }
    }

    /// Source-derived W3DView::setHeight: the shown control bar's 80% view keeps the
    /// top rows, centers the target there, keeps the horizontal field of view and
    /// narrows the vertical one; picking inverts it. setHeightAboveGround clamps only
    /// while the zoom is limited (enableLetterBox lifts it).
    #[test]
    fn tactical_view_height_keeps_the_top_rows() {
        let mut camera = Camera::looking_at([0.0; 3], 0.8, 0.65, 150.0);
        camera.screen = [800.0, 600.0];
        let full = camera.vectors()[4];
        camera.view_height = 0.8;
        assert_eq!(camera.view_pixels(), 480.0);
        let center = camera.project(camera.target).unwrap();
        assert!((center[0] - 400.0).abs() < 0.01 && (center[1] - 240.0).abs() < 0.01);
        let narrowed = camera.vectors()[4];
        assert_eq!(narrowed[0], full[0]);
        assert!((narrowed[1] / full[1] - 1.25).abs() < 1e-5);
        let point = [30.0, 0.0, 20.0];
        let at = camera.project(point).unwrap();
        let (eye, dir) = camera.ray(at);
        let t = -eye[1] / dir[1];
        assert!((eye[0] + dir[0] * t - 30.0).abs() < 0.01);
        assert!((eye[2] + dir[2] * t - 20.0).abs() < 0.01);
        camera.control.heights = [120.0, 310.0];
        camera.set_height_above_ground(500.0);
        assert_eq!(camera.height, 310.0);
        camera.zoom_limited = false;
        camera.set_height_above_ground(500.0);
        assert_eq!(camera.height, 500.0);
    }

    /// Source-derived W3DView::scrollBy: a rightward scroll moves a still ground point
    /// left on screen at any angle, and the same pixel offset moves the look-at point
    /// the same ground distance whatever the zoom.
    #[test]
    fn scrolling_right_moves_the_view_right_at_any_angle() {
        for angle in [0.0, 0.8, 1.45, 3.0, -1.5] {
            let mut camera = Camera::looking_at([0.0; 3], 0.0, 0.65, 150.0);
            camera.stock([37.5, 0.0, 232.0]);
            camera.set_angle(angle);
            let point = camera.target;
            let before = camera.project(point).unwrap();
            camera.scroll_by([80.0, 0.0], 1.0);
            let after = camera.project(point).unwrap();
            assert!(after[0] < before[0] - 1.0, "{angle}");
            assert!((after[1] - before[1]).abs() < 0.01);
            let moved = |c: &Camera| c.look_at()[0].hypot(c.look_at()[1]);
            let first = moved(&camera);
            let mut zoomed = Camera::looking_at([0.0; 3], 0.0, 0.65, 150.0);
            zoomed.stock([37.5, 0.0, 232.0]);
            zoomed.zoom = 0.5;
            zoomed.set_angle(angle);
            zoomed.scroll_by([80.0, 0.0], 1.0);
            assert!((moved(&zoomed) - first).abs() < 1e-3);
        }
    }

    /// Source-derived View::zoomIn and W3DView::update: a wheel step lowers the chosen
    /// height ten units within MinCameraHeight, and the zoom eases toward it by
    /// CameraAdjustSpeed a frame, but not while scrolling fast.
    #[test]
    fn zoom_eases_toward_the_chosen_height() {
        let mut camera = Camera::looking_at([0.0; 3], 0.0, 0.65, 150.0);
        camera.control.heights = [120.0, 310.0];
        camera.control.adjust_speed = 0.3;
        camera.stock([37.5, 0.0, 232.0]);
        camera.zoom_to_default();
        assert!((camera.zoom - 310.0 / 232.0).abs() < 1e-5);
        camera.zoom_steps(5);
        assert_eq!(camera.height, 260.0);
        camera.settle(1.0, false);
        let target = 260.0 / 232.0;
        assert!((camera.zoom - (310.0 / 232.0 + (target - 310.0 / 232.0) * 0.3)).abs() < 1e-5);
        for _ in 0..60 {
            camera.settle(1.0, false);
        }
        assert!((camera.zoom - target).abs() < 1e-3);
        camera.zoom_steps(100);
        assert_eq!(camera.height, 120.0);
        camera.scrolling = true;
        camera.scroll_by([80.0, 0.0], 1.0);
        let held = camera.zoom;
        camera.settle(1.0, false);
        assert_eq!(camera.zoom, held);
    }

    #[test]
    fn the_stock_camera_looks_north_with_east_on_the_right() {
        let mut camera = Camera::looking_at([500.0, 0.0, 500.0], 0.0, 0.5, 1.0);
        camera.stock([37.5, 0.0, 232.0]);
        assert!((camera.yaw + std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert!((camera.elevation - 37.5f32.to_radians()).abs() < 1e-6);
        // View space is game (x, z, y): game +x is screen right and game +y screen up.
        let center = camera.project([500.0, 0.0, 500.0]).unwrap();
        let east = camera.project([550.0, 0.0, 500.0]).unwrap();
        let north = camera.project([500.0, 0.0, 550.0]).unwrap();
        assert!(east[0] > center[0] + 1.0 && (east[1] - center[1]).abs() < 1.0);
        assert!(north[1] < center[1] - 1.0 && (north[0] - center[0]).abs() < 1.0);
        // The pick ray through a projected point heads back to it.
        let (eye, dir) = camera.ray(east);
        let t = -eye[1] / dir[1];
        assert!((eye[0] + dir[0] * t - 550.0).abs() < 0.5);
        assert!((eye[2] + dir[2] * t - 500.0).abs() < 0.5);
    }
}
