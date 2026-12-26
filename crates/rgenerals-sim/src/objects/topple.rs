//! `ToppleUpdate`: a crusher above CrusherLevel 1 that touches a tree topples it away
//! from itself; the tree tips over, bounces and dies TOPPLED, leaving its stump. See
//! docs/OBJECTS.md#toppling.
use super::*;
use crate::matrix::Matrix;
use rgenerals_compat::numeric::atan2;
use std::f32::consts::PI;

/// `ANGULAR_LIMIT`: slightly less than 90 degrees.
const ANGULAR_LIMIT: f32 = PI / 2.0 - PI / 64.0;
const VELOCITY_BOUNCE_LIMIT: f32 = 0.01;
/// `TOPPLE_OPTIONS_NO_BOUNCE`.
pub const NO_BOUNCE: u32 = 1;
/// `TOPPLE_OPTIONS_NO_FX`.
pub const NO_FX: u32 = 2;
/// `VELOCITY_BOUNCE_SOUND_LIMIT`: a slower bounce plays no BounceFX.
const VELOCITY_BOUNCE_SOUND_LIMIT: f32 = 0.03;

/// `ToppleUpdateModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ToppleData {
    pub stump: Option<String>,
    pub kill_when_start: bool,
    pub kill_when_toppled: bool,
    pub kill_stump: bool,
    pub left_or_right_only: bool,
    pub initial_velocity: f32,
    pub initial_accel: f32,
    pub bounce_velocity: f32,
    /// ToppleFX and BounceFX.
    #[serde(default)]
    pub topple_fx: Option<String>,
    #[serde(default)]
    pub bounce_fx: Option<String>,
    /// ReorientToppledRubble: the dead object stands up again at its fallen top.
    #[serde(default)]
    pub reorient: bool,
}
/// A falling or fallen object (`TOPPLE_FALLING` / `TOPPLE_DOWN`).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Topple {
    direction: [f32; 2],
    velocity: f32,
    acceleration: f32,
    accumulation: f32,
    angle_steps: i32,
    angle_delta: f32,
    options: u32,
    stump: Option<u32>,
    down: bool,
    /// The object's transform, tilting as it falls.
    transform: Matrix,
}
impl Topple {
    /// `setTransformMatrix`'s rotation while falling or fallen.
    pub(super) fn transform(&self) -> Matrix {
        self.transform
    }
}

