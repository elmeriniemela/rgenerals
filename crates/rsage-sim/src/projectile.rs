//! Projectile weapons: the per-weapon projectile parameters, the launch
//! transform (`Weapon::calcProjectileLaunchPosition`) and `DumbProjectileBehavior`'s
//! Bezier flight. Object lifecycle, collision callbacks and damage live in `objects`.
use crate::bezier::Segment;
use crate::matrix::{IDENTITY, Matrix};
use rsage_compat::numeric::atan2;
use serde::{Deserialize, Serialize};

type P3 = [f32; 3];

/// `DEFAULT_MAX_LIFESPAN` (10 seconds of logic frames).
pub const DEFAULT_MAX_LIFESPAN: u32 = 300;
pub const COLLIDE_STRUCTURES: u32 = 1 << 1;
pub const COLLIDE_WALLS: u32 = 1 << 5;
pub const AFFECTS_ALLIES: u32 = 1 << 0;
pub const AFFECTS_ENEMIES: u32 = 1 << 1;
pub const AFFECTS_NEUTRALS: u32 = 1 << 2;

/// `DumbProjectileBehaviorModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub max_lifespan: u32,
    pub detonate_calls_kill: bool,
    pub orient_to_flight_path: bool,
    pub first_height: f32,
    pub second_height: f32,
    pub first_percent_indent: f32,
    pub second_percent_indent: f32,
    /// FlightPathAdjustDistPerSecond per logic frame.
    pub adjust_per_frame: f32,
}

/// The projectile half of a `WeaponTemplate`; damage and type stay in `Definitions`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Weapon {
    /// ProjectileObject.
    pub template: String,
    /// WeaponSpeed per logic frame.
    pub speed: f32,
    /// ScatterRadius.
    pub scatter: f32,
    /// ScatterRadiusVsInfantry.
    pub scatter_infantry: f32,
    pub primary_radius: f32,
    pub secondary_radius: f32,
    pub secondary_damage: f32,
    /// ProjectileCollidesWith bits.
    pub collide_mask: u32,
    /// RadiusDamageAffects bits.
    pub affects: u32,
    /// MinTargetPitch / MaxTargetPitch when the weapon is pitch limited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<[f32; 2]>,
}

/// The drawable's pristine launch data for one weapon slot's first barrel.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LaunchSpec {
    /// `m_projectileOffsetMtx`: the launch bone's pristine transform.
    pub bone: Matrix,
    /// Pristine position of the turret's angle bone (zero when absent).
    pub turret_position: P3,
    /// Pristine position of the turret's pitch bone (zero when absent).
    pub pitch_position: P3,
    pub art_angle: f32,
    pub art_pitch: f32,
}

/// `Weapon::calcProjectileLaunchPosition` for a launcher on a turret. Returns the
/// world transform; its translation is the launch position.
pub fn launch_transform(
    object: &Matrix,
    spec: &LaunchSpec,
    turret_angle: f32,
    turret_pitch: f32,
) -> Matrix {
    let mut attach = spec.bone;
    attach.pre_rotate_z(spec.art_angle);
    attach.pre_rotate_y(-spec.art_pitch);
    let [px, py, pz] = spec.pitch_position;
    let [tx, ty, tz] = spec.turret_position;
    let mut pitch = IDENTITY;
    pitch.translate(px, py, pz);
    pitch.in_place_pre_rotate_y(-turret_pitch);
    pitch.translate(-px, -py, -pz);
    let mut turn = IDENTITY;
    turn.translate(tx, ty, tz);
    turn.in_place_pre_rotate_z(turret_angle);
    turn.translate(-tx, -ty, -tz);
    let original = attach;
    let mut combined = Matrix::mul(&turn, &pitch);
    combined.post_mul(&original);
    Matrix::mul(object, &combined)
}

/// The `GeometryInfo` values radius damage and pitch checks read.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct Bounds {
    /// `getBoundingSphereRadius`.
    pub sphere: f32,
    /// `getZDeltaToCenterPosition`.
    pub center: f32,
    /// `getMaxHeightAbovePosition`.
    pub above: f32,
    /// `getMaxHeightBelowPosition`.
    pub below: f32,
}

