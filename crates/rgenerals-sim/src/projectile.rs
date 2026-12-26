//! Projectile weapons: the per-weapon projectile parameters, the launch
//! transform (`Weapon::calcProjectileLaunchPosition`) and `DumbProjectileBehavior`'s
//! Bezier flight. Object lifecycle, collision callbacks and damage live in `objects`.
use crate::bezier::Segment;
use crate::matrix::{IDENTITY, Matrix};
use rgenerals_compat::numeric::atan2;
use serde::{Deserialize, Serialize};

type P3 = [f32; 3];

/// `DEFAULT_MAX_LIFESPAN` (10 seconds of logic frames).
pub const DEFAULT_MAX_LIFESPAN: u32 = 300;
/// `WEAPON_COLLIDE_*` (ProjectileCollidesWith).
pub const COLLIDE_ALLIES: u32 = 0x1;
pub const COLLIDE_ENEMIES: u32 = 0x2;
pub const COLLIDE_STRUCTURES: u32 = 0x4;
pub const COLLIDE_SHRUBBERY: u32 = 0x8;
pub const COLLIDE_PROJECTILE: u32 = 0x10;
pub const COLLIDE_WALLS: u32 = 0x20;
pub const COLLIDE_SMALL_MISSILES: u32 = 0x40;
pub const COLLIDE_BALLISTIC_MISSILES: u32 = 0x80;
pub const COLLIDE_CONTROLLED_STRUCTURES: u32 = 0x100;
/// `WEAPON_AFFECTS_*` (RadiusDamageAffects).
pub const AFFECTS_SELF: u32 = 0x1;
pub const AFFECTS_ALLIES: u32 = 0x2;
pub const AFFECTS_ENEMIES: u32 = 0x4;
pub const AFFECTS_NEUTRALS: u32 = 0x8;
/// `SUICIDE`: WEAPON_KILLS_SELF.
pub const AFFECTS_KILLS_SELF: u32 = 0x10;
pub const AFFECTS_NOT_SIMILAR: u32 = 0x20;
pub const AFFECTS_NOT_AIRBORNE: u32 = 0x40;

/// `DumbProjectileBehaviorModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub max_lifespan: u32,
    pub detonate_calls_kill: bool,
    pub orient_to_flight_path: bool,
    /// TumbleRandomly: random pitch, yaw and roll rates at launch, and no
    /// orientation along the flight path.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tumble_randomly: bool,
    pub first_height: f32,
    pub second_height: f32,
    pub first_percent_indent: f32,
    pub second_percent_indent: f32,
    /// FlightPathAdjustDistPerSecond per logic frame.
    pub adjust_per_frame: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garrison_hit_kill: Option<GarrisonHitKill>,
}

/// `GarrisonHitKillCount` riders of `GarrisonHitKillRequiredKindOf` (and none of
/// `GarrisonHitKillForbiddenKindOf`) die when the projectile hits their garrison.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GarrisonHitKill {
    #[serde(default)]
    pub fx: Option<String>,
    pub count: u32,
    pub required: Vec<String>,
    pub forbidden: Vec<String>,
}

/// The projectile half of a `WeaponTemplate`; damage and type stay in `Definitions`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Weapon {
    /// HistoricBonusTime/Count/Radius/Weapon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub historic: Option<Historic>,
    /// `ProjectileDetonationOCL`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detonation_ocl: Option<String>,
    /// ProjectileObject.
    pub template: String,
    /// ProjectileStreamName: the drawing helper object tracking its shots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<String>,
    /// WeaponSpeed per logic frame.
    pub speed: f32,
    /// ScaleWeaponSpeed: MinimumAttackRange, AttackRange and MinWeaponSpeed (per
    /// frame); the launch speed grows from the minimum speed at the minimum range to
    /// WeaponSpeed at the full range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_speed: Option<[f32; 3]>,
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
    /// ShockWaveAmount, ShockWaveRadius and ShockWaveTaperOff, with a positive amount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shock: Option<[f32; 3]>,
    /// `MissileCallsOnDie`: a detonating missile dies (DETONATED) rather than vanishing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub calls_on_die: bool,
}

