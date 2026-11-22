//! Client-only W3DTruckDraw and W3DTankDraw (presentation only): tire spin and the
//! front tires' steering (`Drawable::calcPhysicsXformWheels`' wheel angle), tread
//! texture scrolling and the dust, dirt, powerslide and tread debris systems.
//! Suspension heights, chassis pitch/roll, cab/trailer bones and the landing and
//! powerslide sounds are not ported.
use super::Track;
use rsage_assets::w3d::{LoadedModel, animation};
use rsage_sim::objects::{DrawTank, DrawTruck, DrawVehicle};
use std::collections::BTreeMap;

/// W3DTruckDraw's ACCEL_THRESHOLD and SIZE_CAP.
const ACCEL_THRESHOLD: f32 = 0.01;
const SIZE_CAP: f32 = 2.0;
/// calcPhysicsXformWheels' WHEEL_SMOOTHNESS.
const WHEEL_SMOOTHNESS: f32 = 10.0;
/// W3DTankDraw's DEBRIS_THRESHOLD and MAX_TREADS_PER_TANK.
const DEBRIS_THRESHOLD: f32 = 0.00001;
const MAX_TREADS: usize = 4;

/// What a vehicle draw reads of its object in one client frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    pub velocity: [f32; 3],
    /// `getAcceleration`: last frame's acceleration.
    pub acceleration: [f32; 3],
    /// `getUnitDirectionVector2D`.
    pub direction: [f32; 2],
    pub motive: bool,
    /// `getTurning`: -1 negative, 0 none, +1 positive.
    pub turning: i32,
    /// `Locomotor::isMovingBackwards`.
    pub backwards: bool,
    /// `getCurLocomotorSpeed`.
    pub max_speed: f32,
    /// `isSignificantlyAboveTerrain`.
    pub airborne: bool,
    /// A FOUR_WHEELS locomotor: whether it has suspension and its FrontWheelTurnAngle.
    pub wheels: Option<(bool, f32)>,
    /// `getWheelInfo` is not null: calcPhysicsXform allocated the loco info.
    pub loco_info: bool,
    /// `isDrawableEffectivelyHidden` (enclosed in a container).
    pub hidden: bool,
}
/// Each locomotor-driven object's motion this logic frame.
pub fn motions(world: &rsage_scenario::World) -> BTreeMap<u32, Motion> {
    use rsage_sim::objects::body::BodyDamage;
    let core = world.core();
    let Some(report) = core.physics_report() else {
        return BTreeMap::new();
    };
    let physics: BTreeMap<u32, &rsage_sim::physics::Snapshot> =
        report.objects.iter().map(|o| (o.id, &o.state)).collect();
    let locomotors = report.locomotors.iter().flat_map(|r| &r.objects);
    locomotors
        .filter_map(|l| {
            let state = physics.get(&l.id)?;
            let o = core.object(l.id)?;
            let angle = core.orientation(l.id)?;
            let d = &l.definition;
            let ground = core
                .terrain()
                .and_then(|t| t.sample(o.position[0], o.position[1]).ok())
                .map_or(0.0, |s| s.height);
            let damaged = core
                .body_damage(l.id)
                .is_some_and(|b| b >= BodyDamage::ReallyDamaged);
            Some((
                l.id,
                Motion {
                    velocity: state.velocity,
                    acceleration: state.previous_acceleration,
                    direction: [angle.cos(), angle.sin()],
                    motive: state.motive_expires > core.tick(),
                    turning: l.state.turning,
                    backwards: l.state.wheels.as_ref().is_some_and(|w| w.moving_backwards),
                    max_speed: if damaged { d.damaged_speed } else { d.speed },
                    airborne: o.position[2] - ground > 9.0,
                    wheels: d.wheels.as_ref().map(|w| (w.suspension, w.turn_angle)),
                    loco_info: d.wheels.is_some() || d.treads || d.air.is_some(),
                    hidden: core.enclosed(l.id),
                },
            ))
        })
        .collect()
}
/// A system's state as the draw module last left it: stopped, size, velocity and
/// burst count multipliers, and a `trigger` this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emitter {
    pub stopped: bool,
    pub size: f32,
    pub velocity: [f32; 3],
    pub count: f32,
    pub trigger: bool,
}
impl Emitter {
    fn created(stopped: bool) -> Self {
        Self {
            stopped,
            size: 1.0,
            velocity: [1.0; 3],
            count: 1.0,
            trigger: false,
        }
    }
}
/// A TREADS sub-object with a linear offset mapper: its mesh, side (+1 left, -1
/// right, 0 middle) and the mapper's own offset and scale.
#[derive(Clone, Debug, PartialEq)]
pub struct Tread {
    pub mesh: u32,
    side: i8,
    offset: [f32; 2],
    scale: [f32; 2],
}
/// `W3DTankDraw::updateTreadObjects`: the model's first four `*.TREADS*` meshes whose
/// material has a linear offset mapper; the letter after TREADS names the side.
pub fn treads(model: &LoadedModel) -> Vec<Tread> {
    model
        .meshes
        .iter()
        .enumerate()
        .filter_map(|(i, mesh)| {
            let (_, name) = mesh.name.split_once('.')?;
            if !name.get(..6)?.eq_ignore_ascii_case("TREADS") {
                return None;
            }
            let m = mesh.material.as_ref()?;
            let mapper = std::iter::once(&m.mapper)
                .chain(m.styles.iter().map(|s| &s.mapper))
                .find(|p| p.kind == 4)?;
            Some(Tread {
                mesh: i as u32,
                side: match name.as_bytes().get(6) {
                    Some(b'L' | b'l') => 1,
                    Some(b'R' | b'r') => -1,
                    _ => 0,
                },
                offset: mapper.offset,
                scale: mapper.scale,
            })
        })
        .take(MAX_TREADS)
        .collect()
}
/// Per-actor truck and tank draw state.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// `DrawableLocoInfo::m_wheelInfo`: wheel angle and airborne frames.
    wheel_angle: f32,
    frames_airborne: i32,
    frames_airborne_counter: i32,
    loco_info: bool,
    front: f32,
    rear: f32,
    powersliding: bool,
    /// Each tread's `customUVOffset.X` on the model they belong to.
    treads: Vec<f32>,
    tread_model: String,
    last_direction: [f32; 2],
    /// Dust, dirt and powerslide (truck) or left and right debris (tank).
    pub emitters: [Option<Emitter>; 3],
}
impl Default for State {
    fn default() -> Self {
        Self {
            wheel_angle: 0.0,
            frames_airborne: 0,
            frames_airborne_counter: 0,
            loco_info: false,
            front: 0.0,
            rear: 0.0,
            powersliding: false,
            treads: vec![],
            tread_model: String::new(),
            last_direction: [1.0, 0.0],
            emitters: [None; 3],
        }
    }
}
impl State {
    /// One client frame of the draw module; true when the pose changed.
    pub fn step(
        &mut self,
        data: &DrawVehicle,
        motion: Option<&Motion>,
        model: &str,
        treads: &[Tread],
    ) -> bool {
        let before = (self.wheel_angle, self.front, self.rear, self.treads.clone());
        for e in self.emitters.iter_mut().flatten() {
            e.trigger = false;
        }
        match data {
            DrawVehicle::Truck(truck) => self.truck(truck, motion),
            DrawVehicle::Tank(tank) => self.tank(tank, motion, model, treads),
        }
        before != (self.wheel_angle, self.front, self.rear, self.treads.clone())
    }
    /// `calcPhysicsXformWheels`' wheel info, then `W3DTruckDraw::doDrawModule`.
    fn truck(&mut self, data: &DrawTruck, motion: Option<&Motion>) {
        let Some(m) = motion else { return };
        if m.hidden {
            // setHidden(true): enableEmitters(false); a hidden drawable is not drawn.
            self.stop_all();
            return;
        }
        self.loco_info |= m.loco_info;
        if let Some((true, turn_angle)) = m.wheels {
            if m.airborne {
                self.frames_airborne = 0;
                self.frames_airborne_counter += 1;
            } else {
                self.frames_airborne = self.frames_airborne_counter;
                self.frames_airborne_counter = 0;
                let mut angle = match m.turning {
                    -1 => -turn_angle,
                    1 => turn_angle,
                    _ => 0.0,
                };
                if forward_speed_2d(m.velocity, m.direction) < 0.0 {
                    angle = -angle;
                }
                self.wheel_angle += (angle - self.wheel_angle) / WHEEL_SMOOTHNESS;
            }
        }
        let v = m.velocity;
        let mut speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if !data.tires[0][0].is_empty() || !data.tires[1][0].is_empty() {
            let mut addition = data.powerslide_rotation;
            if m.backwards {
                speed = -speed;
                addition = -addition;
            }
            self.front = wrap(self.front + data.rotation * speed);
            let slide = if self.powersliding { addition } else { 0.0 };
            self.rear = wrap(self.rear + data.rotation * (speed + slide));
        }
        self.powersliding = false;
        let [dust, dirt, powerslide] =
            [&data.dust, &data.dirt, &data.powerslide].map(|n| !n.is_empty());
        if m.motive && !m.airborne {
            self.enable(true);
            let a = m.acceleration;
            let accelerating = (a[0] * a[0] + a[1] * a[1]).sqrt() > ACCEL_THRESHOLD
                && a[0] * v[0] + a[1] * v[1] >= 0.0;
            if dust {
                speed = speed.min(SIZE_CAP);
                self.set(0, |e| e.size = speed);
            }
            if dirt {
                if self.frames_airborne > 3 {
                    let factor = (1 + self.frames_airborne / 16) as f32;
                    self.set(0, |e| {
                        e.size = factor.min(2.0) * SIZE_CAP;
                        e.trigger = true;
                    });
                } else if !accelerating || speed > 2.0 {
                    self.set(1, |e| e.stopped = true);
                }
            }
            if powerslide {
                if m.turning == 0 {
                    self.set(2, |e| e.stopped = true);
                } else {
                    self.powersliding = true;
                    self.set(2, |e| e.stopped = false);
                }
            }
            if dirt && (!accelerating || speed > 2.0) {
                self.set(1, |e| e.stopped = true);
            }
        } else {
            self.enable(false);
        }
    }
    /// `enableEmitters`: createEmitters (a new system runs), then dust and dirt
    /// start or stop; powerslide only stops.
    fn enable(&mut self, enable: bool) {
        for (slot, e) in self.emitters.iter_mut().enumerate() {
            let e = e.get_or_insert(Emitter::created(false));
            if slot < 2 || !enable {
                e.stopped = !enable;
            }
        }
    }
    fn stop_all(&mut self) {
        for e in self.emitters.iter_mut().flatten() {
            e.stopped = true;
        }
    }
    fn set(&mut self, slot: usize, f: impl FnOnce(&mut Emitter)) {
        if let Some(e) = &mut self.emitters[slot] {
            f(e);
        }
    }
    /// `W3DTankDraw::doDrawModule`: debris while moving on the ground, then the
    /// treads pivot or drive.
    fn tank(&mut self, data: &DrawTank, motion: Option<&Motion>, model: &str, treads: &[Tread]) {
        // The constructor creates both debris systems stopped.
        for e in &mut self.emitters[..2] {
            e.get_or_insert(Emitter::created(true));
        }
        if !self.tread_model.eq_ignore_ascii_case(model) || self.treads.len() != treads.len() {
            // onRenderObjRecreated -> updateTreadObjects: new treads start at zero.
            self.tread_model = model.to_owned();
            self.treads = vec![0.0; treads.len()];
        }
        let Some(m) = motion else { return };
        let v = m.velocity;
        let squared = v[0] * v[0] + v[1] * v[1];
        let moving = squared > DEBRIS_THRESHOLD && !m.hidden;
        let planar = squared.sqrt();
        let xy = (0.5 * planar + 0.1).min(1.0);
        let z = (planar + 0.1).min(1.0);
        for e in self.emitters[..2].iter_mut().flatten() {
            e.stopped = !moving;
            e.velocity = [xy, xy, z];
            e.count = z;
        }
        if self.treads.is_empty() || data.rate == 0.0 {
            return;
        }
        let rate = data.rate;
        let fraction = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() / m.max_speed;
        if m.turning != 0 && fraction < data.pivot_fraction {
            let dir = m.direction;
            let dot = dir[0] * self.last_direction[0] + dir[1] * self.last_direction[1];
            if (1.0 - dot).abs() > 0.00001 {
                let delta = if m.turning == -1 { -rate } else { rate };
                // updateTreadPositions: a middle tread reads an uninitialized offset
                // in the original; it keeps its own here.
                for (offset, tread) in self.treads.iter_mut().zip(treads) {
                    *offset = fract(*offset + delta * f32::from(tread.side));
                }
            }
            self.last_direction = dir;
        } else if m.motive && fraction >= data.drive_fraction {
            for offset in &mut self.treads {
                *offset = fract(*offset - rate);
            }
        }
    }
}
impl Track {
    pub(super) fn step_vehicle(
        &mut self,
        data: &DrawVehicle,
        motion: Option<&Motion>,
        model: &str,
        treads: &[Tread],
    ) {
        if self.vehicle.step(data, motion, model, treads) {
            self.revision = self.revision.wrapping_add(1);
        }
    }
    /// W3DTruckDraw's tire `Control_Bone` transforms: front tires Rotate_Z(wheel
    /// angle) then Rotate_Y(rotation), rear tires Rotate_Y(rotation). Suspension
    /// height offsets stay zero.
    pub fn vehicle_controls(
        &self,
        data: &Option<DrawVehicle>,
        model: &LoadedModel,
    ) -> Vec<(usize, rsage_assets::w3d::Matrix)> {
        let Some(DrawVehicle::Truck(truck)) = data else {
            return vec![];
        };
        let s = &self.vehicle;
        if !s.loco_info {
            return vec![];
        }
        let bone = |name: &String| {
            if name.is_empty() {
                0
            } else {
                animation::bone_index(model, name)
            }
        };
        let mut controls = vec![];
        // Front and rear pairs need their left bone; mid pairs need both.
        for (pair, [left, right]) in truck.tires.iter().enumerate() {
            let (l, r) = (bone(left), bone(right));
            if l == 0 || (pair >= 2 && r == 0) {
                continue;
            }
            let mut m = rsage_sim::matrix::IDENTITY;
            if pair == 0 || pair == 2 {
                m.rotate_z(s.wheel_angle);
                m.rotate_y(s.front);
            } else {
                m.rotate_y(s.rear);
            }
            controls.extend([l, r].into_iter().filter(|&b| b != 0).map(|b| (b, m.0)));
        }
        controls
    }
    /// Each tread's custom UV offset in the actor's vertex region.
    pub fn scroll_treads(
        &self,
        treads: &[Tread],
        vertices: &mut [crate::model::Vertex],
        base: &[crate::model::Vertex],
    ) {
        for (tread, &u) in treads.iter().zip(&self.vehicle.treads) {
            let delta = [0, 1].map(|i| {
                let custom = if i == 0 { u } else { 0.0 };
                (custom - tread.offset[i]) / tread.scale[i]
            });
            crate::model::offset_uvs(vertices, base, tread.mesh, delta);
        }
    }
}
/// `PhysicsBehavior::getForwardSpeed2D`'s signed component-wise magnitude.
fn forward_speed_2d(v: [f32; 3], dir: [f32; 2]) -> f32 {
    let (x, y) = (v[0] * dir[0], v[1] * dir[1]);
    let speed = (x * x + y * y).sqrt();
    if x + y >= 0.0 { speed } else { -speed }
}
/// The tire angle within a turn; the original accumulates without bound.
fn wrap(angle: f32) -> f32 {
    angle.rem_euclid(std::f32::consts::TAU)
}
fn fract(v: f32) -> f32 {
    v - v.floor()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn truck() -> DrawVehicle {
        DrawVehicle::Truck(Box::new(DrawTruck {
            dust: "Dust".into(),
            dirt: "Dirt".into(),
            powerslide: "Slide".into(),
            tires: [
                ["TIRE01".into(), "TIRE02".into()],
                ["TIRE03".into(), "TIRE04".into()],
                Default::default(),
                Default::default(),
                Default::default(),
            ],
            rotation: 0.2,
            powerslide_rotation: 0.5,
        }))
    }
    fn moving(speed: f32, turning: i32) -> Motion {
        Motion {
            velocity: [speed, 0.0, 0.0],
            acceleration: [0.0; 3],
            direction: [1.0, 0.0],
            motive: true,
            turning,
            max_speed: 3.0,
            wheels: Some((true, 0.5)),
            loco_info: true,
            ..Default::default()
        }
    }
    /// Source-derived W3DTruckDraw/calcPhysicsXformWheels: tires turn by
    /// TireRotationMultiplier * speed (backwards when reversing), the front wheel
    /// angle eases a tenth of the way toward FrontWheelTurnAngle, a powerslide adds
    /// PowerslideRotationAddition to the rear tires from the next frame, and a still
    /// truck keeps its pose.
    #[test]
    fn truck_tires_spin_with_speed_and_steer_into_turns() {
        let data = truck();
        let mut s = State::default();
        assert!(s.step(&data, Some(&moving(3.0, 1)), "", &[]));
        assert!((s.front - 0.6).abs() < 1e-6 && (s.rear - 0.6).abs() < 1e-6);
        assert!((s.wheel_angle - 0.05).abs() < 1e-6, "{}", s.wheel_angle);
        assert!(s.powersliding);
        s.step(&data, Some(&moving(3.0, 1)), "", &[]);
        assert!((s.front - 1.2).abs() < 1e-5);
        assert!((s.rear - (0.6 + 0.2 * 3.5)).abs() < 1e-5, "{}", s.rear);
        assert!((s.wheel_angle - (0.05 + 0.045)).abs() < 1e-6);
        let mut reverse = moving(3.0, 1);
        reverse.velocity = [-3.0, 0.0, 0.0];
        reverse.backwards = true;
        let mut s = State::default();
        s.step(&data, Some(&reverse), "", &[]);
        assert!(
            (s.front - (std::f32::consts::TAU - 0.6)).abs() < 1e-5,
            "{}",
            s.front
        );
        assert!(
            (s.wheel_angle + 0.05).abs() < 1e-6,
            "reversing steers the other way"
        );
        let mut still = moving(0.0, 0);
        still.motive = false;
        let mut s = State::default();
        assert!(!s.step(&data, Some(&still), "", &[]));
    }
    /// Source-derived W3DTruckDraw emitters: moving on the ground runs dust (sized
    /// by speed up to SIZE_CAP) and dirt until it stops accelerating; turning runs the
    /// powerslide spray; landing after more than three airborne frames triggers a
    /// bigger dust burst; standing still stops them all.
    #[test]
    fn truck_dust_and_sprays_follow_ground_movement() {
        let data = truck();
        let mut s = State::default();
        let mut m = moving(1.5, 0);
        m.acceleration = [0.5, 0.0, 0.0];
        s.step(&data, Some(&m), "", &[]);
        let [dust, dirt, slide] = s.emitters.map(Option::unwrap);
        assert!(!dust.stopped && (dust.size - 1.5).abs() < 1e-6);
        assert!(!dirt.stopped, "dirt sprays while accelerating");
        assert!(slide.stopped, "no powerslide straight ahead");
        m.acceleration = [0.0; 3];
        m.turning = -1;
        m.velocity = [5.0, 0.0, 0.0];
        s.step(&data, Some(&m), "", &[]);
        let [dust, dirt, slide] = s.emitters.map(Option::unwrap);
        assert_eq!(dust.size, SIZE_CAP);
        assert!(dirt.stopped && !slide.stopped);
        m.airborne = true;
        for _ in 0..20 {
            s.step(&data, Some(&m), "", &[]);
        }
        assert!(s.emitters.iter().flatten().all(|e| e.stopped), "airborne");
        m.airborne = false;
        s.step(&data, Some(&m), "", &[]);
        let dust = s.emitters[0].unwrap();
        assert!(dust.trigger && dust.size == 2.0 * SIZE_CAP, "{dust:?}");
        s.step(&data, Some(&m), "", &[]);
        assert!(!s.emitters[0].unwrap().trigger);
        m.motive = false;
        s.step(&data, Some(&m), "", &[]);
        assert!(s.emitters.iter().flatten().all(|e| e.stopped));
    }
    /// Source-derived W3DTankDraw: driving at TreadDriveSpeedFraction or faster
    /// scrolls every tread back by TreadAnimationRate, a slow turn pivots them in
    /// opposite directions, debris runs only while moving with speed-scaled
    /// velocity and burst count, and a new model's treads restart at zero.
    #[test]
    fn tank_treads_drive_and_pivot_with_debris() {
        let data = DrawVehicle::Tank(DrawTank {
            rate: 0.1,
            ..Default::default()
        });
        let side = |side| Tread {
            mesh: 0,
            side,
            offset: [0.0; 2],
            scale: [1.0; 2],
        };
        let treads = [side(1), side(-1)];
        let mut s = State::default();
        let mut m = moving(1.0, 0);
        assert!(s.step(&data, Some(&m), "tank", &treads));
        assert!(
            s.treads.iter().all(|t| (t - 0.9).abs() < 1e-6),
            "{:?}",
            s.treads
        );
        let debris = s.emitters[0].unwrap();
        assert!(!debris.stopped && debris.count == 1.0);
        assert!((debris.velocity[0] - 0.6).abs() < 1e-6);
        m.velocity = [0.5, 0.0, 0.0];
        assert!(
            !s.step(&data, Some(&m), "tank", &treads),
            "below the drive fraction"
        );
        m.turning = 1;
        m.direction = [0.0, 1.0];
        s.step(&data, Some(&m), "tank", &treads);
        assert!((s.treads[0] - 0.0).abs() < 1e-6 && (s.treads[1] - 0.8).abs() < 1e-6);
        assert!(
            !s.step(&data, Some(&m), "tank", &treads),
            "no turn since last frame"
        );
        m.velocity = [0.0; 3];
        s.step(&data, Some(&m), "tank", &treads);
        assert!(s.emitters[..2].iter().flatten().all(|e| e.stopped));
        s.step(&data, Some(&m), "tank_d", &treads);
        assert_eq!(s.treads, [0.0; 2]);
    }
}