/// `GeometryInfo::calcBoundingStuff` and the height getters. The game runs under a
/// 24-bit x87 precision control, so every intermediate, including the `double`
/// expressions of the original source, rounds like a float.
pub fn bounds(shape: crate::partition::Shape, major: f32, minor: f32, height: f32) -> Bounds {
    use crate::partition::Shape;
    match shape {
        Shape::Sphere => Bounds {
            sphere: major,
            center: 0.0,
            above: major,
            below: major,
        },
        Shape::Cylinder => {
            let half = height * 0.5;
            Bounds {
                sphere: if half < major { major } else { half },
                center: half,
                above: height,
                below: 0.0,
            }
        }
        Shape::Box => {
            let half = height * 0.5;
            Bounds {
                sphere: (major * major + minor * minor + half * half).sqrt(),
                center: half,
                above: height,
                below: 0.0,
            }
        }
    }
}

/// `distCalcProc_BoundaryAndBoundary_3D` from a bare point (no geometry on the
/// origin side) to `object`: the squared shrunken distance.
pub fn point_distance_squared(position: P3, object: P3, bounds: &Bounds) -> f32 {
    let dx = object[0] - position[0];
    let dy = object[1] - position[1];
    let dz = (object[2] + bounds.center) - (position[2] + 0.0);
    let actual_squared = dx * dx + dy * dy + dz * dz;
    if bounds.sphere > 0.0 {
        let shrunk = actual_squared.sqrt() - bounds.sphere;
        if shrunk <= 0.0 { 0.0 } else { shrunk * shrunk }
    } else {
        actual_squared
    }
}

/// `GeometryInfo::calcPitches`: (minimum, maximum) pitch from `this` to `that`.
pub fn calc_pitches(
    this_position: P3,
    this: &Bounds,
    that_position: P3,
    that: &Bounds,
) -> (f32, f32) {
    let center = [
        this_position[0],
        this_position[1],
        this_position[2] + this.center,
    ];
    let dx = that_position[0] - center[0];
    let dy = that_position[1] - center[1];
    let dxy = (dx * dx + dy * dy).sqrt();
    let maximum = atan2((that_position[2] + that.above) - center[2], dxy);
    let minimum = atan2((that_position[2] - that.below) - center[2], dxy);
    (minimum, maximum)
}

/// `Weapon::isWithinTargetPitch` for a non-contact, pitch-limited weapon.
pub fn within_target_pitch(
    this_position: P3,
    this: &Bounds,
    that_position: P3,
    that: &Bounds,
    limits: [f32; 2],
) -> bool {
    const ACCEPTABLE_DZ: f32 = 10.0;
    if (that_position[2] - this_position[2]).abs() < ACCEPTABLE_DZ {
        return true;
    }
    let (minimum, maximum) = calc_pitches(this_position, this, that_position, that);
    let [low, high] = limits;
    (minimum >= low && minimum <= high)
        || (maximum >= low && maximum <= high)
        || (minimum <= low && maximum >= high)
}

/// One in-flight `DumbProjectileBehavior`.
#[derive(Debug, Clone, PartialEq)]
pub struct Flight {
    pub launcher: u32,
    /// The launcher's controlling player (the shell's team).
    pub launcher_player: u32,
    pub victim: Option<u32>,
    /// The detonation weapon: projectile parameters plus its damage.
    pub weapon: Weapon,
    pub damage: f32,
    pub damage_type: crate::damage_types::DamageType,
    pub lifespan_frame: u32,
    pub path: Vec<P3>,
    pub segments: i32,
    pub speed: f32,
    pub start: P3,
    pub end: P3,
    pub step: i32,
    pub detonated: bool,
}

/// What one `update()` decided.
///
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Update {
    Detonate,
    /// Set the transform: translation and yaw (`Get_Z_Rotation` of the oriented matrix).
    Move {
        position: P3,
        angle: Option<f32>,
    },
}

fn length(v: P3) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
/// `Vector3::Normalize` (x86 `Inv_Sqrt`).
fn normalize(v: P3) -> P3 {
    let len2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if len2 != 0.0 {
        let inverse = crate::terrain::inv_sqrt(len2);
        [v[0] * inverse, v[1] * inverse, v[2] * inverse]
    } else {
        v
    }
}
/// `buildTransformMatrix`, reduced to the translation and `Get_Z_Rotation`.
fn oriented_yaw(direction: P3) -> f32 {
    let xy = (direction[0] * direction[0] + direction[1] * direction[1]).sqrt();
    let (sinp, cosp) = (direction[2], xy);
    let (siny, cosy) = if xy != 0.0 {
        (direction[1] / xy, direction[0] / xy)
    } else {
        (0.0, 1.0)
    };
    let (s, c) = (-sinp, cosp);
    let row0 = c * cosy - s * 0.0;
    let row1 = c * siny - s * 0.0;
    atan2(row1, row0)
}