/// A weapon's historic bonus: `count` detonations within `radius` (2D) and `time`
/// frames of each other fire `weapon` there. `name` keys the weapon template's shared
/// damage history.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Historic {
    pub name: String,
    pub time: u32,
    pub count: i32,
    pub radius: f32,
    pub weapon: String,
}

/// The drawable's pristine launch data for one weapon slot.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LaunchSpec {
    /// `m_projectileOffsetMtx`: the first barrel's launch bone's pristine transform.
    pub bone: Matrix,
    /// With numbered barrels, each barrel's `m_projectileOffsetMtx` in order (identity
    /// for a barrel without its numbered launch bone); empty for one barrel.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub barrels: Vec<Matrix>,
    /// Pristine position of the turret's angle bone (zero when absent).
    pub turret_position: P3,
    /// Pristine position of the turret's pitch bone (zero when absent).
    pub pitch_position: P3,
    pub art_angle: f32,
    pub art_pitch: f32,
}

/// `Weapon::calcProjectileLaunchPosition` for a launcher on a turret. Returns the
/// world transform; its translation is the launch position.
/// `barrel` is `m_curBarrel`; one past the drawable's barrels launches from the first
/// (`getProjectileLaunchOffset`).
pub fn launch_transform(
    object: &Matrix,
    spec: &LaunchSpec,
    barrel: usize,
    turret_angle: f32,
    turret_pitch: f32,
) -> Matrix {
    let mut attach = match spec.barrels.first() {
        Some(&first) => spec.barrels.get(barrel).copied().unwrap_or(first),
        None => spec.bone,
    };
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
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Flight {
    pub launcher: u32,
    /// The launcher's controlling player (the shell's team).
    pub launcher_player: u32,
    pub victim: Option<u32>,
    /// The detonation weapon: projectile parameters plus its damage.
    pub weapon: Weapon,
    pub damage: f32,
    pub damage_type: crate::damage_types::DamageType,
    /// `DeathType` of the weapon (TheDeathNames).
    pub death_type: String,
    /// The launcher's weapon bonus conditions at launch (`m_extraBonusFlags`) and the
    /// weapon's own bonus lines.
    pub bonus_flags: u32,
    pub bonus_set: Option<crate::veterancy::BonusSet>,
    pub lifespan_frame: u32,
    pub path: Vec<P3>,
    pub segments: i32,
    pub speed: f32,
    pub start: P3,
    pub end: P3,
    pub step: i32,
    pub detonated: bool,
    /// OBJECT_STATUS_NO_COLLISIONS, set once a collision callback handled the shell.
    pub no_collisions: bool,
    /// `Object::getLayer`: the bridge layer the shell flies over, else the ground.
    #[serde(default = "ground_layer")]
    pub layer: u8,
    /// The unit flight direction `buildTransformMatrix` last oriented the shell along
    /// (OrientToFlightPath): its yaw and pitch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<P3>,
}
fn ground_layer() -> u8 {
    crate::route::LAYER_GROUND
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

impl Weapon {
    /// `projectileFireAtObjectOrPosition`'s m_flightPathSpeed from the shell at `start`
    /// to the aim point `end` (2D center distance).
    fn launch_speed(&self, start: P3, end: P3) -> f32 {
        let Some([min_range, max_range, min_speed]) = self.scale_speed else {
            return self.speed;
        };
        let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
        let range = (dx * dx + dy * dy).sqrt();
        let ratio = (range - min_range) / (max_range - min_range);
        ratio * (self.speed - min_speed) + min_speed
    }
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
            death_type: "NORMAL".into(),
            bonus_flags: 0,
            bonus_set: None,
            lifespan_frame,
            path: vec![],
            segments: 0,
            speed: weapon.launch_speed(start, end),
            start,
            end,
            step: 0,
            detonated: false,
            layer: crate::route::LAYER_GROUND,
            no_collisions: false,
            heading: None,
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
        let update = if data.orient_to_flight_path && !data.tumble_randomly {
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
            self.heading = Some(direction);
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

/// What `PartitionData::collidesWith` reads of one object: `CollideInfo` plus the
/// geometry heights.
#[derive(Debug, Clone, Copy)]
pub struct Collider {
    pub position: P3,
    pub shape: crate::partition::Shape,
    pub major: f32,
    pub minor: f32,
    pub bounds: Bounds,
    pub angle: f32,
}

type Xy = fn(&Collider, &Collider) -> bool;

/// `rectToFourPoints`.
fn rect_points(a: &Collider) -> [[f32; 2]; 4] {
    let (c, s) = (
        rgenerals_compat::numeric::cos(a.angle),
        rgenerals_compat::numeric::sin(a.angle),
    );
    let exc = a.major * c;
    let eyc = a.minor * c;
    let exs = a.major * s;
    let eys = a.minor * s;
    let [x, y, _] = a.position;
    [
        [x - exc - eys, y + eyc - exs],
        [x + exc - eys, y + eyc + exs],
        [x - exc + eys, y - eyc - exs],
        [x + exc + eys, y - eyc + exs],
    ]
}
/// `testRotatedPointsAgainstRect`: how many of `points` lie inside rectangle `a`.
fn points_in_rect(points: &[[f32; 2]; 4], a: &Collider) -> usize {
    use crate::partition::Shape;
    let major = a.major;
    let minor = if a.shape == Shape::Sphere {
        a.major
    } else {
        a.minor
    };
    let (c, s) = (
        rgenerals_compat::numeric::cos(-a.angle),
        rgenerals_compat::numeric::sin(-a.angle),
    );
    points
        .iter()
        .filter(|p| {
            let ptx = p[0] - a.position[0];
            let pty = p[1] - a.position[1];
            (ptx * c - pty * s).abs() <= major && (ptx * s + pty * c).abs() <= minor
        })
        .count()
}
/// `xy_collideTest_Rect_Rect`.
fn rect_rect(a: &Collider, b: &Collider) -> bool {
    points_in_rect(&rect_points(a), b) + points_in_rect(&rect_points(b), a) > 0
}
/// `xy_collideTest_Rect_Circle`: the circle is tested as a square.
fn rect_circle(a: &Collider, b: &Collider) -> bool {
    let square = Collider {
        minor: b.major,
        ..*b
    };
    rect_rect(a, &square)
}
/// `xy_collideTest_Circle_Rect`.
fn circle_rect(a: &Collider, b: &Collider) -> bool {
    rect_circle(b, a)
}
/// `xy_collideTest_Circle_Circle`.
fn circle_circle(a: &Collider, b: &Collider) -> bool {
    let dx = b.position[0] - a.position[0];
    let dy = b.position[1] - a.position[1];
    let touching = a.major + b.major;
    dx * dx + dy * dy <= touching * touching
}
/// `z_collideTest_Sphere_Nonsphere`.
fn sphere_nonsphere(xy: Xy, a: &Collider, b: &Collider) -> bool {
    let top = b.position[2] + b.bounds.above;
    // Case 1: the sphere's center lies within the non-sphere's z-space.
    if a.position[2] >= b.position[2] && a.position[2] <= top {
        return xy(a, b);
    }
    // Case 2a: below, within a major radius of the bottom.
    let bottom = b.position[2];
    if a.position[2] < bottom && a.position[2] + a.major >= bottom {
        let dz = bottom - a.position[2];
        let slice = Collider {
            position: [a.position[0], a.position[1], bottom],
            major: (a.major * a.major - dz * dz).sqrt(),
            ..*a
        };
        return xy(&slice, b);
    }
    // Case 2b: above, within a major radius of the top.
    if a.position[2] > top && a.position[2] - a.major <= top {
        let dz = a.position[2] - top;
        let slice = Collider {
            position: [a.position[0], a.position[1], top],
            major: (a.major * a.major - dz * dz).sqrt(),
            ..*a
        };
        return xy(&slice, b);
    }
    false
}
/// `PartitionData::collidesWith` (the result only; locations and normals feed
/// physics responses that are not ported). Always `Some`; the option is kept for
/// callers that record unported pairs.
pub fn collides(this: &Collider, that: &Collider) -> Option<bool> {
    use crate::partition::Shape;
    let this_top = this.position[2] + this.bounds.above;
    let this_bottom = this.position[2] - this.bounds.below;
    let that_top = that.position[2] + that.bounds.above;
    let that_bottom = that.position[2] - that.bounds.below;
    if !(this_top >= that_bottom && this_bottom <= that_top) {
        return Some(false);
    }
    Some(match (this.shape, that.shape) {
        (Shape::Sphere, Shape::Sphere) => {
            let d = [
                that.position[0] - this.position[0],
                that.position[1] - this.position[1],
                that.position[2] - this.position[2],
            ];
            let touching = this.major + that.major;
            d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= touching * touching
        }
        (Shape::Sphere, Shape::Cylinder) => sphere_nonsphere(circle_circle, this, that),
        (Shape::Sphere, Shape::Box) => sphere_nonsphere(circle_rect, this, that),
        (Shape::Cylinder, Shape::Sphere) => sphere_nonsphere(circle_circle, that, this),
        (Shape::Box, Shape::Sphere) => sphere_nonsphere(circle_rect, that, this),
        (Shape::Cylinder, Shape::Cylinder) => nonsphere_nonsphere(circle_circle, this, that),
        (Shape::Cylinder, Shape::Box) => nonsphere_nonsphere(circle_rect, this, that),
        (Shape::Box, Shape::Cylinder) => nonsphere_nonsphere(rect_circle, this, that),
        (Shape::Box, Shape::Box) => nonsphere_nonsphere(rect_rect, this, that),
    })
}
/// `z_collideTest_Nonsphere_Nonsphere` (the caller already filtered on z): close
/// centers collide without the 2D test. A cylinder's minor radius is its major.
fn nonsphere_nonsphere(xy: Xy, a: &Collider, b: &Collider) -> bool {
    use crate::partition::Shape;
    let minor = |c: &Collider| {
        if c.shape == Shape::Box {
            c.minor
        } else {
            c.major
        }
    };
    let dx = a.position[0] - b.position[0];
    let dy = a.position[1] - b.position[1];
    let distance_squared = dx * dx + dy * dy;
    let mut min_radius = a.major;
    for r in [minor(a), b.major, minor(b)] {
        if min_radius > r {
            min_radius = r;
        }
    }
    min_radius * min_radius > distance_squared || xy(a, b)
}

/// `WeaponTemplate::shouldProjectileCollideWith` for an object that is not the
/// launcher, its container or the intended victim; the caller supplies the object's
/// relationship to the shell and its kinds.
#[derive(Debug, Clone, Copy, Default)]
pub struct Other {
    pub ally: bool,
    pub enemy: bool,
    pub structure: bool,
    pub controlled_by_shell_player: bool,
    pub shrubbery: bool,
    pub projectile: bool,
    pub wall: bool,
    pub small_missile: bool,
    pub ballistic_missile: bool,
}
pub fn should_collide(mask: u32, other: &Other) -> bool {
    let mut required = 0;
    if other.ally {
        required = COLLIDE_ALLIES;
    } else if other.enemy {
        required = COLLIDE_ENEMIES;
    }
    if other.structure {
        required |= if other.controlled_by_shell_player {
            COLLIDE_CONTROLLED_STRUCTURES
        } else {
            COLLIDE_STRUCTURES
        };
    }
    for (flag, bit) in [
        (other.shrubbery, COLLIDE_SHRUBBERY),
        (other.projectile, COLLIDE_PROJECTILE),
        (other.wall, COLLIDE_WALLS),
        (other.small_missile, COLLIDE_SMALL_MISSILES),
        (other.ballistic_missile, COLLIDE_BALLISTIC_MISSILES),
    ] {
        if flag {
            required |= bit;
        }
    }
    mask & required != 0
}