impl World {
    /// Falling or fallen: ToppleUpdate turned the drawable's sway and shadows off.
    pub fn toppling(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.topple.is_some())
    }
    fn topple_data(&self, index: usize) -> Option<(usize, ToppleData)> {
        let o = self.objects[index].as_ref()?;
        o.modules.iter().enumerate().find_map(|(slot, m)| match m {
            ModuleData::Topple { data, .. } => Some((slot, data.clone())),
            _ => None,
        })
    }
    /// `ToppleUpdate::onCollide`: a crusher above level 1 topples the object away from
    /// itself at its speed.
    pub(super) fn topple_collide(&mut self, id: u32, other: u32) {
        let (Some(j), Some(k)) = (self.index(id), self.index(other)) else {
            return;
        };
        let level = self
            .retained
            .move_specs
            .get(self.objects[k].as_ref().unwrap().template)
            .and_then(|s| s.as_ref())
            .map_or(0, |s| s.crusher_level);
        if level <= 1 || self.topple_data(j).is_none() {
            return;
        }
        let (p, q) = (
            self.objects[j].as_ref().unwrap().position,
            self.objects[k].as_ref().unwrap().position,
        );
        let speed = self.physics.get(&other).map_or(0.0, |(_, ph)| {
            let v = ph.snapshot().velocity;
            (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
        });
        self.topple(j, [p[0] - q[0], p[1] - q[1]], speed, 0);
    }
    /// `ScriptEngine::adjustToppleDirection`: a named object with a scripted topple
    /// direction (NAMED_SET_TOPPLE_DIRECTION) falls that way instead.
    pub(super) fn adjust_topple_direction(&self, id: u32, direction: [f32; 2]) -> [f32; 2] {
        let Some((name, _)) = self.named.iter().find(|(_, o)| *o == id) else {
            return direction;
        };
        match self.topple_directions.iter().find(|(n, _)| n == name) {
            Some((_, [x, y, z])) => {
                let length = (x * x + y * y + z * z).sqrt();
                if length > 0.0 {
                    [x / length, y / length]
                } else {
                    [*x, *y]
                }
            }
            None => direction,
        }
    }
    /// `Object::topple` (an upright object only) and `applyTopplingForce`.
    pub(super) fn topple(&mut self, index: usize, direction: [f32; 2], speed: f32, options: u32) {
        let Some((slot, data)) = self.topple_data(index) else {
            return;
        };
        let o = self.objects[index].as_ref().unwrap();
        if o.topple.is_some() || Self::effectively_dead(o) {
            return;
        }
        let (id, position) = (o.actor.id, o.position);
        let now = self.tick;
        if let Some(h) = self.module_handle(index, slot) {
            self.scheduler.set_wake_delay(h, now, SLEEP_NONE);
        }
        if data.kill_when_start {
            if let Some(h) = self.module_handle(index, slot) {
                self.scheduler.set_wake_delay(h, now, SLEEP_FOREVER);
            }
            self.kill_object(id);
            return;
        }
        let length = rgenerals_compat::numeric::hypot(direction[0], direction[1]);
        let direction = if length > 0.0 {
            [direction[0] / length, direction[1] / length]
        } else {
            [0.0, 0.0]
        };
        let mut direction = self.adjust_topple_direction(id, direction);
        let velocity = speed * data.initial_velocity;
        let current = normalize_angle(self.partition_angle(id));
        let mut topple_angle = normalize_angle(atan2(direction[1], direction[0]));
        if data.left_or_right_only {
            topple_angle = angle_closest_to(current + PI / 2.0, current - PI / 2.0, topple_angle);
            direction = [
                rgenerals_compat::numeric::cos(topple_angle),
                rgenerals_compat::numeric::sin(topple_angle),
            ];
            // Out of the pathfinder now, before the topple moves it.
            self.classify_footprint(index, false);
        }
        let desired = angle_closest_to(topple_angle + PI / 2.0, topple_angle - PI / 2.0, current);
        let steps =
            rgenerals_compat::numeric::real_to_int_floor(ANGULAR_LIMIT / (velocity * 2.0)).max(1);
        // The stump belongs to no team (the neutral player).
        let stump = data.stump.as_ref().and_then(|name| {
            let angle = self.partition_angle(id);
            self.new_payload_object(name, MAP_PLAYER_BASE, position, angle)
        });
        // A burned tree burns its stump.
        if let Some(j) = stump.and_then(|s| self.index(s))
            && self.objects[index].as_ref().unwrap().conditions.burned
        {
            self.objects[j].as_mut().unwrap().conditions.burned = true;
        }
        let transform = Matrix::from_yaw(position, current);
        self.objects[index].as_mut().unwrap().topple = Some(Topple {
            direction,
            velocity,
            acceleration: speed * data.initial_accel,
            accumulation: 0.0,
            angle_steps: steps,
            angle_delta: (desired - current) / steps as f32,
            options,
            stump,
            down: false,
            transform,
        });
        if let Some(fx) = &data.topple_fx {
            self.death_fx(id, fx, true);
        }
    }
    pub(super) fn partition_angle(&self, id: u32) -> f32 {
        self.partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(0.0, |e| e.angle)
    }
    /// `ToppleUpdate::update`.
    pub(super) fn update_topple(&mut self, index: usize, slot: usize) -> u32 {
        let ModuleData::Topple { data, .. } =
            self.objects[index].as_ref().unwrap().modules[slot].clone()
        else {
            return SLEEP_FOREVER;
        };
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let position = self.objects[index].as_ref().unwrap().position;
        let Some(t) = self.objects[index].as_mut().unwrap().topple.as_mut() else {
            return SLEEP_FOREVER;
        };
        if t.down {
            return SLEEP_FOREVER;
        }
        if t.angle_steps > 0 {
            t.transform.in_place_pre_rotate_z(t.angle_delta);
            t.angle_steps -= 1;
        }
        let step = t.velocity.min(ANGULAR_LIMIT - t.accumulation);
        let step = if t.accumulation + t.velocity > ANGULAR_LIMIT {
            step
        } else {
            t.velocity
        };
        t.transform.in_place_pre_rotate_x(-step * t.direction[1]);
        t.transform.in_place_pre_rotate_y(step * t.direction[0]);
        t.accumulation += step;
        let mut killed = false;
        let mut stump = None;
        let mut bounced = false;
        if t.accumulation >= ANGULAR_LIMIT && t.velocity > 0.0 {
            t.velocity *= -data.bounce_velocity;
            if t.options & NO_BOUNCE != 0 || t.velocity.abs() < VELOCITY_BOUNCE_LIMIT {
                t.velocity = 0.0;
                t.down = true;
                killed = data.kill_when_toppled;
                stump = t.stump.filter(|_| data.kill_stump);
            } else if t.velocity.abs() >= VELOCITY_BOUNCE_SOUND_LIMIT {
                bounced = t.options & NO_FX == 0;
            }
        } else {
            t.velocity += t.acceleration;
        }
        let angle = t.transform.z_rotation();
        if let Some(p) = self.partition.as_mut() {
            let _ = p.set_transform(id, position, angle);
        }
        // deathByToppling: unresistable, TOPPLED, without a source.
        if killed {
            self.damage_from(
                id,
                0,
                HUGE_DAMAGE,
                crate::damage_types::DamageType::Unresistable,
                "TOPPLED",
            );
        }
        // ReorientToppledRubble: upright again, centred on the fallen top.
        if killed
            && data.reorient
            && let Some(o) = self.object(id)
            && let Some(t) = o.topple.as_ref()
        {
            let height = self
                .projectiles
                .as_ref()
                .map_or(0.0, |p| p.bounds[o.template].above);
            let m = t.transform().0;
            let top: [f32; 3] = std::array::from_fn(|i| m[i][2] * height + m[i][3]);
            let angle = t.transform().z_rotation();
            if let Some(i) = self.index(id)
                && let Some(t) = self.objects[i].as_mut().unwrap().topple.as_mut()
            {
                t.transform = Matrix::from_yaw(top, angle);
            }
            let _ = self.set_position(id, top);
        }
        if bounced && let Some(fx) = &data.bounce_fx {
            self.death_fx(id, fx, true);
        }
        if let Some(stump) = stump {
            self.damage_from(
                stump,
                0,
                HUGE_DAMAGE,
                crate::damage_types::DamageType::Unresistable,
                "TOPPLED",
            );
        }
        SLEEP_NONE
    }
}

/// `HUGE_DAMAGE_AMOUNT`.
const HUGE_DAMAGE: f32 = 999_999.0;

pub(super) fn normalize_angle(mut a: f32) -> f32 {
    while a > PI {
        a -= 2.0 * PI;
    }
    while a <= -PI {
        a += 2.0 * PI;
    }
    a
}
/// `stdAngleDiff`.
pub(super) fn angle_diff(a: f32, b: f32) -> f32 {
    normalize_angle(a - b)
}
/// `angleClosestTo`.
fn angle_closest_to(a1: f32, a2: f32, desired: f32) -> f32 {
    let (a1, a2) = (normalize_angle(a1), normalize_angle(a2));
    if angle_diff(desired, a1).abs() < angle_diff(desired, a2).abs() {
        a1
    } else {
        a2
    }
}