impl Flight {
    /// `projectileFireAtObjectOrPosition` once the shell sits at `start`.
    /// `highest(a, b)` is `estimateTerrainExtremesAlongLine`'s maximum (None off map).
    /// Returns `None` where the original destroys the projectile.
    #[allow(clippy::too_many_arguments)]
    pub fn launch(
        data: &Data,
        weapon: &Weapon,
        launcher: u32,
        victim: Option<u32>,
        lifespan_frame: u32,
        start: P3,
        end: P3,
        highest: impl Fn(P3, P3) -> Option<f32>,
    ) -> Option<Self> {
        let mut flight = Self {
            launcher,
            launcher_player: 0,
            victim,
            weapon: weapon.clone(),
            damage: 0.0,
            damage_type: crate::damage_types::DamageType::Explosion,
            lifespan_frame,
            path: vec![],
            segments: 0,
            speed: weapon.speed,
            start,
            end,
            step: 0,
            detonated: false,
        };
        flight.calc_path(data, true, highest).then_some(flight)
    }
    /// `calcFlightPath`.
    fn calc_path(
        &mut self,
        data: &Data,
        recalc_segments: bool,
        highest: impl Fn(P3, P3) -> Option<f32>,
    ) -> bool {
        let (p0, p3) = (self.start, self.end);
        let Some(mut terrain) = highest(p0, p3) else {
            return false;
        };
        let vector = [p3[0] - p0[0], p3[1] - p0[1], p3[2] - p0[2]];
        let distance = length(vector);
        let unit = normalize(vector);
        let first = [
            unit[0] * (distance * data.first_percent_indent),
            unit[1] * (distance * data.first_percent_indent),
        ];
        let second = [
            unit[0] * (distance * data.second_percent_indent),
            unit[1] * (distance * data.second_percent_indent),
        ];
        terrain = if terrain > p0[2] { terrain } else { p0[2] };
        terrain = if terrain > p3[2] { terrain } else { p3[2] };
        let curve = Segment([
            p0,
            [
                first[0] + p0[0],
                first[1] + p0[1],
                terrain + data.first_height,
            ],
            [
                second[0] + p0[0],
                second[1] + p0[1],
                terrain + data.second_height,
            ],
            p3,
        ]);
        if recalc_segments {
            let length = curve.approximate_length(1.0);
            self.segments = (length / self.speed).ceil() as i32;
        }
        self.path = curve.points(self.segments);
        true
    }
    /// `DumbProjectileBehavior::update`. `victim_center` is the victim's current
    /// center position when it still exists.
    pub fn update(
        &mut self,
        now: u32,
        data: &Data,
        victim_center: Option<P3>,
        highest: impl Fn(P3, P3) -> Option<f32>,
    ) -> Update {
        if self.lifespan_frame != 0 && now >= self.lifespan_frame {
            return Update::Detonate;
        }
        if self.step as usize >= self.path.len() {
            return Update::Detonate;
        }
        if self.victim.is_some()
            && data.adjust_per_frame > 0.0
            && let Some(center) = victim_center
        {
            let delta = [
                center[0] - self.end[0],
                center[1] - self.end[1],
                center[2] - self.end[2],
            ];
            let moved_squared = delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
            if moved_squared > 0.1 {
                let mut moved = moved_squared.sqrt();
                if moved > data.adjust_per_frame {
                    moved = data.adjust_per_frame;
                }
                // Coord3D::normalize divides by the length.
                let len = length(delta);
                let unit = if len != 0.0 {
                    [delta[0] / len, delta[1] / len, delta[2] / len]
                } else {
                    delta
                };
                self.end = [
                    self.end[0] + moved * unit[0],
                    self.end[1] + moved * unit[1],
                    self.end[2] + moved * unit[2],
                ];
                if !self.calc_path(data, false, highest) {
                    return Update::Detonate;
                }
            }
        }
        let step = self.step as usize;
        let position = self.path[step];
        let update = if data.orient_to_flight_path {
            let direction = if step > 0 {
                let previous = self.path[step - 1];
                normalize([
                    position[0] - previous[0],
                    position[1] - previous[1],
                    position[2] - previous[2],
                ])
            } else {
                // A one-point path has no second point: the original reads past it.
                let next = self.path.get(1).copied().unwrap_or(position);
                normalize([
                    next[0] - position[0],
                    next[1] - position[1],
                    next[2] - position[2],
                ])
            };
            Update::Move {
                position,
                angle: Some(oriented_yaw(direction)),
            }
        } else {
            Update::Move {
                position,
                angle: None,
            }
        };
        self.step += 1;
        update
    }
}
