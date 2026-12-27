//! Client particle systems for weapons (presentation only, docs/GAME.md#particles):
//! `ParticleSystemManager`, `ParticleSystem` and `Particle` (ParticleSys.cpp), the FXList
//! `ParticleSystem` nugget, and the weapon hooks that start them: a missile's
//! ProjectileExhaust from MissileAIUpdate::doIgnitionState until tossExhaust, the
//! weapon's ProjectileDetonationFX where a projectile detonates, and its FireFX where a
//! projectile leaves the launcher. Nothing here feeds back into the world.
use rgenerals_assets::data::{Catalog, Entry, Value};
use rgenerals_sim::matrix::{IDENTITY, Matrix};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

mod bone_fx;
mod firestorm;
mod hits;
mod models;
pub(crate) mod ropes;
pub(crate) mod special;
mod streams;
pub(crate) mod traces;
mod vehicles;
pub(crate) mod w3d;

const MAX_KEYFRAMES: usize = 8;
/// ParticleSys.h MAX_SIZE_BONUS.
const MAX_SIZE_BONUS: f32 = 50.0;
/// The stock High StaticGameLOD's MaxParticleCount when the catalog has none.
const MAX_PARTICLES: usize = 3000;
/// ParticlePriorityType AREA_EFFECT.
const AREA_EFFECT: u8 = 11;
/// The FXList nuggets `Library::load` reads here; Tracer and ViewShake are in
/// `traces`. FXList's other nuggets (`TheFXListFieldParse`) are not ported.
pub const BONE_FX: &str = "FXListAtBonePos";
pub const PARTICLE_SYSTEM: &str = "ParticleSystem";
pub const LIGHT_PULSE: &str = "LightPulse";
pub const TERRAIN_SCORCH: &str = "TerrainScorch";
pub const SOUND: &str = "Sound";
/// The draw module `stream_draws` reads.
pub const STREAM_DRAW: &str = "W3DProjectileStreamDraw";

/// `ParticleShaderType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Shader {
    Invalid,
    Additive,
    Alpha,
    AlphaTest,
    Multiply,
}
/// `ParticleType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Invalid,
    Particle,
    Drawable,
    Streak,
    VolumeParticle,
    Smudge,
}

/// A `GameClientRandomVariable`: every stock distribution draws uniformly.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Range(pub f32, pub f32);

/// A `ParticleSystemTemplate` (ParticleSystemInfo fields in INI order).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Template {
    pub name: String,
    pub priority: u8,
    pub shader: Shader,
    pub kind: Kind,
    pub texture: String,
    angle_z: Range,
    angular_rate_z: Range,
    angular_damping: Range,
    vel_damping: Range,
    gravity: f32,
    pub slave: Option<String>,
    slave_offset: [f32; 3],
    pub attached: Option<String>,
    lifetime: Range,
    system_lifetime: u32,
    size: Range,
    start_size_rate: Range,
    size_rate: Range,
    size_rate_damping: Range,
    alpha: [(Range, u32); MAX_KEYFRAMES],
    color: [([f32; 3], u32); MAX_KEYFRAMES],
    color_scale: Range,
    burst_delay: Range,
    burst_count: Range,
    initial_delay: Range,
    drift: [f32; 3],
    /// EmissionVelocityType (NONE, ORTHO, SPHERICAL, HEMISPHERICAL, CYLINDRICAL, OUTWARD).
    velocity_type: u8,
    /// The m_emissionVelocity union: ortho x/spherical/hemispherical/radial/outward,
    /// then ortho y/cylindrical normal/outward other, then ortho z.
    velocity: [Range; 3],
    /// EmissionVolumeType (NONE, POINT, LINE, BOX, SPHERE, CYLINDER).
    volume_type: u8,
    /// The m_emissionVolume union: line start (box half size; sphere or cylinder
    /// radius, cylinder length) then line end.
    volume: [f32; 6],
    hollow: bool,
    ground_aligned: bool,
    above_ground_only: bool,
    up_towards_emitter: bool,
    /// WindMotion (NONE, Unused, PingPong, Circular).
    wind: u8,
    wind_change: [f32; 2],
    wind_start: [f32; 2],
    wind_end: [f32; 2],
}
impl Template {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            priority: 1,
            shader: Shader::Invalid,
            kind: Kind::Invalid,
            texture: String::new(),
            angle_z: Range::default(),
            angular_rate_z: Range::default(),
            angular_damping: Range::default(),
            vel_damping: Range::default(),
            gravity: 0.0,
            slave: None,
            slave_offset: [0.0; 3],
            attached: None,
            lifetime: Range::default(),
            system_lifetime: 0,
            size: Range::default(),
            start_size_rate: Range::default(),
            size_rate: Range::default(),
            size_rate_damping: Range::default(),
            alpha: [(Range::default(), 0); MAX_KEYFRAMES],
            color: [([0.0; 3], 0); MAX_KEYFRAMES],
            color_scale: Range::default(),
            burst_delay: Range::default(),
            burst_count: Range::default(),
            initial_delay: Range::default(),
            drift: [0.0; 3],
            velocity_type: 0,
            velocity: [Range::default(); 3],
            volume_type: 0,
            volume: [0.0; 6],
            hollow: false,
            ground_aligned: false,
            above_ground_only: false,
            up_towards_emitter: false,
            wind: 1,
            wind_change: [0.15, 0.45],
            wind_start: [0.0, PI / 4.0],
            wind_end: [TAU - PI / 4.0, TAU],
        }
    }
    /// The ParticleType this port draws nothing for: DRAWABLE, whose particles are
    /// Drawables of the ParticleName template (`ParticleSystem::createParticle`).
    pub(crate) fn unported(&self) -> Option<&'static str> {
        (self.kind == Kind::Drawable).then_some("Type DRAWABLE")
    }
    /// `ParticleSystemTemplate::m_fieldParseTable`, applied in field order so the
    /// emission unions keep the last write.
    pub(crate) fn parse(name: &str, fields: &[Entry]) -> Self {
        let mut t = Self::new(name);
        for e in fields {
            let v = &e.value;
            let range = || {
                let r = reals(v);
                Range(
                    r.first().copied().unwrap_or(0.0),
                    r.get(1).copied().unwrap_or(0.0),
                )
            };
            let real = || reals(v).first().copied().unwrap_or(0.0);
            let coord = || {
                let r = reals(v);
                [0, 1, 2].map(|i| r.get(i).copied().unwrap_or(0.0))
            };
            let flag = || matches!(v, Value::Bool(true));
            let index = || match v {
                Value::Index(i) => *i as u8,
                _ => 0,
            };
            let string = || text(v).filter(|s| !s.is_empty()).map(str::to_owned);
            match e.token.as_str() {
                "Priority" => t.priority = index(),
                "Shader" => {
                    t.shader = match index() {
                        1 => Shader::Additive,
                        2 => Shader::Alpha,
                        3 => Shader::AlphaTest,
                        4 => Shader::Multiply,
                        _ => Shader::Invalid,
                    }
                }
                "Type" => {
                    t.kind = match index() {
                        1 => Kind::Particle,
                        2 => Kind::Drawable,
                        3 => Kind::Streak,
                        4 => Kind::VolumeParticle,
                        5 => Kind::Smudge,
                        _ => Kind::Invalid,
                    }
                }
                "ParticleName" => t.texture = string().unwrap_or_default(),
                "AngleZ" => t.angle_z = range(),
                "AngularRateZ" => t.angular_rate_z = range(),
                "AngularDamping" => t.angular_damping = range(),
                "VelocityDamping" => t.vel_damping = range(),
                "Gravity" => t.gravity = real(),
                "SlaveSystem" => t.slave = string(),
                "SlavePosOffset" => t.slave_offset = coord(),
                "PerParticleAttachedSystem" => t.attached = string(),
                "Lifetime" => t.lifetime = range(),
                "SystemLifetime" => t.system_lifetime = real() as u32,
                "Size" => t.size = range(),
                "StartSizeRate" => t.start_size_rate = range(),
                "SizeRate" => t.size_rate = range(),
                "SizeRateDamping" => t.size_rate_damping = range(),
                token if keyframe(token, "Alpha").is_some() => {
                    let i = keyframe(token, "Alpha").unwrap();
                    {
                        let r = reals(v);
                        let at = |k: usize| r.get(k).copied().unwrap_or(0.0);
                        t.alpha[i - 1] = (Range(at(0), at(1)), at(2) as u32);
                    }
                }
                token if keyframe(token, "Color").is_some() => {
                    let i = keyframe(token, "Color").unwrap();
                    {
                        let r = reals(v);
                        let at = |k: usize| r.get(k).copied().unwrap_or(0.0);
                        t.color[i - 1] =
                            ([at(0) / 255.0, at(1) / 255.0, at(2) / 255.0], at(3) as u32);
                    }
                }
                "ColorScale" => t.color_scale = range(),
                "BurstDelay" => t.burst_delay = range(),
                "BurstCount" => t.burst_count = range(),
                "InitialDelay" => t.initial_delay = range(),
                "DriftVelocity" => t.drift = coord(),
                "VelocityType" => t.velocity_type = index(),
                "VelOrthoX"
                | "VelSpherical"
                | "VelHemispherical"
                | "VelCylindricalRadial"
                | "VelOutward" => t.velocity[0] = range(),
                "VelOrthoY" | "VelCylindricalNormal" | "VelOutwardOther" => t.velocity[1] = range(),
                "VelOrthoZ" => t.velocity[2] = range(),
                "VolumeType" => t.volume_type = index(),
                "VolLineStart" | "VolBoxHalfSize" => t.volume[..3].copy_from_slice(&coord()),
                "VolLineEnd" => t.volume[3..].copy_from_slice(&coord()),
                "VolSphereRadius" | "VolCylinderRadius" => t.volume[0] = real(),
                "VolCylinderLength" => t.volume[1] = real(),
                "IsHollow" => t.hollow = flag(),
                "IsGroundAligned" => t.ground_aligned = flag(),
                "IsEmitAboveGroundOnly" => t.above_ground_only = flag(),
                "IsParticleUpTowardsEmitter" => t.up_towards_emitter = flag(),
                "WindMotion" => t.wind = index(),
                "WindAngleChangeMin" => t.wind_change[0] = real(),
                "WindAngleChangeMax" => t.wind_change[1] = real(),
                "WindPingPongStartAngleMin" => t.wind_start[0] = real(),
                "WindPingPongStartAngleMax" => t.wind_start[1] = real(),
                "WindPingPongEndAngleMin" => t.wind_end[0] = real(),
                "WindPingPongEndAngleMax" => t.wind_end[1] = real(),
                _ => {}
            }
        }
        t
    }
}

/// `ParticleSystemFXNugget`.
#[derive(Debug, Clone, PartialEq)]
pub struct Nugget {
    pub name: String,
    count: i32,
    offset: [f32; 3],
    radius: Range,
    height: Range,
    /// InitialDelay in msec (-1: keep the system's own).
    delay: Range,
    rotate: [f32; 3],
    orient: bool,
    attach: bool,
    ground: bool,
    ricochet: bool,
    callers_radius: bool,
}
impl Nugget {
    fn parse(fields: &[Entry]) -> Option<Self> {
        let mut n = Nugget {
            name: String::new(),
            count: 1,
            offset: [0.0; 3],
            radius: Range::default(),
            height: Range::default(),
            delay: Range(-1.0, -1.0),
            rotate: [0.0; 3],
            orient: false,
            attach: false,
            ground: false,
            ricochet: false,
            callers_radius: false,
        };
        for e in fields {
            let r = reals(&e.value);
            let at = |k: usize| r.get(k).copied().unwrap_or(0.0);
            let flag = matches!(e.value, Value::Bool(true));
            match e.token.as_str() {
                "Name" => n.name = text(&e.value).unwrap_or_default().to_owned(),
                "Count" => n.count = at(0) as i32,
                "Offset" => n.offset = [at(0), at(1), at(2)],
                "Radius" => n.radius = Range(at(0), at(1)),
                "Height" => n.height = Range(at(0), at(1)),
                "InitialDelay" => n.delay = Range(at(0), at(1)),
                // INI::parseAngleReal: degrees in the file.
                "RotateX" => n.rotate[0] = at(0).to_radians(),
                "RotateY" => n.rotate[1] = at(0).to_radians(),
                "RotateZ" => n.rotate[2] = at(0).to_radians(),
                "OrientToObject" => n.orient = flag,
                "AttachToObject" => n.attach = flag,
                "CreateAtGroundHeight" => n.ground = flag,
                "Ricochet" => n.ricochet = flag,
                "UseCallersRadius" => n.callers_radius = flag,
                _ => {}
            }
        }
        (!n.name.is_empty()).then_some(n)
    }
}

/// A weapon's client effects per veterancy level (parseAllVetLevels / parsePerVetLevel).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WeaponFx {
    pub exhaust: [Option<String>; 4],
    pub detonation: [Option<String>; 4],
    pub fire: [Option<String>; 4],
    /// `isContactWeapon`: AttackRange less a quarter cell under one cell.
    pub contact: bool,
    pub speed: f32,
    pub radius: f32,
    pub play_stealthed: bool,
    /// SuspendFXDelay in frames.
    pub suspend: u32,
}

/// One TransitionDamageFX slot (`FXDamageFXListInfo` or `FXDamageParticleSystemInfo`).
#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    /// The BodyDamageType it plays on entering (1 DAMAGED .. 3 RUBBLE).
    pub state: u8,
    /// A `PSys:` particle system kept attached while in the state, else an `FXList:`.
    pub system: bool,
    pub name: String,
    /// `getLocalEffectPos` candidates: the bone, the numbered random bones, or the Loc.
    pub at: Vec<[f32; 3]>,
    pub bone: Option<(String, bool)>,
    pub types: u64,
}
impl Transition {
    /// `parseFXLocInfo` and the `FXList:`/`PSys:` name, against the model's pristine
    /// bones (a missing bone falls back to the Loc, 0 0 0).
    fn parse(
        slot: &str,
        value: &Value,
        bones: &mut dyn FnMut() -> Vec<(String, [f32; 3])>,
    ) -> Option<Self> {
        let (state, rest) = [("Damaged", 1), ("ReallyDamaged", 2), ("Rubble", 3)]
            .iter()
            .find_map(|(p, n)| Some((*n, slot.strip_prefix(p)?)))?;
        let system = if rest.starts_with("ParticleSystem") {
            true
        } else if rest.starts_with("FXList") {
            false
        } else {
            return None;
        };
        let joined = tokens(value).join(" ");
        let t: Vec<&str> = joined
            .split([' ', ':', '=', '\t'])
            .filter(|t| !t.is_empty())
            .collect();
        let mut at = vec![[0.0; 3]];
        let mut attachment = None;
        let mut i = 0;
        if t.first()?.eq_ignore_ascii_case("bone") {
            let bone = t.get(1)?.to_ascii_lowercase();
            let random = t.get(3).is_some_and(|v| v.eq_ignore_ascii_case("yes"));
            attachment = Some((bone.clone(), random));
            let bones = bones();
            let find = |n: &str| bones.iter().find(|(b, _)| b == n).map(|(_, p)| *p);
            let found: Vec<[f32; 3]> = if random {
                (1..=99)
                    .map_while(|n| find(&format!("{bone}{n:02}")))
                    .take(32)
                    .collect()
            } else {
                find(&bone).into_iter().collect()
            };
            if !found.is_empty() {
                at = found;
            }
            i = 4;
        } else if t.first()?.eq_ignore_ascii_case("loc") {
            let real = |n: usize| t.get(n).and_then(|v| v.parse().ok()).unwrap_or(0.0);
            at = vec![[real(2), real(4), real(6)]];
            i = 7;
        }
        let name = t.get(i + 1)?.to_string();
        Some(Transition {
            state,
            system,
            name,
            at,
            bone: attachment,
            types: u64::MAX,
        })
    }
}

/// One W3DModelDraw condition state's `ParticleSysBone` systems: the condition sets
/// (its own and `AliasConditionState`s) and each system at its pristine bone.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoneState {
    pub yes: Vec<Vec<String>>,
    /// System name, bone position and the bone's Z rotation.
    pub systems: Vec<(String, [f32; 3], f32)>,
}
/// Pristine bone transforms (rows of a 3x4 matrix) by lowercase name.
type Bones = Vec<(String, [[f32; 4]; 3])>;
/// A condition state's model and its `ParticleSysBone` (bone, system) entries.
type StateSpec = (Option<String>, Vec<(String, String)>);
/// One draw module's condition states with `IgnoreConditionStates`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoneDraw {
    pub ignore: Vec<String>,
    pub states: Vec<BoneState>,
}
impl BoneDraw {
    /// `W3DModelDrawModuleData::parseConditionState`: a normal state starts as a copy
    /// of the DefaultConditionState; bones come from the state's model.
    fn parse(fields: &[Entry], bones: &mut dyn FnMut(&str) -> Bones) -> Self {
        let mut draw = BoneDraw::default();
        let mut default: Option<StateSpec> = None;
        let mut resolve = |model: &Option<String>, list: &[(String, String)]| {
            let bones = model.as_deref().map(&mut *bones).unwrap_or_default();
            list.iter()
                .map(|(bone, name)| {
                    let b = bone.to_ascii_lowercase();
                    let (pos, rot) = bones
                        .iter()
                        .find(|(n, _)| *n == b)
                        .map_or(([0.0; 3], 0.0), |(_, m)| {
                            ([m[0][3], m[1][3], m[2][3]], m[1][0].atan2(m[0][0]))
                        });
                    (name.clone(), pos, rot)
                })
                .collect()
        };
        for e in fields {
            let names = |args: &[String]| -> Vec<String> {
                args.iter()
                    .map(|a| a.to_ascii_uppercase())
                    .filter(|a| a != "NONE")
                    .collect()
            };
            match (e.token.as_str(), &e.value) {
                ("IgnoreConditionStates", v) => draw.ignore = names(&tokens(v)),
                ("AliasConditionState", v) => {
                    if let Some(last) = draw.states.last_mut() {
                        last.yes.push(names(&tokens(v)));
                    }
                }
                (
                    token @ ("DefaultConditionState" | "ConditionState"),
                    Value::Block { args, fields },
                ) => {
                    let is_default = token == "DefaultConditionState";
                    let (mut model, mut list) = match (&default, is_default) {
                        (Some(d), false) => d.clone(),
                        _ => (None, vec![]),
                    };
                    for f in fields {
                        match f.token.as_str() {
                            "Model" => model = text(&f.value).map(str::to_owned),
                            "ParticleSysBone" => {
                                let t = tokens(&f.value);
                                if let (Some(bone), Some(name)) = (t.first(), t.get(1)) {
                                    list.push((bone.clone(), name.clone()));
                                }
                            }
                            _ => {}
                        }
                    }
                    if is_default {
                        default = Some((model.clone(), list.clone()));
                    }
                    let systems = resolve(&model, &list);
                    draw.states.push(BoneState {
                        yes: vec![if is_default { vec![] } else { names(args) }],
                        systems,
                    });
                }
                _ => {}
            }
        }
        draw
    }
    /// `SparseMatchFinder::findBestInfoSlow`: most matching yes bits, then fewest
    /// extraneous ones; the first state wins ties.
    pub fn best(&self, flags: &[&str]) -> Option<usize> {
        let flags: Vec<&str> = flags
            .iter()
            .copied()
            .filter(|f| !self.ignore.iter().any(|i| i == f))
            .collect();
        let mut best = None;
        let (mut best_yes, mut best_extra) = (0, 999);
        for (i, state) in self.states.iter().enumerate() {
            for yes in state.yes.iter().rev() {
                let matched = yes.iter().filter(|y| flags.contains(&y.as_str())).count();
                let extra = yes.len() - matched;
                if matched > best_yes || (matched >= best_yes && extra < best_extra) {
                    best = Some(i);
                    best_yes = matched;
                    best_extra = extra;
                }
            }
        }
        best
    }
}

/// A turret's pristine pivot transforms (rows of 3x4) and art angles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TurretPivots {
    pub angle: Option<[[f32; 4]; 3]>,
    pub pitch: Option<[[f32; 4]; 3]>,
    pub art_angle: f32,
    pub art_pitch: f32,
}
impl TurretPivots {
    /// A model-space point on the turret after `Control_Bone`: the pitch pivot's
    /// Rotate_Y(-(pitch + art)), then the turret's Rotate_Z(angle + art), each about
    /// its pivot (P * R * P^-1).
    pub fn apply(&self, p: [f32; 3], angle: f32, pitch: f32) -> [f32; 3] {
        let about = |m: &[[f32; 4]; 3], p: [f32; 3], r: &dyn Fn([f32; 3]) -> [f32; 3]| {
            let d = [p[0] - m[0][3], p[1] - m[1][3], p[2] - m[2][3]];
            // Into the pivot frame (R^T d), rotate, and back (R x + t).
            let local: [f32; 3] =
                std::array::from_fn(|j| m[0][j] * d[0] + m[1][j] * d[1] + m[2][j] * d[2]);
            let q = r(local);
            std::array::from_fn(|i| m[i][0] * q[0] + m[i][1] * q[1] + m[i][2] * q[2] + m[i][3])
        };
        let mut p = p;
        if let Some(m) = &self.pitch {
            let (s, c) = (-(pitch + self.art_pitch)).sin_cos();
            p = about(m, p, &|v| [c * v[0] + s * v[2], v[1], -s * v[0] + c * v[2]]);
        }
        if let Some(m) = &self.angle {
            let (s, c) = (angle + self.art_angle).sin_cos();
            p = about(m, p, &|v| [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]]);
        }
        p
    }
}

/// The stock particle templates, FX lists and weapon effects.
#[derive(Debug, Default)]
pub struct Library {
    pub templates: HashMap<String, Arc<Template>>,
    pub fx: HashMap<String, Vec<Nugget>>,
    /// Per FXList: its LightPulse nuggets.
    pub pulses: HashMap<String, Vec<crate::light::Pulse>>,
    /// Per FXList: its TerrainScorch nuggets.
    pub scorches: HashMap<String, Vec<crate::scorch::Nugget>>,
    /// Per FXList: its Sound nuggets' event names (SoundFXNugget).
    pub sounds: HashMap<String, Vec<String>>,
    pub weapons: HashMap<String, WeaponFx>,
    traces: HashMap<String, Vec<traces::Data>>,
    shakes: HashMap<String, Vec<usize>>,
    bone_fx: HashMap<String, Vec<(String, String)>>,
    shake: traces::ShakeData,
    special: special::Library,
    hits: hits::Library,
    /// Per ThingTemplate index and weapon set: the weapon of each slot.
    pub slots: Vec<Vec<[Option<String>; 3]>>,
    /// Per ThingTemplate index and slot: the pristine `WeaponFireFXBone` of each barrel
    /// (`validateWeaponBarrelInfo`: numbered bones 01.., a barrel without its own
    /// keeping the previous one, else the unadorned bone) of the default state.
    pub fire_bones: Vec<[Vec<[f32; 3]>; 3]>,
    /// Per ThingTemplate index: the pristine turret and turret pitch pivots with
    /// the art angles, which the drawn turret turns about.
    pub turrets: Vec<Option<TurretPivots>>,
    /// Per ThingTemplate index: MissileAIUpdate's IgnitionFX.
    pub ignition: Vec<Option<String>>,
    /// Per ThingTemplate index: the upgrade that sets POWER_PLANT_UPGRADED.
    /// Per ThingTemplate index: its draw modules with ParticleSysBone systems.
    pub bone_draws: Vec<Vec<BoneDraw>>,
    /// Per ThingTemplate index: its TransitionDamageFX slots in module, slot and
    /// FX-before-PSys order.
    pub transitions: Vec<Vec<Transition>>,
    /// Per ThingTemplate index: its BoneFXUpdate slots (the first module's).
    pub bone_fx_updates: Vec<bone_fx::Spec>,
    /// Per ThingTemplate index: its W3DProjectileStreamDraw.
    pub stream_draws: Vec<Option<streams::StreamDraw>>,
    /// Per ThingTemplate index: its FirestormDynamicGeometryInfoUpdate effects.
    pub firestorms: Vec<Option<firestorm::Spec>>,
    /// Per ThingTemplate index: its ChinookAIUpdate RotorWashParticleSystem.
    pub rotor_washes: Vec<Option<String>>,
    /// Per ThingTemplate index: its SlavedUpdate RepairWeldingSys and the default
    /// model's pristine RepairWeldingFXBone (zero when missing).
    pub weldings: Vec<Option<(String, [f32; 3])>>,
    /// Per ThingTemplate index: StealthDetectorUpdate's IRParticleSysName,
    /// IRBrightParticleSysName, IRBeaconParticleSysName and IRGridParticleSysName,
    /// and the default model's pristine IRParticleSysBone.
    pub detectors: Vec<Option<([String; 4], [f32; 3])>>,
    /// GameData's AutoFireParticle{Small,Medium,Large}, AutoSmokeParticle{Small,
    /// Medium,Large} and AutoAflameParticle Prefix (lowercase), System and Max.
    pub body: [(String, String, i32); 7],
    /// The map's weather (`TheSnowManager`).
    pub snow: crate::snow::Snow,
    max_particles: usize,
    /// GameData MaxFieldParticleCount.
    max_field: u32,
    /// GameLOD.ini's DynamicGameLOD Low, Medium, High and VeryHigh.
    pub dynamic_lods: [DynamicLod; 4],
}

/// One `DynamicGameLODInfo`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicLod {
    pub min_fps: i32,
    pub skip_mask: u32,
    /// MinParticlePriority and MinParticleSkipPriority.
    pub min_priority: u8,
    pub min_skip_priority: u8,
}
impl Default for DynamicLod {
    /// `DynamicGameLODInfo`'s constructor.
    fn default() -> Self {
        Self {
            min_fps: 0,
            skip_mask: 0,
            min_priority: 1,
            min_skip_priority: 1,
        }
    }
}
/// DYNAMIC_GAME_LOD_VERY_HIGH.
pub const VERY_HIGH: usize = 3;
impl Library {
    /// `GameLODManager::findDynamicLODLevel`: the highest level whose MinimumFPS is
    /// under the whole average frame rate.
    pub fn find_dynamic_lod(&self, average_fps: f32) -> usize {
        let fps = average_fps as i32;
        (0..=VERY_HIGH)
            .rev()
            .find(|&i| self.dynamic_lods[i].min_fps < fps)
            .unwrap_or(0)
    }
}
impl Library {
    pub fn load(
        catalog: &Catalog,
        templates: &[rgenerals_sim::objects::ThingTemplate],
        vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    ) -> Self {
        let mut lib = Library {
            max_particles: catalog
                .definitions("StaticGameLOD", "High")
                .last()
                .and_then(|b| last(&b.fields, "MaxParticleCount"))
                .and_then(|v| reals(v).first().copied())
                .map_or(MAX_PARTICLES, |n| n as usize),
            dynamic_lods: ["Low", "Medium", "High", "VeryHigh"].map(|name| {
                let mut lod = DynamicLod::default();
                for e in catalog
                    .definitions("DynamicGameLOD", name)
                    .into_iter()
                    .flat_map(|b| &b.fields)
                {
                    let number = reals(&e.value).first().copied().unwrap_or(0.0);
                    match (e.token.as_str(), &e.value) {
                        ("MinimumFPS", _) => lod.min_fps = number as i32,
                        ("ParticleSkipMask", _) => lod.skip_mask = number as u32,
                        ("MinParticlePriority", &Value::Index(i)) => lod.min_priority = i as u8,
                        ("MinParticleSkipPriority", &Value::Index(i)) => {
                            lod.min_skip_priority = i as u8
                        }
                        _ => {}
                    }
                }
                lod
            }),
            max_field: (catalog.of_kind("GameData").flat_map(|b| &b.fields))
                .filter(|e| e.token == "MaxFieldParticleCount")
                .last()
                .and_then(|e| reals(&e.value).first().copied())
                .map_or(30, |n| n as u32),
            ..Default::default()
        };
        for b in catalog.of_kind("GameData") {
            let names = [
                [
                    "AutoFireParticleSmallPrefix",
                    "AutoFireParticleSmallSystem",
                    "AutoFireParticleSmallMax",
                ],
                [
                    "AutoFireParticleMediumPrefix",
                    "AutoFireParticleMediumSystem",
                    "AutoFireParticleMediumMax",
                ],
                [
                    "AutoFireParticleLargePrefix",
                    "AutoFireParticleLargeSystem",
                    "AutoFireParticleLargeMax",
                ],
                [
                    "AutoSmokeParticleSmallPrefix",
                    "AutoSmokeParticleSmallSystem",
                    "AutoSmokeParticleSmallMax",
                ],
                [
                    "AutoSmokeParticleMediumPrefix",
                    "AutoSmokeParticleMediumSystem",
                    "AutoSmokeParticleMediumMax",
                ],
                [
                    "AutoSmokeParticleLargePrefix",
                    "AutoSmokeParticleLargeSystem",
                    "AutoSmokeParticleLargeMax",
                ],
                [
                    "AutoAflameParticlePrefix",
                    "AutoAflameParticleSystem",
                    "AutoAflameParticleMax",
                ],
            ];
            for (slot, [prefix, system, max]) in lib.body.iter_mut().zip(names) {
                if let Some(v) = last(&b.fields, prefix).and_then(text) {
                    slot.0 = v.to_ascii_lowercase();
                }
                if let Some(v) = last(&b.fields, system).and_then(text) {
                    slot.1 = v.to_owned();
                }
                if let Some(&n) = last(&b.fields, max)
                    .map(reals)
                    .as_deref()
                    .and_then(<[f32]>::first)
                {
                    slot.2 = n as i32;
                }
            }
        }
        for block in catalog.of_kind("ParticleSystem") {
            let t = Template::parse(block.name(), &block.fields);
            lib.templates.insert(block.name().to_owned(), Arc::new(t));
        }
        lib.shake = traces::ShakeData::parse(catalog);
        lib.snow = crate::snow::Snow::new(crate::snow::Weather::parse(catalog));
        lib.special = special::Library::load(catalog, templates, vfs);
        lib.hits = hits::Library::load(catalog, templates);
        for block in catalog.of_kind("FXList") {
            lib.bone_fx.insert(
                block.name().to_owned(),
                block
                    .fields
                    .iter()
                    .filter(|e| e.token == BONE_FX)
                    .filter_map(|e| {
                        let Value::Block { fields, .. } = &e.value else {
                            return None;
                        };
                        Some((
                            last(fields, "FX").and_then(text)?.to_owned(),
                            last(fields, "BoneName")
                                .and_then(text)?
                                .to_ascii_lowercase(),
                        ))
                    })
                    .collect(),
            );
            lib.traces
                .insert(block.name().to_owned(), traces::Data::parse(&block.fields));
            lib.shakes
                .insert(block.name().to_owned(), traces::shakes(&block.fields));
            let nuggets = block
                .fields
                .iter()
                .filter(|e| e.token == PARTICLE_SYSTEM)
                .filter_map(|e| match &e.value {
                    Value::Block { fields, .. } => Nugget::parse(fields),
                    _ => None,
                })
                .collect();
            lib.fx.insert(block.name().to_owned(), nuggets);
            let pulses: Vec<_> = block
                .fields
                .iter()
                .filter(|e| e.token == LIGHT_PULSE)
                .filter_map(|e| match &e.value {
                    Value::Block { fields, .. } => Some(crate::light::Pulse::parse(fields)),
                    _ => None,
                })
                .collect();
            if !pulses.is_empty() {
                lib.pulses.insert(block.name().to_owned(), pulses);
            }
            let scorches: Vec<_> = block
                .fields
                .iter()
                .filter(|e| e.token == TERRAIN_SCORCH)
                .filter_map(|e| match &e.value {
                    Value::Block { fields, .. } => Some(crate::scorch::Nugget::parse(fields)),
                    _ => None,
                })
                .collect();
            if !scorches.is_empty() {
                lib.scorches.insert(block.name().to_owned(), scorches);
            }
            let sounds: Vec<_> = block
                .fields
                .iter()
                .filter(|e| e.token == SOUND)
                .filter_map(|e| match &e.value {
                    Value::Block { fields, .. } => {
                        crate::audio::sound(crate::audio::last(fields, "Name"))
                    }
                    _ => None,
                })
                .collect();
            if !sounds.is_empty() {
                lib.sounds.insert(block.name().to_owned(), sounds);
            }
        }
        for block in catalog.of_kind("Weapon") {
            let mut fx = WeaponFx::default();
            for e in &block.fields {
                let all = |slot: &mut [Option<String>; 4]| {
                    let name = text(&e.value).filter(|s| !s.eq_ignore_ascii_case("None"));
                    *slot = [0; 4].map(|_| name.map(str::to_owned));
                };
                let per = |slot: &mut [Option<String>; 4]| {
                    let t = tokens(&e.value);
                    let level = ["REGULAR", "VETERAN", "ELITE", "HEROIC"]
                        .iter()
                        .position(|l| t.first().is_some_and(|f| f.eq_ignore_ascii_case(l)));
                    if let (Some(level), Some(name)) = (level, t.get(1)) {
                        slot[level] =
                            Some(name.clone()).filter(|s| !s.eq_ignore_ascii_case("None"));
                    }
                };
                match e.token.as_str() {
                    "ProjectileExhaust" => all(&mut fx.exhaust),
                    "VeterancyProjectileExhaust" => per(&mut fx.exhaust),
                    "ProjectileDetonationFX" => all(&mut fx.detonation),
                    "VeterancyProjectileDetonationFX" => per(&mut fx.detonation),
                    "FireFX" => all(&mut fx.fire),
                    "VeterancyFireFX" => per(&mut fx.fire),
                    "PrimaryDamageRadius" => {
                        fx.radius = reals(&e.value).first().copied().unwrap_or(0.0)
                    }
                    "PlayFXWhenStealthed" => {
                        fx.play_stealthed = matches!(e.value, Value::Bool(true))
                    }
                    "SuspendFXDelay" => {
                        fx.suspend = match e.value {
                            Value::UInt(v) => v,
                            _ => 0,
                        }
                    }
                    "WeaponSpeed" => fx.speed = reals(&e.value).first().copied().unwrap_or(0.0),
                    "AttackRange" => {
                        fx.contact = reals(&e.value).first().is_some_and(|r| r - 2.5 < 10.0)
                    }
                    _ => {}
                }
            }
            lib.weapons.insert(block.name().to_owned(), fx);
        }
        let things = rgenerals_assets::data::Things::build(catalog).ok();
        lib.ignition = templates
            .iter()
            .map(|t| {
                let thing = things.as_ref()?.get(&t.name)?;
                let module = thing
                    .behaviors
                    .iter()
                    .find(|m| m.module.name == "MissileAIUpdate")?;
                last(&module.module.fields, "IgnitionFX")
                    .and_then(text)
                    .map(str::to_owned)
            })
            .collect();
        let mut models: HashMap<String, Bones> = HashMap::new();
        lib.bone_draws = templates
            .iter()
            .map(|t| {
                let Some(thing) = things.as_ref().and_then(|th| th.get(&t.name)) else {
                    return vec![];
                };
                thing
                    .draws
                    .iter()
                    .filter(|d| {
                        d.module.fields.iter().any(|e| match &e.value {
                            Value::Block { fields, .. } => {
                                fields.iter().any(|f| f.token == "ParticleSysBone")
                            }
                            _ => false,
                        })
                    })
                    .map(|d| {
                        BoneDraw::parse(&d.module.fields, &mut |model| {
                            let key = model.to_ascii_lowercase();
                            models
                                .entry(key.clone())
                                .or_insert_with(|| {
                                    rgenerals_assets::w3d::pristine_bone_transforms(
                                        vfs,
                                        &format!("art/w3d/{key}.w3d"),
                                    )
                                    .map(|b| {
                                        b.into_iter()
                                            .map(|(n, m)| (n, [m[0], m[1], m[2]]))
                                            .collect()
                                    })
                                    .unwrap_or_default()
                                })
                                .clone()
                        })
                    })
                    .collect()
            })
            .collect();
        lib.fire_bones = templates
            .iter()
            .map(|t| {
                let mut out: [Vec<[f32; 3]>; 3] = Default::default();
                let Some(thing) = things.as_ref().and_then(|th| th.get(&t.name)) else {
                    return out;
                };
                let entries: Vec<&Entry> = thing
                    .draws
                    .iter()
                    .flat_map(|d| {
                        d.module.fields.iter().flat_map(|e| match &e.value {
                            Value::Block { fields, .. }
                                if e.token.eq_ignore_ascii_case("DefaultConditionState") =>
                            {
                                fields.iter().collect::<Vec<_>>()
                            }
                            _ => vec![e],
                        })
                    })
                    .filter(|e| e.token == "WeaponFireFXBone")
                    .collect();
                if entries.is_empty() {
                    return out;
                }
                let bones = t
                    .draw
                    .as_ref()
                    .and_then(|d| {
                        rgenerals_assets::w3d::pristine_bones(
                            vfs,
                            &format!("art/w3d/{}.w3d", d.model.to_ascii_lowercase()),
                        )
                        .ok()
                    })
                    .unwrap_or_default();
                let find = |n: &str| bones.iter().find(|(b, _)| b == n).map(|(_, p)| *p);
                for e in entries {
                    let t = tokens(&e.value);
                    let slot = ["PRIMARY", "SECONDARY", "TERTIARY"]
                        .iter()
                        .position(|s| t.first().is_some_and(|f| f.eq_ignore_ascii_case(s)));
                    if let (Some(slot), Some(bone)) = (slot, t.get(1)) {
                        let bone = bone.to_ascii_lowercase();
                        let mut list: Vec<[f32; 3]> = (1..=99)
                            .map_while(|i| find(&format!("{bone}{i:02}")))
                            .collect();
                        if list.is_empty() {
                            list.extend(find(&bone));
                        }
                        out[slot] = list;
                    }
                }
                out
            })
            .collect();
        lib.turrets = templates
            .iter()
            .map(|t| {
                let draw = t.draw.as_ref()?;
                let turret = draw.turret.as_ref()?;
                let bones = rgenerals_assets::w3d::pristine_bone_transforms(
                    vfs,
                    &format!("art/w3d/{}.w3d", draw.model.to_ascii_lowercase()),
                )
                .ok()?;
                let find = |b: &Option<String>| {
                    let b = b.as_ref()?.to_ascii_lowercase();
                    bones
                        .iter()
                        .find(|(n, _)| *n == b)
                        .map(|(_, m)| [m[0], m[1], m[2]])
                };
                Some(TurretPivots {
                    angle: find(&turret.angle_bone),
                    pitch: find(&turret.pitch_bone),
                    art_angle: turret.art_angle,
                    art_pitch: turret.art_pitch,
                })
            })
            .collect();
        lib.transitions = templates
            .iter()
            .map(|t| {
                let Some(thing) = things.as_ref().and_then(|th| th.get(&t.name)) else {
                    return vec![];
                };
                let mut cache = None;
                let mut bones = || {
                    cache
                        .get_or_insert_with(|| {
                            t.draw
                                .as_ref()
                                .and_then(|d| {
                                    rgenerals_assets::w3d::pristine_bones(
                                        vfs,
                                        &format!("art/w3d/{}.w3d", d.model.to_ascii_lowercase()),
                                    )
                                    .ok()
                                })
                                .unwrap_or_default()
                        })
                        .clone()
                };
                let mut slots = vec![];
                for (m, module) in thing
                    .behaviors
                    .iter()
                    .filter(|m| m.module.name == "TransitionDamageFX")
                    .enumerate()
                {
                    let mask = |name| type_mask(&module.module.fields, name);
                    let fx_types = mask("DamageFXTypes");
                    let particle_types = mask("DamageParticleTypes");
                    for e in &module.module.fields {
                        let digits = e.token.trim_start_matches(|c: char| !c.is_ascii_digit());
                        let Ok(n) = digits.parse::<usize>() else {
                            continue;
                        };
                        if let Some(mut tr) = Transition::parse(&e.token, &e.value, &mut bones) {
                            tr.types = if tr.system { particle_types } else { fx_types };
                            slots.push(((m, n, tr.system), tr));
                        }
                    }
                }
                slots.sort_by_key(|(k, _)| *k);
                slots.into_iter().map(|(_, t)| t).collect()
            })
            .collect();
        lib.bone_fx_updates = templates
            .iter()
            .map(|t| {
                let Some(module) =
                    things
                        .as_ref()
                        .and_then(|th| th.get(&t.name))
                        .and_then(|thing| {
                            thing
                                .behaviors
                                .iter()
                                .find(|m| m.module.name == "BoneFXUpdate")
                        })
                else {
                    return Default::default();
                };
                // resolveBoneLocations at the first play in a state: the model of the
                // ConditionState whose flags are that body damage state.
                let mut bones = |state: usize| {
                    let Some(d) = t.draw.as_ref() else {
                        return vec![];
                    };
                    let flag = ["", "DAMAGED", "REALLYDAMAGED", "RUBBLE"][state];
                    let model = d
                        .condition_models
                        .iter()
                        .find(|c| {
                            c.flags.iter().any(|f| {
                                f.iter()
                                    .filter(|f| *f != "NONE")
                                    .eq(std::iter::once(&flag.to_owned()).filter(|f| !f.is_empty()))
                            })
                        })
                        .map_or(&d.model, |c| &c.model);
                    rgenerals_assets::w3d::pristine_bones(
                        vfs,
                        &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
                    )
                    .unwrap_or_default()
                };
                bone_fx::Spec::parse(&module.module.fields, &mut bones)
            })
            .collect();
        lib.firestorms = templates
            .iter()
            .map(|t| {
                let thing = things.as_ref()?.get(&t.name)?;
                let m = thing
                    .behaviors
                    .iter()
                    .find(|m| m.module.name == "FirestormDynamicGeometryInfoUpdate")?;
                Some(firestorm::Spec::parse(&m.module.fields))
            })
            .collect();
        lib.rotor_washes = templates
            .iter()
            .map(|t| {
                let thing = things.as_ref()?.get(&t.name)?;
                let m = thing
                    .behaviors
                    .iter()
                    .find(|m| m.module.name == "ChinookAIUpdate")?;
                last(&m.module.fields, "RotorWashParticleSystem")
                    .and_then(text)
                    .map(str::to_owned)
            })
            .collect();
        lib.detectors = templates
            .iter()
            .map(|t| {
                let thing = things.as_ref()?.get(&t.name)?;
                let m = thing
                    .behaviors
                    .iter()
                    .find(|m| m.module.name == "StealthDetectorUpdate")?;
                let fields = &m.module.fields;
                let name = |n: &str| {
                    last(fields, n)
                        .and_then(text)
                        .filter(|n| !n.eq_ignore_ascii_case("None"))
                        .unwrap_or_default()
                        .to_owned()
                };
                let names = [
                    "IRParticleSysName",
                    "IRBrightParticleSysName",
                    "IRBeaconParticleSysName",
                    "IRGridParticleSysName",
                ]
                .map(name);
                if names.iter().all(String::is_empty) {
                    return None;
                }
                // getPristineBonePositions leaves its default when the bone is missing.
                let bone = name("IRParticleSysBone");
                let offset = t
                    .draw
                    .as_ref()
                    .filter(|_| !bone.is_empty())
                    .and_then(|d| {
                        let path = format!("art/w3d/{}.w3d", d.model.to_ascii_lowercase());
                        let bones = rgenerals_assets::w3d::pristine_bones(vfs, &path).ok()?;
                        bones
                            .into_iter()
                            .find(|(n, _)| n.eq_ignore_ascii_case(&bone))
                            .map(|(_, at)| at)
                    })
                    .unwrap_or([-1.66, 5.5, 15.0]);
                Some((names, offset))
            })
            .collect();
        lib.weldings = templates
            .iter()
            .map(|t| {
                let thing = things.as_ref()?.get(&t.name)?;
                let m = thing
                    .behaviors
                    .iter()
                    .find(|m| m.module.name == "SlavedUpdate")?;
                let fields = &m.module.fields;
                let system = last(fields, "RepairWeldingSys").and_then(text)?.to_owned();
                let bone = last(fields, "RepairWeldingFXBone").and_then(text);
                let offset = bone
                    .zip(t.draw.as_ref())
                    .and_then(|(bone, d)| {
                        let path = format!("art/w3d/{}.w3d", d.model.to_ascii_lowercase());
                        let bones = rgenerals_assets::w3d::pristine_bones(vfs, &path).ok()?;
                        bones
                            .into_iter()
                            .find(|(n, _)| n.eq_ignore_ascii_case(bone))
                            .map(|(_, at)| at)
                    })
                    .unwrap_or_default();
                Some((system, offset))
            })
            .collect();
        lib.stream_draws = templates
            .iter()
            .map(|t| {
                let thing = things.as_ref()?.get(&t.name)?;
                let m = thing.draws.iter().find(|m| m.module.name == STREAM_DRAW)?;
                Some(streams::StreamDraw::parse(&m.module.fields))
            })
            .collect();
        lib.slots = templates
            .iter()
            .map(|t| {
                t.weapon_sets
                    .iter()
                    .map(|s| {
                        [0, 1, 2].map(|slot| {
                            s.definitions
                                .as_ref()
                                .and_then(|d| d.slot(slot))
                                .map(|w| w.weapon.clone())
                        })
                    })
                    .collect()
            })
            .collect();
        lib
    }
    /// The textures any system a weapon can start draws with.
    pub fn textures(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .templates
            .values()
            .filter(|t| matches!(t.kind, Kind::Particle | Kind::Streak | Kind::VolumeParticle))
            .map(|t| t.texture.to_ascii_lowercase())
            .chain(
                self.stream_draws
                    .iter()
                    .flatten()
                    .map(|d| d.texture.clone()),
            )
            .chain(self.snow.texture())
            .filter(|t| !t.is_empty())
            .collect();
        names.sort();
        names.dedup();
        names
    }
}

/// `Alpha1`..`Alpha8`, `Color1`..`Color8`.
fn keyframe(token: &str, prefix: &str) -> Option<usize> {
    let i: usize = token.strip_prefix(prefix)?.parse().ok()?;
    (1..=MAX_KEYFRAMES).contains(&i).then_some(i)
}
/// A TransitionDamageFX or BoneFXUpdate `DamageFXTypes`/`DamageParticleTypes` mask
/// (every type by default; the last entry wins).
pub(crate) fn type_mask(fields: &[Entry], name: &str) -> u64 {
    let mut mask = u64::MAX;
    for e in fields.iter().filter(|e| e.token == name) {
        mask = u64::MAX;
        for token in tokens(&e.value) {
            let remove = token.starts_with('-');
            let t = token.trim_start_matches(['+', '-']);
            if t.eq_ignore_ascii_case("ALL") {
                mask = u64::MAX;
            } else if t.eq_ignore_ascii_case("NONE") {
                mask = 0;
            } else if let Some(t) = rgenerals_sim::damage_types::DamageType::from_name(t) {
                if remove {
                    mask &= !(1 << t as usize);
                } else {
                    mask |= 1 << t as usize;
                }
            }
        }
    }
    mask
}
fn text(value: &Value) -> Option<&str> {
    match value {
        Value::Str(s) => Some(s),
        Value::Tokens(t) | Value::Strings(t) => t.first().map(String::as_str),
        _ => None,
    }
}
pub(crate) fn tokens(value: &Value) -> Vec<String> {
    match value {
        Value::Str(s) => s.split_whitespace().map(str::to_owned).collect(),
        Value::Tokens(t) | Value::Strings(t) | Value::Flags(t) => t.clone(),
        _ => vec![],
    }
}
/// Numbers of a field, tolerating `R:`/`X:` labels (INI::parseRGBColor, parseCoord3D).
pub(crate) fn reals(value: &Value) -> Vec<f32> {
    match value {
        Value::Real(r) => vec![*r],
        Value::Int(i) | Value::Index(i) => vec![*i as f32],
        Value::UInt(u) => vec![*u as f32],
        Value::Reals(r) => r.clone(),
        Value::Ints(i) => i.iter().map(|&i| i as f32).collect(),
        _ => tokens(value)
            .iter()
            .filter_map(|t| t.rsplit(':').next()?.parse().ok())
            .collect(),
    }
}
fn last<'a>(fields: &'a [Entry], token: &str) -> Option<&'a Value> {
    fields
        .iter()
        .rev()
        .find(|e| e.token == token)
        .map(|e| &e.value)
}

impl Particles {
    /// ChinookAIUpdate::update's client rotor wash: while a Chinook the local player
    /// sees clear is landing, taking off or landed, RotorWashParticleSystem starts 3
    /// above the ground under it whenever GameClientRandomValueReal(0, its height
    /// over that point) falls below 5.
    fn rotor_wash_frame(&mut self, scene: &Scene) {
        let core = scene.core;
        let lib = self.lib.clone();
        for o in core.objects() {
            let Some(name) = lib.rotor_washes.get(o.template).and_then(Option::as_ref) else {
                continue;
            };
            let clear = scene.local.filter(|_| !scene.reveal).is_none_or(|p| {
                core.shroud_status(p, [o.position[0], o.position[1]])
                    == Some(rgenerals_sim::shroud::Status::Clear)
            });
            if !clear || !core.chinook_near_ground(o.actor.id) {
                continue;
            }
            let [x, y, z] = o.position;
            let at = [x, y, scene.ground(x, y) + 3.0];
            if self.rng.real(0.0, z - at[2]) < 5.0
                && let Some(system) = self.create(name, true)
            {
                let i = self.index(system).unwrap();
                self.systems[i].set_position(at);
            }
        }
    }
}

/// `GameClientRandomValueReal` from a client-only generator.
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Random(pub(crate) u64);
impl Random {
    pub(crate) fn real(&mut self, low: f32, high: f32) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let unit = (self.0 >> 40) as f32 / (1u64 << 24) as f32;
        low + (high - low) * unit
    }
    fn value(&mut self, r: Range) -> f32 {
        if r.0 == r.1 { r.0 } else { self.real(r.0, r.1) }
    }
    /// `GameClientRandomValue`: an integer in `low..=high`.
    pub(crate) fn int(&mut self, low: i32, high: i32) -> i32 {
        let span = (high - low + 1) as f32;
        low + ((self.real(0.0, 1.0) * span) as i32).min(high - low)
    }
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    a.map(|v| v * s)
}
fn length(a: [f32; 3]) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
fn normalize(a: [f32; 3]) -> [f32; 3] {
    let l = length(a);
    if l > 0.0 { scale(a, 1.0 / l) } else { a }
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn transform_point(m: &Matrix, p: [f32; 3]) -> [f32; 3] {
    let r = m.rotate_vector(p);
    let t = m.translation();
    add(r, t)
}
pub(crate) fn set_translation(m: &mut Matrix, p: [f32; 3]) {
    for (row, v) in m.0.iter_mut().zip(p) {
        row[3] = v;
    }
}
/// ParticleSys.cpp angleBetween.
fn angle_between(a: [f32; 2], b: [f32; 2]) -> f32 {
    let (la, lb) = (a[0].hypot(a[1]), b[0].hypot(b[1]));
    if la == 0.0 || lb == 0.0 {
        return 0.0;
    }
    let dot = a[0] * b[0] + a[1] * b[1];
    if dot == 0.0 {
        return if b[0] > 0.0 { PI } else { 0.0 };
    }
    let theta = (dot / (la * lb)).clamp(-1.0, 1.0).acos();
    if b[0] > 0.0 { theta } else { -theta }
}

/// `ParticleInfo`: one particle's starting attributes.
#[derive(Clone)]
struct Info {
    pos: [f32; 3],
    vel: [f32; 3],
    vel_damping: f32,
    angular_damping: f32,
    angle_z: f32,
    angular_rate_z: f32,
    lifetime: u32,
    size: f32,
    size_rate: f32,
    size_rate_damping: f32,
    alpha: [(f32, u32); MAX_KEYFRAMES],
    color: [([f32; 3], u32); MAX_KEYFRAMES],
    color_scale: f32,
    emitter: [f32; 3],
    up_towards_emitter: bool,
    wind_randomness: f32,
}

/// `Particle`.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Particle {
    pub pos: [f32; 3],
    vel: [f32; 3],
    accel: [f32; 3],
    pub angle: f32,
    angular_rate: f32,
    angular_damping: f32,
    vel_damping: f32,
    lifetime_left: u32,
    created: u32,
    pub size: f32,
    size_rate: f32,
    size_rate_damping: f32,
    pub alpha: f32,
    alpha_rate: f32,
    alpha_target: usize,
    alpha_keys: [(f32, u32); MAX_KEYFRAMES],
    pub color: [f32; 3],
    color_rate: [f32; 3],
    color_target: usize,
    color_keys: [([f32; 3], u32); MAX_KEYFRAMES],
    color_scale: f32,
    emitter: [f32; 3],
    up_towards_emitter: bool,
    wind_randomness: f32,
    /// Creation order across all systems (the manager's per-priority lists).
    serial: u64,
    /// The PerParticleAttachedSystem this particle controls.
    controls: Option<u32>,
}
impl Particle {
    fn new(info: &Info, now: u32, serial: u64) -> Self {
        let mut p = Particle {
            pos: info.pos,
            vel: info.vel,
            accel: [0.0; 3],
            angle: info.angle_z,
            angular_rate: info.angular_rate_z,
            angular_damping: info.angular_damping,
            vel_damping: info.vel_damping,
            lifetime_left: info.lifetime,
            created: now,
            size: info.size,
            size_rate: info.size_rate,
            size_rate_damping: info.size_rate_damping,
            alpha: info.alpha[0].0,
            alpha_rate: 0.0,
            alpha_target: 1,
            alpha_keys: info.alpha,
            color: info.color[0].0,
            color_rate: [0.0; 3],
            color_target: 1,
            color_keys: info.color,
            color_scale: info.color_scale,
            emitter: info.emitter,
            up_towards_emitter: info.up_towards_emitter,
            wind_randomness: info.wind_randomness,
            serial,
            controls: None,
        };
        p.compute_alpha_rate();
        p.compute_color_rate();
        p
    }
    fn compute_alpha_rate(&mut self) {
        let t = self.alpha_target;
        if t >= MAX_KEYFRAMES || self.alpha_keys[t].1 == 0 {
            self.alpha_rate = 0.0;
            return;
        }
        let delta = self.alpha_keys[t].0 - self.alpha_keys[t - 1].0;
        let time = self.alpha_keys[t].1.wrapping_sub(self.alpha_keys[t - 1].1);
        self.alpha_rate = delta / time as f32;
    }
    fn compute_color_rate(&mut self) {
        let t = self.color_target;
        if t >= MAX_KEYFRAMES || self.color_keys[t].1 == 0 {
            self.color_rate = [0.0; 3];
            return;
        }
        let time = self.color_keys[t].1.wrapping_sub(self.color_keys[t - 1].1) as f32;
        self.color_rate =
            [0, 1, 2].map(|i| (self.color_keys[t].0[i] - self.color_keys[t - 1].0[i]) / time);
    }
    fn target_frame(keys: &[impl Copy], target: usize, frame: impl Fn(usize) -> u32) -> u32 {
        if target < keys.len() {
            frame(target)
        } else {
            0
        }
    }
    /// `Particle::update`: false once the particle dies.
    fn update(&mut self, sys: &Emitter, wind_center: [f32; 3], now: u32) -> bool {
        self.vel = add(self.vel, self.accel);
        self.vel = scale(self.vel, self.vel_damping);
        self.pos = add(self.pos, add(self.vel, sys.drift));
        if sys.template.wind != 1 {
            self.wind_motion(sys.wind_angle, wind_center);
        }
        self.angle += self.angular_rate;
        self.angular_rate *= self.angular_damping;
        if self.up_towards_emitter {
            let dir = [self.pos[0] - self.emitter[0], self.pos[1] - self.emitter[1]];
            self.angle = angle_between([0.0, 1.0], dir) + PI;
        }
        self.size += self.size_rate;
        self.size_rate *= self.size_rate_damping;
        let shader = sys.template.shader;
        if shader != Shader::Additive {
            self.alpha += self.alpha_rate;
            let target = self.alpha_target;
            let frame = Self::target_frame(&self.alpha_keys, target, |t| self.alpha_keys[t].1);
            if frame != 0 {
                if now.wrapping_sub(self.created) >= frame {
                    self.alpha = self.alpha_keys[target].0;
                    self.alpha_target += 1;
                    self.compute_alpha_rate();
                }
            } else {
                self.alpha_rate = 0.0;
            }
            self.alpha = self.alpha.clamp(0.0, 1.0);
        }
        self.color = add(self.color, self.color_rate);
        let target = self.color_target;
        let frame = Self::target_frame(&self.color_keys, target, |t| self.color_keys[t].1);
        if frame != 0 {
            if now.wrapping_sub(self.created) >= frame {
                // can't set, because of colorscale
                self.color_target += 1;
                self.compute_color_rate();
            }
        } else {
            self.color_rate = [0.0; 3];
        }
        self.color = self.color.map(|c| c + self.color_scale);
        // The original clamps green below zero only when red is below zero.
        let [r, g, b] = self.color;
        self.color = [
            r.clamp(0.0, 1.0),
            if r < 0.0 { 0.0 } else { g.min(1.0) },
            b.clamp(0.0, 1.0),
        ];
        self.accel = [0.0; 3];
        if self.lifetime_left != 0 {
            self.lifetime_left -= 1;
            if self.lifetime_left == 0 {
                return false;
            }
        }
        !self.invisible(shader)
    }
    /// `Particle::doWindMotion`.
    fn wind_motion(&mut self, angle: f32, center: [f32; 3]) {
        let v = [
            self.pos[0] - center[0],
            self.pos[1] - center[1],
            self.pos[2] - center[2],
        ];
        let (full, none) = (75.0, 200.0);
        let distance = length(v);
        if distance < none {
            let mut strength = 2.0 * self.wind_randomness;
            if distance > full {
                strength *= 1.0 - (distance - full) / (none - full);
            }
            self.pos[0] += angle.cos() * strength;
            self.pos[1] += angle.sin() * strength;
        }
    }
    /// `Particle::isInvisible`.
    fn invisible(&self, shader: Shader) -> bool {
        let settled = Self::target_frame(&self.color_keys, self.color_target, |t| {
            self.color_keys[t].1
        }) == 0;
        let [r, g, b] = self.color;
        match shader {
            Shader::Additive => settled && r + g + b <= 0.06,
            Shader::Alpha => self.alpha < 0.02,
            Shader::AlphaTest => false,
            Shader::Multiply => settled && r * g * b > 0.95,
            Shader::Invalid => true,
        }
    }
}

/// `ParticleSystem`.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Emitter {
    pub id: u32,
    pub template: Arc<Template>,
    pub particles: Vec<Particle>,
    transform: Matrix,
    is_identity: bool,
    local: Matrix,
    local_identity: bool,
    pos: [f32; 3],
    last_pos: [f32; 3],
    first_pos: bool,
    attached: Option<u32>,
    /// Controlled by a particle of another system (PerParticleAttachedSystem).
    controlled: bool,
    stopped: bool,
    destroyed: bool,
    master: Option<u32>,
    slave: Option<u32>,
    delay_left: u32,
    burst_delay_left: u32,
    lifetime_left: u32,
    forever: bool,
    size_bonus: f32,
    volume: [f32; 6],
    wind_angle: f32,
    wind_change: f32,
    wind_start: f32,
    wind_end: f32,
    wind_to_end: bool,
    drift: [f32; 3],
    /// `m_sizeCoeff`, `m_velCoeff` and `m_countCoeff` (W3DTruckDraw, W3DTankDraw).
    size_coeff: f32,
    vel_coeff: [f32; 3],
    count_coeff: f32,
}
impl Emitter {
    fn new(id: u32, template: Arc<Template>, rng: &mut Random) -> Self {
        let t = &template;
        let wind_start = rng.real(t.wind_start[0], t.wind_start[1]);
        let wind_end = rng.real(t.wind_end[0], t.wind_end[1]);
        Emitter {
            id,
            particles: vec![],
            transform: IDENTITY,
            is_identity: true,
            local: IDENTITY,
            local_identity: true,
            pos: [0.0; 3],
            last_pos: [0.0; 3],
            first_pos: true,
            attached: None,
            controlled: false,
            stopped: false,
            destroyed: false,
            master: None,
            slave: None,
            delay_left: rng.value(t.initial_delay) as u32,
            burst_delay_left: 0,
            lifetime_left: t.system_lifetime,
            forever: t.system_lifetime == 0,
            size_bonus: 0.0,
            volume: t.volume,
            wind_angle: rng.real(wind_start, wind_end),
            wind_change: 0.15,
            wind_start,
            wind_end,
            wind_to_end: true,
            drift: t.drift,
            size_coeff: 1.0,
            vel_coeff: [1.0; 3],
            count_coeff: 1.0,
            template,
        }
    }
    /// `ParticleSystem::destroy` (the slave is destroyed by the manager).
    fn destroy(&mut self) {
        self.destroyed = true;
    }
    fn set_position(&mut self, p: [f32; 3]) {
        set_translation(&mut self.local, p);
        self.local_identity = false;
    }
    fn unit_sphere(rng: &mut Random) -> [f32; 3] {
        loop {
            let p = [
                rng.real(-1.0, 1.0),
                rng.real(-1.0, 1.0),
                rng.real(-1.0, 1.0),
            ];
            if p != [0.0; 3] {
                return normalize(p);
            }
        }
    }
    /// `computeParticleVelocity` (ParticleScale 1).
    fn velocity(&self, pos: [f32; 3], rng: &mut Random) -> [f32; 3] {
        let v = &self.template.velocity;
        match self.template.velocity_type {
            1 => [rng.value(v[0]), rng.value(v[1]), rng.value(v[2])],
            2 => scale(Self::unit_sphere(rng), rng.value(v[0])),
            3 => {
                let speed = rng.value(v[0]);
                let dir = loop {
                    let d = [rng.real(-1.0, 1.0), rng.real(-1.0, 1.0), rng.real(0.0, 1.0)];
                    if d != [0.0; 3] {
                        break normalize(d);
                    }
                };
                scale(dir, speed)
            }
            4 => {
                let radial = rng.value(v[0]);
                let angle = rng.real(0.0, TAU);
                [radial * angle.cos(), radial * angle.sin(), rng.value(v[1])]
            }
            5 => {
                let (speed, other) = (rng.value(v[0]), rng.value(v[1]));
                match self.template.volume_type {
                    5 => {
                        let [x, y] = {
                            let l = pos[0].hypot(pos[1]);
                            if l > 0.0 {
                                [pos[0] / l, pos[1] / l]
                            } else {
                                [pos[0], pos[1]]
                            }
                        };
                        [speed * x, speed * y, other]
                    }
                    3 | 4 => scale(normalize(pos), speed),
                    2 => {
                        let along = normalize([
                            self.volume[3] - self.volume[0],
                            self.volume[4] - self.volume[1],
                            self.volume[5] - self.volume[2],
                        ]);
                        let perp = cross([0.0, 0.0, 1.0], along);
                        let up = cross(along, perp);
                        add(scale(perp, speed), scale(up, other))
                    }
                    1 => scale(Self::unit_sphere(rng), speed),
                    _ => [0.0; 3],
                }
            }
            _ => [0.0; 3],
        }
    }
    /// `computeParticlePosition` (ParticleScale 1).
    fn position(&self, rng: &mut Random) -> [f32; 3] {
        let v = &self.volume;
        let hollow = self.template.hollow;
        let line = |rng: &mut Random| {
            let t = rng.real(0.0, 1.0);
            [0, 1, 2].map(|i| v[i] + t * (v[i + 3] - v[i]))
        };
        match self.template.volume_type {
            5 => {
                let angle = rng.real(0.0, TAU);
                let radius = if hollow { v[0] } else { rng.real(0.0, v[0]) };
                let half = v[1] / 2.0;
                [
                    radius * angle.cos(),
                    radius * angle.sin(),
                    rng.real(-half, half),
                ]
            }
            4 => {
                let radius = if hollow { v[0] } else { rng.real(0.0, v[0]) };
                scale(Self::unit_sphere(rng), radius)
            }
            // A hollow box falls through into LINE in the original.
            3 if hollow => line(rng),
            3 => [
                rng.real(-v[0], v[0]),
                rng.real(-v[1], v[1]),
                rng.real(-v[2], v[2]),
            ],
            2 => line(rng),
            _ => [0.0; 3],
        }
    }
    /// `generateParticleInfo`.
    fn info(&mut self, num: i32, count: i32, rng: &mut Random) -> Info {
        let mut pos = self.position(rng);
        let mut vel = self.velocity(pos, rng);
        vel = std::array::from_fn(|i| vel[i] * self.vel_coeff[i]);
        if !self.is_identity {
            if self.first_pos {
                self.last_pos = self.pos;
                self.first_pos = false;
            }
            let f = 1.0 - num as f32 / count as f32;
            let adjust = [0, 1, 2].map(|i| f * (self.pos[i] - self.last_pos[i]));
            let p = transform_point(&self.transform, pos);
            pos = [p[0] - adjust[0], p[1] - adjust[1], p[2] - adjust[2]];
            vel = self.transform.rotate_vector(vel);
        }
        let t = self.template.clone();
        let size = rng.value(t.size) * self.size_coeff + self.size_bonus;
        let size_rate = rng.value(t.size_rate) * self.size_coeff;
        self.size_bonus += rng.value(t.start_size_rate);
        if self.size_bonus != 0.0 {
            self.size_bonus = self.size_bonus.min(MAX_SIZE_BONUS);
        }
        Info {
            pos,
            vel,
            vel_damping: rng.value(t.vel_damping),
            angular_damping: rng.value(t.angular_damping),
            angle_z: rng.value(t.angle_z),
            angular_rate_z: rng.value(t.angular_rate_z),
            lifetime: rng.value(t.lifetime) as u32,
            size,
            size_rate,
            size_rate_damping: rng.value(t.size_rate_damping),
            alpha: t.alpha.map(|(r, f)| (rng.value(r), f)),
            color: t.color,
            color_scale: rng.value(Range(t.color_scale.0 / 255.0, t.color_scale.1 / 255.0)),
            emitter: if self.is_identity {
                [0.0; 3]
            } else {
                self.transform.translation()
            },
            up_towards_emitter: t.up_towards_emitter,
            wind_randomness: rng.real(0.7, 1.3),
        }
    }
    /// `updateWindMotion`.
    fn update_wind(&mut self, rng: &mut Random) {
        let t = self.template.clone();
        match t.wind {
            2 => {
                let (start, end) = (self.wind_start, self.wind_end);
                let half = (end - start) / 2.0;
                let off_center = (half - self.wind_angle + start).abs();
                let change = ((1.0 - off_center / half) * self.wind_change).max(0.005);
                let flip = if self.wind_to_end {
                    self.wind_angle += change;
                    self.wind_angle >= end
                } else {
                    self.wind_angle -= change;
                    self.wind_angle <= start
                };
                if flip {
                    self.wind_to_end = !self.wind_to_end;
                    self.wind_change = rng.real(t.wind_change[0], t.wind_change[1]);
                    self.wind_start = rng.real(t.wind_start[0], t.wind_start[1]);
                    self.wind_end = rng.real(t.wind_end[0], t.wind_end[1]);
                }
            }
            3 => {
                if self.wind_change == 0.0 {
                    self.wind_change = rng.real(t.wind_change[0], t.wind_change[1]);
                }
                self.wind_angle += self.wind_change;
                if self.wind_angle > TAU {
                    self.wind_angle -= TAU;
                } else if self.wind_angle < 0.0 {
                    self.wind_angle += TAU;
                }
            }
            _ => {}
        }
    }
}

/// What the client needs from the world for one particle update.
/// StealthDetectorUpdate's ping effects show for a detector the local player sees at
/// least partly (`getShroudedStatus <= OBJECTSHROUD_PARTIAL_CLEAR`) that is not
/// stealthed, or is the local player's own.
pub fn detector_shown(
    core: &rgenerals_sim::objects::World,
    detector: u32,
    local: Option<u32>,
) -> bool {
    let Some(d) = core.object(detector) else {
        return false;
    };
    match local {
        Some(p) => {
            core.partly_clear_to(detector, p) && (!core.stealthed(detector) || d.actor.player == p)
        }
        None => !core.stealthed(detector),
    }
}
pub struct Scene<'a> {
    pub core: &'a rgenerals_sim::objects::World,
    pub local: Option<u32>,
    pub reveal: bool,
}
impl Scene<'_> {
    pub fn object(&self, id: u32) -> Option<(Matrix, [f32; 3])> {
        let o = self.core.object(id)?;
        let mut m = self.core.object_transform(id).unwrap_or(IDENTITY);
        set_translation(&mut m, o.position);
        Some((m, o.position))
    }
    /// `getShroudedStatus(local) >= OBJECTSHROUD_FOGGED` for an attached object.
    fn object_fogged(&self, at: [f32; 3]) -> bool {
        self.local.filter(|_| !self.reveal).is_some_and(|p| {
            self.core
                .shroud_status(p, [at[0], at[1]])
                .is_some_and(|s| s != rgenerals_sim::shroud::Status::Clear)
        })
    }
    fn ground(&self, x: f32, y: f32) -> f32 {
        self.core
            .terrain()
            .and_then(|t| t.sample(x, y).ok())
            .map_or(0.0, |s| s.height)
    }
}

#[derive(Clone, Copy, Default)]
struct FxContext {
    object: Option<u32>,
    secondary: Option<[f32; 3]>,
    radius: f32,
}

/// One tracked projectile: its weapon and the exhaust system attached to it.
#[derive(serde::Serialize, serde::Deserialize)]
struct Tracked {
    weapon: Option<String>,
    level: usize,
    exhaust: Option<u32>,
    ignited: bool,
}

/// A SoundFXNugget played at a position, with the doFXObj object's player.
#[derive(Debug, Clone, PartialEq)]
pub struct FxSound {
    pub name: String,
    pub at: [f32; 3],
    pub player: Option<u32>,
}

/// `ParticleSystemManager` plus the projectile hooks.
/// ActiveBody's damage state, AFLAME, UNDER_CONSTRUCTION and a finished topple or
/// collapse (POST_COLLAPSE).
type BodyKey = (u8, bool, bool, bool);
pub struct Particles {
    pub lib: Arc<Library>,
    /// GlobalData m_maxParticleCount (the detail level's MaxParticleCount); None keeps
    /// the High preset's.
    pub max_particles: Option<usize>,
    /// The last draw's on-screen particles of ground-aligned AREA_EFFECT systems
    /// (W3DParticleSystemManager's `m_fieldParticleCount`).
    pub field_count: u32,
    /// GameLODManager's current dynamic level and `m_numParticleGenerations`.
    dynamic_level: usize,
    generations: u32,
    pub systems: Vec<Emitter>,
    rng: Random,
    next_id: u32,
    serial: u64,
    frame: u32,
    tracked: HashMap<u32, Tracked>,
    /// The scene's dynamic lights (LightPulse nuggets).
    pub lights: crate::light::Lights,
    /// The terrain's scorch marks (TerrainScorch nuggets).
    pub scorches: crate::scorch::Scorches,
    /// The Sound nuggets played since the host last took them.
    pub sounds: Vec<FxSound>,
    /// Per object and body damage state: the TransitionDamageFX systems
    /// (`m_particleSystemID`) started on entering it.
    damage: HashMap<u32, [Vec<u32>; 4]>,
    /// Per object: ActiveBody's body state (damage, aflame, under construction) and
    /// its `m_particleSystems`.
    body: HashMap<u32, (BodyKey, Vec<u32>)>,
    /// Per object and bone draw: the current condition state and its systems.
    bone_systems: HashMap<(u32, usize), (usize, Vec<u32>)>,
    /// Per object: its BoneFXUpdate timers and systems.
    bone_fx: HashMap<u32, bone_fx::State>,
    /// Per stream object: the frame each of its lines was made.
    stream_starts: HashMap<u32, Vec<u32>>,
    /// Per firestorm object: its running particle systems (`m_myParticleSystemID`).
    firestorms: HashMap<u32, Vec<u32>>,
    /// Combat drop ropes by Chinook and rope index.
    ropes: Vec<((u32, usize), ropes::Rope)>,
    /// This frame's projectile stream and rope lines.
    pub lines: Vec<(LineStyle, Vec<[f32; 3]>)>,
    pub(crate) models: models::Models,
    special: special::State,
    traces: Vec<traces::Tracer>,
    pub shakes: Vec<([f32; 3], usize)>,
    hit_times: HashMap<u32, (rgenerals_sim::damage_types::DamageType, u32)>,
    /// Leaflet Drop canisters whose `m_fxFired` is set.
    leaflets: std::collections::HashSet<u32>,
    /// Per object and slot: the truck and tank draws' attached systems.
    vehicles: HashMap<(u32, usize), u32>,
    /// W3D emitter render objects (`ParticleEmitterClass`) and their buffers.
    pub(crate) w3d: w3d::Emitters,
}
impl Particles {
    pub fn new(lib: Arc<Library>) -> Self {
        Particles {
            lib,
            max_particles: None,
            field_count: 0,
            dynamic_level: VERY_HIGH,
            generations: 0,
            systems: vec![],
            rng: Random(0x9E37_79B9_7F4A_7C15),
            next_id: 0,
            serial: 0,
            frame: 0,
            tracked: HashMap::new(),
            lights: Default::default(),
            scorches: Default::default(),
            sounds: vec![],
            damage: HashMap::new(),
            body: HashMap::new(),
            bone_systems: HashMap::new(),
            bone_fx: HashMap::new(),
            stream_starts: HashMap::new(),
            firestorms: HashMap::new(),
            ropes: vec![],
            lines: vec![],
            models: Default::default(),
            special: Default::default(),
            traces: vec![],
            shakes: vec![],
            hit_times: HashMap::new(),
            leaflets: Default::default(),
            vehicles: HashMap::new(),
            w3d: Default::default(),
        }
    }
    /// CHUNK_ParticleSystem (`ParticleSystemManager::xfer`) with each drawable
    /// module's saved system IDs: the running systems, their particles and which
    /// object effects own them.
    pub fn save(&self) -> serde_json::Value {
        serde_json::json!({
            "systems": &self.systems,
            "rng": &self.rng,
            "next_id": self.next_id,
            "serial": self.serial,
            "frame": self.frame,
            "generations": self.generations,
            "tracked": &self.tracked,
            "damage": &self.damage,
            "body": &self.body,
            "bone_systems": self.bone_systems.iter().collect::<Vec<_>>(),
            "bone_fx": &self.bone_fx,
            "stream_starts": &self.stream_starts,
            "firestorms": &self.firestorms,
            "ropes": &self.ropes,
            "special": &self.special,
            "traces": &self.traces,
            "hit_times": &self.hit_times,
            "leaflets": &self.leaflets,
            "vehicles": self.vehicles.iter().collect::<Vec<_>>(),
        })
    }
    /// Restores a `save`; false (keeping the fresh state) when it does not read.
    pub fn load(&mut self, v: &serde_json::Value) -> bool {
        fn read<T: serde::de::DeserializeOwned>(v: &serde_json::Value, key: &str) -> Option<T> {
            serde_json::from_value(v.get(key)?.clone()).ok()
        }
        let pairs = |key| read::<Vec<((u32, usize), _)>>(v, key).map(HashMap::from_iter);
        let Some(loaded) = (|| {
            Some(Particles {
                systems: read(v, "systems")?,
                rng: read(v, "rng")?,
                next_id: read(v, "next_id")?,
                serial: read(v, "serial")?,
                frame: read(v, "frame")?,
                generations: read(v, "generations")?,
                tracked: read(v, "tracked")?,
                damage: read(v, "damage")?,
                body: read(v, "body")?,
                bone_systems: pairs("bone_systems")?,
                bone_fx: read(v, "bone_fx")?,
                stream_starts: read(v, "stream_starts")?,
                firestorms: read(v, "firestorms")?,
                ropes: read(v, "ropes")?,
                special: read(v, "special")?,
                traces: read(v, "traces")?,
                hit_times: read(v, "hit_times")?,
                leaflets: read(v, "leaflets")?,
                vehicles: read::<Vec<((u32, usize), u32)>>(v, "vehicles")
                    .map(HashMap::from_iter)?,
                ..Particles::new(self.lib.clone())
            })
        })() else {
            return false;
        };
        // The setup's prepared models and detail settings stay.
        let mut fresh = std::mem::replace(self, loaded);
        std::mem::swap(&mut self.models, &mut fresh.models);
        self.max_particles = fresh.max_particles;
        self.dynamic_level = fresh.dynamic_level;
        true
    }
    pub fn reset(&mut self) {
        self.w3d = Default::default();
        self.systems.clear();
        self.tracked.clear();
        self.lights.clear();
        self.scorches.clear();
        self.sounds.clear();
        self.damage.clear();
        self.body.clear();
        self.bone_systems.clear();
        self.bone_fx.clear();
        self.stream_starts.clear();
        self.firestorms.clear();
        self.ropes.clear();
        self.lines.clear();
        self.vehicles.clear();
        self.models.poses.clear();
        self.models.previous.clear();
        self.models.fire.clear();
        self.models.sampled.clear();
        self.special = Default::default();
        self.traces.clear();
        self.shakes.clear();
        self.hit_times.clear();
        self.leaflets.clear();
    }
    /// `systems` stays in id order: `create` appends fresh ids and removal keeps order.
    fn index(&self, id: u32) -> Option<usize> {
        self.systems.binary_search_by_key(&id, |s| s.id).ok()
    }
    /// `createParticleSystem` (with its slave, `createSlaveSystem`).
    pub fn create(&mut self, name: &str, slaves: bool) -> Option<u32> {
        let template = self.lib.templates.get(name)?.clone();
        self.next_id += 1;
        let id = self.next_id;
        let slave_name = template.slave.clone();
        self.systems.push(Emitter::new(id, template, &mut self.rng));
        if slaves && let Some(slave) = slave_name.and_then(|n| self.create(&n, true)) {
            let s = self.index(slave).unwrap();
            self.systems[s].master = Some(id);
            let m = self.index(id).unwrap();
            self.systems[m].slave = Some(slave);
        }
        Some(id)
    }
    fn destroy(&mut self, id: u32) {
        let mut next = Some(id);
        while let Some(id) = next {
            next = None;
            if let Some(i) = self.index(id) {
                self.systems[i].destroy();
                next = self.systems[i].slave;
            }
        }
    }
    /// `FXList::doFXPos` for the ParticleSystem, LightPulse, TerrainScorch and Sound
    /// nuggets. Object calls supply ownership, radius and current client bones.
    pub fn fx_at(
        &mut self,
        fx: &str,
        at: [f32; 3],
        mtx: &Matrix,
        scene: &Scene,
        player: Option<u32>,
    ) {
        self.fx_context(fx, at, mtx, scene, player, FxContext::default());
    }
    #[allow(clippy::too_many_arguments)]
    fn fx_context(
        &mut self,
        fx: &str,
        at: [f32; 3],
        mtx: &Matrix,
        scene: &Scene,
        player: Option<u32>,
        context: FxContext,
    ) {
        let lib = self.lib.clone();
        let (nuggets, pulses, scorches, sounds) = (
            lib.fx.get(fx),
            lib.pulses.get(fx),
            lib.scorches.get(fx),
            lib.sounds.get(fx),
        );
        if let Some(p) = scene.local.filter(|_| !scene.reveal)
            && scene
                .core
                .shroud_status(p, [at[0], at[1]])
                .is_some_and(|s| s != rgenerals_sim::shroud::Status::Clear)
        {
            return;
        }
        self.shakes.extend(
            lib.shakes
                .get(fx)
                .into_iter()
                .flatten()
                .map(|kind| (at, *kind)),
        );
        for name in sounds.into_iter().flatten() {
            self.sounds.push(FxSound {
                name: name.clone(),
                at,
                player,
            });
        }
        for pulse in pulses.into_iter().flatten() {
            let radius = context
                .object
                .and_then(|id| scene.core.object(id))
                .and_then(|o| scene.core.bounding_circle_radius(o.template))
                .filter(|_| pulse.object_pct != 0.0)
                .map_or(pulse.radius, |r| r * pulse.object_pct);
            self.lights.pulse(at, pulse, radius);
        }
        for scorch in scorches.into_iter().flatten() {
            // RANDOM: GameClientRandomValue(SCORCH_1, SCORCH_4).
            let kind = if scorch.kind < 0 {
                self.rng.int(0, 3)
            } else {
                scorch.kind
            };
            self.scorches.add(at, scorch.radius, kind);
        }
        if let Some(object) = context.object {
            for (child, bone) in lib.bone_fx.get(fx).into_iter().flatten() {
                // Logic can clear a garrison before the client replaces its
                // render object. Keep that last client pose for this frame's FX.
                let bone_at = |name: &str| {
                    self.models
                        .poses
                        .get(&object)
                        .and_then(|p| p.get(name))
                        .or_else(|| self.models.previous.get(&object).and_then(|p| p.get(name)))
                };
                let points: Vec<_> = bone_at(bone)
                    .into_iter()
                    .chain((1..=40).map_while(|i| bone_at(&format!("{bone}{i:02}"))))
                    .map(|b| Matrix::mul(mtx, b))
                    .collect();
                for m in points {
                    self.fx_at(child, m.translation(), &m, scene, None);
                }
            }
        }
        for n in nuggets.into_iter().flatten() {
            let mut oriented = *mtx;
            if n.ricochet
                && let Some(secondary) = context.secondary
            {
                oriented = IDENTITY;
                oriented.rotate_z((at[1] - secondary[1]).atan2(at[0] - secondary[0]));
            }
            let mtx = &oriented;
            let offset = mtx.rotate_vector(n.offset);
            for _ in 0..n.count {
                let Some(id) = self.create(&n.name, true) else {
                    break;
                };
                let radius = self.rng.value(n.radius);
                let angle = self.rng.real(0.0, TAU);
                let mut pos = [
                    at[0] + offset[0] + radius * angle.cos(),
                    at[1] + offset[1] + radius * angle.sin(),
                    0.0,
                ];
                pos[2] = if n.ground {
                    scene.ground(pos[0], pos[1])
                } else {
                    at[2] + offset[2] + self.rng.value(n.height)
                };
                let delay = self.rng.value(n.delay);
                let i = self.index(id).unwrap();
                let s = &mut self.systems[i];
                if n.orient {
                    s.local = *mtx;
                    s.local_identity = false;
                }
                for (axis, &theta) in n.rotate.iter().enumerate() {
                    if theta != 0.0 {
                        match axis {
                            0 => s.local.rotate_x(theta),
                            1 => s.local.rotate_y(theta),
                            _ => s.local.rotate_z(theta),
                        }
                        s.local_identity = false;
                    }
                }
                if n.attach && context.object.is_some() {
                    s.attached = context.object;
                } else {
                    s.set_position(pos);
                }
                if n.callers_radius
                    && context.radius != 0.0
                    && matches!(s.template.volume_type, 4 | 5)
                {
                    s.volume[0] = context.radius;
                }
                if delay >= 0.0 {
                    // REAL_TO_INT_CEIL(ConvertDurationFromMsecsToFrames).
                    s.delay_left = (delay * 30.0 / 1000.0).ceil() as u32;
                }
            }
        }
    }
    /// BeaconClientUpdate's `createParticleSystem`: the BeaconSmoke system of the
    /// owner's indicator color attached to the beacon, else the white failsafe tinted
    /// with that color (`tintAllColors`: every color key but the first).
    pub fn beacon_smoke(&mut self, object: u32, color: [u8; 3]) -> Option<u32> {
        if let Some(id) = self.attach(&crate::beacon::smoke_name(color), object) {
            return Some(id);
        }
        let id = self.attach("BeaconSmokeFFFFFF", object)?;
        if let Some(i) = self.index(id) {
            let mut tinted = (*self.systems[i].template).clone();
            for key in tinted.color.iter_mut().skip(1) {
                for (c, tint) in key.0.iter_mut().zip(color) {
                    *c *= f32::from(tint) / 255.0;
                }
            }
            self.systems[i].template = Arc::new(tinted);
        }
        Some(id)
    }
    /// `ParticleSystem::stop`: no more emission; live particles finish.
    pub fn stop(&mut self, id: u32) {
        if let Some(i) = self.index(id) {
            self.systems[i].stopped = true;
        }
    }
    /// `createAttachedParticleSystemID`.
    fn attach(&mut self, name: &str, object: u32) -> Option<u32> {
        let id = self.create(name, true)?;
        let i = self.index(id)?;
        self.systems[i].attached = Some(object);
        Some(id)
    }
    /// One logic frame: the projectile hooks, `ParticleSystemManager::update`, then
    /// the render frame's dynamic light updates (logic frames stand in for client frames).
    /// One logic frame; `laps` gets its sub-phases (host timing only).
    pub fn step(&mut self, scene: &Scene, laps: &mut crate::perf::Laps) {
        self.frame = scene.core.tick();
        self.traces.retain(|t| self.frame < t.death);
        self.lights.end_frame();
        self.special_frame(scene);
        laps.lap("particle specials");
        self.hooks(scene);
        laps.lap("particle hooks");
        self.update(scene);
        self.w3d_frame(scene);
        self.lights.frame();
    }
    fn hooks(&mut self, scene: &Scene) {
        let core = scene.core;
        let lib = self.lib.clone();
        for o in core.objects() {
            let id = o.actor.id;
            if self.tracked.contains_key(&id) {
                continue;
            }
            // A neutron missile's temp weapon gives its exhaust.
            let neutron = core.neutron_missile(id);
            let Some(launcher) = core.projectile_launcher(id).or(neutron.map(|m| m.launcher))
            else {
                continue;
            };
            let source = core.object(launcher);
            let weapon = match neutron {
                Some(m) => Some(m.weapon.clone()),
                None => source.and_then(|s| {
                    lib.slots.get(s.template)?.get(s.weapon_set?)?[s.current_slot()].clone()
                }),
            };
            let level = core
                .veterancy_of(launcher)
                .map_or(0, |(_, l)| usize::from(l).min(3));
            self.tracked.insert(
                id,
                Tracked {
                    weapon,
                    level,
                    exhaust: None,
                    ignited: false,
                },
            );
        }
        // fireWeaponTemplate's FireFX: handleWeaponFireFX at the slot's fire bone,
        // else doFXPos at the target (contact weapons) or the shooter.
        for shot in core.shots() {
            let Some(o) = core.object(shot.source) else {
                continue;
            };
            let Some(weapon) = lib
                .slots
                .get(o.template)
                .and_then(|sets| sets.get(o.weapon_set?)?[shot.slot].as_ref())
            else {
                continue;
            };
            if let Some(fx) = lib.weapons.get(weapon) {
                self.fire_fx(scene, fx, shot.source, shot.slot, shot.barrel, shot.target);
            }
        }
        // Weapons fired by name (FireWeaponUpdate, death and damage weapons, the
        // FireWeapon nugget) play theirs as PRIMARY, unless SuspendFXDelay since the
        // weapon was made has not passed (`m_suspendFXFrame`).
        for shot in core.temp_shots() {
            let Some(fx) = lib.weapons.get(&shot.weapon) else {
                continue;
            };
            if core.tick() >= shot.created + fx.suspend {
                self.fire_fx(scene, fx, shot.source, 0, 0, shot.target);
            }
        }
        for &(id, at) in core.detonations() {
            let Some(t) = self.tracked.get(&id) else {
                continue;
            };
            let fx = t
                .weapon
                .as_ref()
                .and_then(|w| lib.weapons.get(w)?.detonation[t.level].clone());
            let m = scene.object(id).map_or(IDENTITY, |(m, _)| m);
            if let Some(fx) = fx {
                let radius = t
                    .weapon
                    .as_ref()
                    .and_then(|w| lib.weapons.get(w))
                    .map_or(0.0, |w| w.radius);
                self.fx_context(
                    &fx,
                    at,
                    &m,
                    scene,
                    None,
                    FxContext {
                        radius,
                        ..Default::default()
                    },
                );
            }
        }
        self.hit_effects(scene);
        self.damage_transitions(scene);
        self.body_particles(scene);
        self.bone_fx_frame(scene);
        self.lines.clear();
        self.stream_frame(scene);
        self.rope_frame(scene);
        self.firestorm_frame(scene);
        self.rotor_wash_frame(scene);
        if !self.models.active {
            self.bone_particles(scene);
        }
        // Death modules' FXList::doFXObj (the object's facing) or doFXPos.
        for e in core.effects() {
            if scene.local != e.player
                && e.concealed_by.iter().any(|&o| core.stealthed_undetected(o))
            {
                continue;
            }
            let mut m = IDENTITY;
            if let Some(angle) = e.angle {
                m.rotate_z(angle);
            }
            set_translation(&mut m, e.position);
            self.fx_context(
                &e.fx,
                e.position,
                &m,
                scene,
                e.player,
                FxContext {
                    object: e.object,
                    radius: e.radius,
                    ..Default::default()
                },
            );
        }
        let now = core.tick();
        let ids: Vec<u32> = self.tracked.keys().copied().collect();
        for id in ids {
            if core.object(id).is_none() {
                self.tracked.remove(&id);
                continue;
            }
            // NeutronMissileUpdate::doLaunch attaches the exhaust as it arms the
            // warhead (its IgnitionFX comes from the logic).
            if let Some(n) = core.neutron_missile(id) {
                let t = self.tracked.get_mut(&id).unwrap();
                if !t.ignited && n.armed {
                    t.ignited = true;
                    let name = t
                        .weapon
                        .as_ref()
                        .and_then(|w| lib.weapons.get(w)?.exhaust[t.level].clone());
                    if let Some(name) = name {
                        let exhaust = self.attach(&name, id);
                        self.tracked.get_mut(&id).unwrap().exhaust = exhaust;
                    }
                }
                continue;
            }
            let Some(m) = core.missile(id) else {
                continue;
            };
            use rgenerals_sim::missile::State;
            let t = self.tracked.get_mut(&id).unwrap();
            if !t.ignited && m.state >= State::Ignition {
                // doIgnitionState: FXList::doFXObj(IgnitionFX), then the exhaust
                // follows the missile.
                t.ignited = true;
                let fx = core
                    .object(id)
                    .and_then(|o| lib.ignition.get(o.template)?.clone());
                if let (Some(fx), Some((m, at))) = (fx, scene.object(id)) {
                    self.fx_at(&fx, at, &m, scene, None);
                }
                let t = self.tracked.get_mut(&id).unwrap();
                let name = t
                    .weapon
                    .as_ref()
                    .and_then(|w| lib.weapons.get(w)?.exhaust[t.level].clone());
                if let Some(name) = name {
                    let exhaust = self.attach(&name, id);
                    self.tracked.get_mut(&id).unwrap().exhaust = exhaust;
                }
            } else if t.exhaust.is_some()
                && matches!(m.state, State::AttackNoTurn | State::Attack)
                && now >= m.fuel_expiration
            {
                // doAttackState's tossExhaust once the fuel runs out.
                let exhaust = t.exhaust.take().unwrap();
                self.destroy(exhaust);
            }
        }
    }
    /// The FireFX part of `fireWeaponTemplate` for one shot of weapon slot `slot`.
    fn fire_fx(
        &mut self,
        scene: &Scene,
        fx: &WeaponFx,
        source: u32,
        slot: usize,
        barrel: u32,
        target: [f32; 3],
    ) {
        let core = scene.core;
        let lib = self.lib.clone();
        let Some(o) = core.object(source) else {
            return;
        };
        if !scene.reveal
            && scene.local != Some(o.actor.player)
            && core.stealthed_undetected(source)
            && core.disguised_as(source).is_none()
            && !core.templates()[o.template].is_kind_of("MINE")
            && !fx.play_stealthed
        {
            return;
        }
        let level = core
            .veterancy_of(source)
            .map_or(0, |(_, l)| usize::from(l).min(3));
        let (Some(name), Some((m, at))) = (fx.fire[level].as_ref(), scene.object(source)) else {
            return;
        };
        let context = FxContext {
            secondary: Some(target),
            radius: fx.radius,
            ..Default::default()
        };
        if let Some(bone) = self
            .models
            .fire
            .get(&(source, slot, barrel))
            .or_else(|| self.models.fire.get(&(source, slot, 0)))
        {
            let m = Matrix::mul(&m, bone);
            self.fx_context(name, m.translation(), &m, scene, None, context);
            self.tracers(name, m.translation(), target, fx.speed);
            return;
        }
        // The fired barrel's bone, carried by the turned turret.
        let bone = (!self.models.active)
            .then(|| lib.fire_bones.get(o.template))
            .flatten()
            .and_then(|b| {
                let list = &b[slot];
                list.get(barrel as usize).or(list.first()).copied()
            });
        let bone = bone.map(|p| match lib.turrets.get(o.template).copied().flatten() {
            Some(t) => {
                let ai = o.ai();
                let angle = ai.and_then(|a| a.turret_angle()).unwrap_or(0.0);
                let pitch = ai.and_then(|a| a.turret_pitch()).unwrap_or(0.0);
                t.apply(p, angle, pitch)
            }
            None => p,
        });
        let pos = match bone {
            Some(local) => {
                let r = m.rotate_vector(local);
                [at[0] + r[0], at[1] + r[1], at[2] + r[2]]
            }
            None if fx.contact => target,
            None => at,
        };
        let mut m = m;
        set_translation(&mut m, pos);
        self.fx_context(name, pos, &m, scene, None, context);
        self.tracers(name, pos, target, fx.speed);
    }
    /// `TransitionDamageFX::onBodyDamageStateChange` for the World's per-step
    /// transitions: the old state's systems go, and a worse state plays its FX lists
    /// at the local effect positions and attaches its particle systems there.
    fn damage_transitions(&mut self, scene: &Scene) {
        let core = scene.core;
        let lib = self.lib.clone();
        for tr in core.transitions() {
            let (old, new) = (tr.old as usize, tr.new as usize);
            let systems = self.damage.entry(tr.object).or_default();
            for system in std::mem::take(&mut systems[old]) {
                self.destroy(system);
            }
            if new <= old {
                continue;
            }
            let m = tr.transform;
            let at = m.translation();
            for t in lib.transitions.get(tr.template).into_iter().flatten() {
                if usize::from(t.state) != new {
                    continue;
                }
                if tr
                    .damage_type
                    .is_some_and(|kind| t.types & (1 << kind as usize) == 0)
                {
                    continue;
                }
                let mut positions = t.at.clone();
                if self.models.active
                    && let Some((bone, random)) = &t.bone
                {
                    let bones = self.models.poses.get(&tr.object);
                    let find =
                        |name: &str| bones.and_then(|b| b.get(name)).map(Matrix::translation);
                    positions = if *random {
                        (1..=32)
                            .map_while(|i| find(&format!("{bone}{i:02}")))
                            .collect()
                    } else {
                        find(bone).into_iter().collect()
                    };
                    if positions.is_empty() {
                        positions.push([0.0; 3]);
                    }
                }
                // GameLogicRandomValue(0, boneCount - 1), using client randomness.
                let pick =
                    (self.rng.real(0.0, positions.len() as f32) as usize).min(positions.len() - 1);
                let local = positions[pick];
                if t.system {
                    if let Some(s) = self.attach(&t.name, tr.object) {
                        let i = self.index(s).unwrap();
                        self.systems[i].set_position(local);
                        self.damage.get_mut(&tr.object).unwrap()[new].push(s);
                    }
                } else {
                    let r = m.rotate_vector(local);
                    let pos = [at[0] + r[0], at[1] + r[1], at[2] + r[2]];
                    self.fx_at(&t.name, pos, &IDENTITY, scene, None);
                }
            }
        }
        self.damage.retain(|id, _| core.object(*id).is_some());
    }
    /// `ActiveBody::updateBodyParticleSystems` on each body damage state or aflame
    /// change outside construction, on construction completion and when a topple or
    /// collapse finishes (StructureToppleUpdate, StructureCollapseUpdate): the old body
    /// systems die and the GameData auto fire and smoke systems attach at random
    /// distinct `<Prefix>01..16` bones of the current model (`createParticleSystems`).
    /// While aflame each grows a size (smoke becomes small fire), counts double and
    /// the AutoAflame systems join. A new object starts pristine without systems.
    fn body_particles(&mut self, scene: &Scene) {
        let core = scene.core;
        let lib = self.lib.clone();
        let building = core.construction_report().map(|r| &r.sites);
        for o in core.objects() {
            let id = o.actor.id;
            let Some(damage) = core.body_damage(id) else {
                continue;
            };
            let aflame = core.aflame(id);
            let constructing =
                building.is_some_and(|s| s.get(&id).is_some_and(|s| s.under_construction));
            let key = (damage as u8, aflame, constructing, core.post_collapse(id));
            let entry = (self.body.entry(id)).or_insert(((0, false, false, false), vec![]));
            if entry.0 == key {
                continue;
            }
            entry.0 = key;
            if constructing {
                continue;
            }
            for system in std::mem::take(&mut entry.1) {
                self.destroy(system);
            }
            let (swap, count): (&[usize; 7], i32) = if aflame {
                (&[1, 2, 2, 0, 0, 0, 6], 2)
            } else {
                (&[0, 1, 2, 3, 4, 5, 6], 1)
            };
            let mut started = vec![];
            for (slot, (prefix, _, max)) in lib.body.iter().enumerate() {
                if slot == 6 && !aflame {
                    break;
                }
                let system = &lib.body[swap[slot]].1;
                if prefix.is_empty() || !lib.templates.contains_key(system) {
                    continue;
                }
                let bones = self.models.poses.get(&id);
                let mut positions: Vec<[f32; 3]> = (1..=16)
                    .map_while(|i| {
                        bones
                            .and_then(|b| b.get(&format!("{prefix}{i:02}")))
                            .map(Matrix::translation)
                    })
                    .collect();
                let systems = (max * count).min(positions.len() as i32);
                for i in 0..systems {
                    let pick = self.rng.int(0, systems - i - 1) as usize;
                    let local = positions.remove(pick);
                    if let Some(s) = self.attach(system, id) {
                        let i = self.index(s).unwrap();
                        self.systems[i].set_position(local);
                        started.push(s);
                    }
                }
            }
            self.body.get_mut(&id).unwrap().1 = started;
        }
        self.body.retain(|id, _| core.object(*id).is_some());
    }
    /// The object's model condition flags the game client knows: body damage, construction
    /// and the modules' conditions.
    fn conditions(
        &self,
        core: &rgenerals_sim::objects::World,
        o: &rgenerals_sim::objects::Object,
    ) -> Vec<&'static str> {
        use rgenerals_sim::objects::body::BodyDamage;
        let id = o.actor.id;
        let mut flags = vec![];
        match core.body_damage(id) {
            Some(BodyDamage::Damaged) => flags.push("DAMAGED"),
            Some(BodyDamage::ReallyDamaged) => flags.push("REALLYDAMAGED"),
            Some(BodyDamage::Rubble) => flags.push("RUBBLE"),
            _ => {}
        }
        if core.mine_masked(id) && !flags.contains(&"RUBBLE") {
            flags.push("RUBBLE");
        }
        if let Some(site) = core
            .construction_report()
            .and_then(|r| r.sites.get(&id))
            .filter(|s| s.under_construction)
        {
            flags.push("PARTIALLY_CONSTRUCTED");
            flags.push(if site.percent > 0.0 {
                "ACTIVELY_BEING_CONSTRUCTED"
            } else {
                "AWAITING_CONSTRUCTION"
            });
        }
        flags.extend(core.module_flags(id));
        flags
    }
    /// `W3DModelDraw::recalcBonesForClientParticleSystems` on each condition state
    /// change: the old state's systems stop and the new state's ParticleSysBone
    /// systems attach at their bones, turned like the bone.
    fn bone_particles(&mut self, scene: &Scene) {
        let core = scene.core;
        let lib = self.lib.clone();
        let mut alive = std::collections::HashSet::new();
        for o in core.objects() {
            let draws = match lib.bone_draws.get(o.template) {
                Some(d) if !d.is_empty() => d,
                _ => continue,
            };
            let id = o.actor.id;
            let flags = self.conditions(core, o);
            for (d, draw) in draws.iter().enumerate() {
                alive.insert((id, d));
                let Some(state) = draw.best(&flags) else {
                    continue;
                };
                if self
                    .bone_systems
                    .get(&(id, d))
                    .is_some_and(|(s, _)| *s == state)
                {
                    continue;
                }
                if let Some((_, old)) = self.bone_systems.remove(&(id, d)) {
                    for system in old {
                        self.destroy(system);
                    }
                }
                let mut started = vec![];
                for (name, pos, rot) in &draw.states[state].systems {
                    if let Some(s) = self.attach(name, id) {
                        let i = self.index(s).unwrap();
                        self.systems[i].set_position(*pos);
                        self.systems[i].local.rotate_z(*rot);
                        started.push(s);
                    }
                }
                self.bone_systems.insert((id, d), (state, started));
            }
        }
        self.bone_systems.retain(|k, _| alive.contains(k));
    }
    /// `ParticleSystemManager::update`: each system in creation order.
    fn update(&mut self, scene: &Scene) {
        let mut control: HashMap<u32, [f32; 3]> = HashMap::new();
        let mut dead = vec![];
        let mut i = 0;
        while i < self.systems.len() {
            if !self.update_system(i, scene, &mut control) {
                dead.push(self.systems[i].id);
            }
            i += 1;
        }
        for id in dead {
            let Some(i) = self.index(id) else { continue };
            let s = self.systems.remove(i);
            // ~ParticleSystem: detach from the master/slave and the control particle.
            for other in &mut self.systems {
                if other.slave == Some(id) {
                    other.slave = None;
                }
                if other.master == Some(id) {
                    other.master = None;
                }
                for p in &mut other.particles {
                    if p.controls == Some(id) {
                        p.controls = None;
                    }
                }
            }
            for p in s.particles.iter().filter_map(|p| p.controls) {
                self.destroy(p);
            }
        }
    }
    /// `ParticleSystem::update`: false when the system is done.
    fn update_system(
        &mut self,
        i: usize,
        scene: &Scene,
        control: &mut HashMap<u32, [f32; 3]>,
    ) -> bool {
        let now = self.frame;
        let rng = &mut self.rng;
        let s = &mut self.systems[i];
        if s.delay_left > 0 {
            s.delay_left -= 1;
            return true;
        }
        if s.template.wind != 1 {
            s.update_wind(rng);
        }
        let mut parent = None;
        let mut shrouded = false;
        if let Some(object) = s.attached {
            match scene.object(object) {
                Some((m, at)) => {
                    shrouded = scene.object_fogged(at);
                    parent = Some(m);
                    s.last_pos = s.pos;
                    s.pos = at;
                }
                None => {
                    s.attached = None;
                    let id = s.id;
                    self.destroy(id);
                }
            }
        }
        let s = &mut self.systems[i];
        if let Some(parent) = parent {
            s.transform = if s.local_identity {
                parent
            } else {
                Matrix::mul(&parent, &s.local)
            };
            s.is_identity = false;
        } else if !s.local_identity {
            s.transform = s.local;
            s.is_identity = false;
        } else {
            s.is_identity = true;
        }
        if s.controlled {
            if let Some(&at) = control.get(&s.id) {
                set_translation(&mut s.transform, at);
                s.is_identity = false;
                s.last_pos = s.pos;
                s.pos = at;
            } else {
                s.controlled = false;
            }
        }
        let mut emitted: Vec<(Info, Option<Info>)> = vec![];
        let total: usize = self.systems.iter().map(|s| s.particles.len()).sum();
        let max = self.max_particles.unwrap_or(self.lib.max_particles);
        let rng = &mut self.rng;
        let s = &mut self.systems[i];
        let has_slave = s.slave.is_some();
        if !s.destroyed
            && (s.forever || s.lifetime_left > 0)
            && !shrouded
            && !s.stopped
            && s.master.is_none()
        {
            if s.burst_delay_left == 0 {
                let count =
                    (rng.value(s.template.burst_count) as i32 as f32 * s.count_coeff) as i32;
                for n in 0..count {
                    let info = s.info(n, count, rng);
                    if s.template.above_ground_only
                        && info.pos[2] < scene.ground(info.pos[0], info.pos[1])
                    {
                        continue;
                    }
                    // mergeRelatedParticleSystems draws a fresh master info.
                    let merge = has_slave.then(|| s.info(1, 1, rng));
                    emitted.push((info, merge));
                }
                s.burst_delay_left = rng.value(s.template.burst_delay) as u32;
            } else {
                s.burst_delay_left -= 1;
            }
        }
        let (id, slave, priority, attached) = {
            let s = &self.systems[i];
            (
                s.id,
                s.slave,
                s.template.priority,
                s.template.attached.clone(),
            )
        };
        let mut total = total;
        for (info, merge) in emitted {
            if self.lod_skipped(priority)
                || self.field_full(id)
                || !self.make_room(&mut total, max, priority)
            {
                continue;
            }
            self.serial += 1;
            let mut p = Particle::new(&info, now, self.serial);
            total += 1;
            if let Some(name) = &attached
                && let Some(controlled) = self.create(name, true)
            {
                let c = self.index(controlled).unwrap();
                self.systems[c].controlled = true;
                control.insert(controlled, info.pos);
                p.controls = Some(controlled);
            }
            let me = self.index(id).unwrap();
            self.systems[me].particles.push(p);
            if let (Some(slave), Some(mut merged)) = (slave, merge)
                && let Some(si) = self.index(slave)
            {
                let rng = &mut self.rng;
                let slave_info = self.systems[si].info(1, 1, rng);
                let offset = self.systems[si].template.slave_offset;
                merged.lifetime = slave_info.lifetime;
                merged.size *= slave_info.size;
                merged.size_rate *= slave_info.size_rate;
                merged.size_rate_damping *= slave_info.size_rate_damping;
                merged.angle_z = slave_info.angle_z;
                merged.angular_rate_z = slave_info.angular_rate_z;
                merged.angular_damping = slave_info.angular_damping;
                merged.alpha = slave_info.alpha;
                merged.color = slave_info.color;
                merged.color_scale = slave_info.color_scale;
                merged.pos = add(merged.pos, offset);
                let slave_priority = self.systems[si].template.priority;
                if !self.lod_skipped(slave_priority)
                    && !self.field_full(slave)
                    && self.make_room(&mut total, max, self.systems[si].template.priority)
                {
                    self.serial += 1;
                    let p = Particle::new(&merged, now, self.serial);
                    total += 1;
                    let si = self.index(slave).unwrap();
                    self.systems[si].particles.push(p);
                }
            }
        }
        let i = self.index(id).unwrap();
        let mut gone = vec![];
        {
            let s = &mut self.systems[i];
            let gravity = s.template.gravity;
            let mut center = s.local.translation();
            if let Some(attached) = s.attached
                && let Some((_, at)) = scene.object(attached)
            {
                center = add(center, at);
            }
            let mut particles = std::mem::take(&mut s.particles);
            particles.retain_mut(|p| {
                if gravity != 0.0 {
                    p.accel[2] += gravity;
                }
                let alive = p.update(s, center, now);
                if let Some(c) = p.controls {
                    if alive {
                        control.insert(c, p.pos);
                    } else {
                        gone.push(c);
                    }
                }
                alive
            });
            s.particles = particles;
        }
        for c in gone {
            control.remove(&c);
            self.destroy(c);
        }
        let s = &mut self.systems[i];
        if s.destroyed && s.particles.is_empty() {
            return false;
        }
        if !s.forever {
            s.lifetime_left = s.lifetime_left.saturating_sub(1);
            if !s.particles.is_empty() {
                return true;
            }
            if s.lifetime_left == 0 {
                return false;
            }
        }
        true
    }
    /// `GameLODManager::setDynamicLODLevel`: a new level restarts the skip count.
    pub fn set_dynamic_lod(&mut self, level: usize) {
        if level != self.dynamic_level {
            self.dynamic_level = level.min(VERY_HIGH);
            self.generations = 0;
        }
    }
    /// `createParticle`'s dynamic LOD check: below the level's MinParticlePriority
    /// nothing is made, and below MinParticleSkipPriority only every particle whose
    /// generation count (`isParticleSkipped`) has all the ParticleSkipMask bits.
    fn lod_skipped(&mut self, priority: u8) -> bool {
        let lod = self.lib.dynamic_lods[self.dynamic_level];
        if priority < lod.min_priority {
            return true;
        }
        if priority < lod.min_skip_priority {
            self.generations = self.generations.wrapping_add(1);
            return self.generations & lod.skip_mask != lod.skip_mask;
        }
        false
    }
    /// `createParticle`'s field check: a ground-aligned AREA_EFFECT system that has
    /// particles makes no more while the last draw showed over MaxFieldParticleCount.
    fn field_full(&self, id: u32) -> bool {
        self.index(id).is_some_and(|i| {
            let s = &self.systems[i];
            s.template.priority == AREA_EFFECT
                && s.template.ground_aligned
                && !s.particles.is_empty()
                && self.field_count > self.lib.max_field
        })
    }
    /// `createParticle`'s MaxParticleCount check: past the limit the original removes
    /// that many of the oldest lower-priority particles and still creates nothing.
    fn make_room(&mut self, total: &mut usize, max: usize, priority: u8) -> bool {
        if priority >= 13 {
            return true;
        }
        if max == 0 {
            return false;
        }
        let excess = total.saturating_sub(max);
        if excess == 0 {
            return true;
        }
        for _ in 0..excess {
            let oldest = (1..priority).find_map(|level| {
                self.systems
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.template.priority == level)
                    .flat_map(|(i, s)| {
                        s.particles
                            .iter()
                            .enumerate()
                            .map(move |(k, p)| (p.serial, i, k))
                    })
                    .min()
            });
            if let Some((_, i, k)) = oldest {
                let p = self.systems[i].particles.remove(k);
                if let Some(c) = p.controls {
                    self.destroy(c);
                }
                *total -= 1;
            }
        }
        false
    }
}

/// One vertex of the particle pass, in view space (game x, z, y).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}
/// A run of triangles sharing a texture and a shader.
#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    pub texture: String,
    pub shader: Shader,
    /// Drawn over everything (depth compare PASS_ALWAYS).
    pub always: bool,
    pub range: std::ops::Range<u32>,
    /// Heat smudges: the scene drawn so far, resampled (W3DSmudgeManager).
    pub smudge: bool,
}

/// `doParticles`' heat smudges for W3DSmudgeManager::render: each particle of a
/// system whose texture starts with "SMUD" (not a DRAWABLE one) within the view
/// becomes a camera-facing square of the particle's size, four triangles around its
/// center. Its corners sample the scene where they lie on screen, the center that
/// point moved by a random offset (only its x part, for both axes, as the original
/// does), zeroed per axis when a corner falls off the view. The corners are clear and
/// the center the particle's opacity, tinted 0xffeedd.
pub fn smudges(
    particles: &mut Particles,
    camera: &crate::camera::Camera,
    lift: f32,
    vertices: &mut Vec<Vertex>,
    batches: &mut Vec<Batch>,
) {
    let [_, right, up] = camera.basis();
    let start = vertices.len() as u32;
    let clamp = [1.0, camera.view_rows() / crate::render::HEIGHT];
    let tint = [1.0, 0xee as f32 / 255.0, 0xdd as f32 / 255.0];
    let Particles { systems, rng, .. } = particles;
    for s in systems.iter() {
        let t = &s.template;
        if t.unported().is_some() || !t.texture.starts_with("SMUD") {
            continue;
        }
        for p in &s.particles {
            let center = [p.pos[0], p.pos[2] + lift, p.pos[1]];
            if !camera.sees(center, p.size) {
                continue;
            }
            let mut offset = [rng.real(-0.06, 0.06), rng.real(-0.03, 0.03)];
            // vertex_offsets: top left, bottom left, bottom right, top right.
            let corners = [(-0.5, 0.5), (-0.5, -0.5), (0.5, -0.5), (0.5, 0.5)]
                .map(|(x, y)| add(center, add(scale(right, x * p.size), scale(up, y * p.size))));
            let Some(uv) = corners
                .iter()
                .map(|&c| {
                    camera
                        .project(c)
                        .map(|[x, y]| [x / crate::render::WIDTH, y / crate::render::HEIGHT])
                })
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            for c in &uv {
                for axis in 0..2 {
                    if c[axis] > clamp[axis] || c[axis] < 0.0 {
                        offset[axis] = 0.0;
                    }
                }
            }
            let span = [uv[3][0] - uv[0][0], uv[1][1] - uv[0][1]];
            let middle = [
                uv[0][0] + span[0] * (0.5 + offset[0]),
                uv[0][1] + span[1] * (0.5 + offset[0]),
            ];
            let opacity = (p.alpha * 255.0).clamp(0.0, 255.0).trunc() / 255.0;
            let corner = |i: usize| Vertex {
                position: corners[i],
                uv: uv[i],
                color: [tint[0], tint[1], tint[2], 0.0],
            };
            let mid = Vertex {
                position: center,
                uv: middle,
                color: [tint[0], tint[1], tint[2], opacity],
            };
            // Top, right, bottom and left triangles about the center.
            for (a, b) in [(0, 3), (3, 2), (2, 1), (1, 0)] {
                vertices.extend([corner(a), mid, corner(b)]);
            }
        }
    }
    let end = vertices.len() as u32;
    if end > start {
        batches.push(Batch {
            texture: String::new(),
            shader: Shader::Alpha,
            always: false,
            range: start..end,
            smudge: true,
        });
    }
}

/// InGameUI GuardAreaRadiusCursor's Texture.
/// A `RadiusDecal`: the texture spans `radius * 2` around the center, wrapped over
/// the terrain as a grid of cells, alpha blended (SHADOW_ALPHA_DECAL) or added
/// (SHADOW_ADDITIVE_DECAL) in `color`.
#[allow(clippy::too_many_arguments)]
pub fn radius_decal(
    texture: &str,
    additive: bool,
    center: [f32; 3],
    radius: f32,
    color: [f32; 4],
    height: impl Fn(f32, f32) -> f32,
    lift: f32,
    vertices: &mut Vec<Vertex>,
    batches: &mut Vec<Batch>,
) {
    const CELLS: usize = 16;
    let start = vertices.len() as u32;
    let point = |i: usize, j: usize| {
        let (u, v) = (i as f32 / CELLS as f32, j as f32 / CELLS as f32);
        let (x, y) = (
            center[0] + (u * 2.0 - 1.0) * radius,
            center[1] + (1.0 - v * 2.0) * radius,
        );
        Vertex {
            position: [x, height(x, y) + lift, y],
            uv: [u, v],
            color,
        }
    };
    for i in 0..CELLS {
        for j in 0..CELLS {
            let (a, b, c, d) = (
                point(i, j),
                point(i + 1, j),
                point(i + 1, j + 1),
                point(i, j + 1),
            );
            vertices.extend([a, b, c, a, c, d]);
        }
    }
    batches.push(Batch {
        texture: texture.to_ascii_lowercase(),
        shader: if additive {
            Shader::Additive
        } else {
            Shader::Alpha
        },
        always: false,
        range: start..vertices.len() as u32,
        smudge: false,
    });
}
/// `REAL_TO_INT` (`fast_float_trunc`, then `fistp`): a NaN or out-of-range value
/// becomes the x86 integer indefinite.
fn real_to_int(x: f32) -> i32 {
    let x = x.trunc();
    if x.is_finite() && (-2_147_483_648.0..2_147_483_648.0).contains(&x) {
        x as i32
    } else {
        i32::MIN
    }
}
/// `Shadow::setColor` and `setOpacity`'s decal diffuse. An alpha decal takes the
/// opacity as alpha. An additive one scales the channels by it but ORs all three
/// into the low byte: a stock grid decal's R:32 G:64 B:128 draws pure blue (224),
/// and the Spy Drone's 0/0 opacity (ShroudClearingRange 0) becomes 0x80000000,
/// whose overflowing products OR into (112, 112, 224).
pub fn decal_color(rgb: [f32; 3], opacity: f32, additive: bool) -> [f32; 4] {
    if !additive {
        return [rgb[0], rgb[1], rgb[2], (opacity * 255.0).round() / 255.0];
    }
    let scale = real_to_int(255.0 * opacity) as u32 as f32 / 255.0;
    let diffuse = rgb
        .map(|c| real_to_int((c * 255.0).round() * scale) as u32)
        .into_iter()
        .fold(0, |a, c| a | c);
    let byte = |shift: u32| ((diffuse >> shift) & 0xff) as f32 / 255.0;
    [byte(16), byte(8), byte(0), 1.0]
}
/// `RadiusDecal::update`: the opacity throbs between OpacityMin and OpacityMax over
/// OpacityThrobTime frames of the logic clock.
pub fn throb(frame: u32, min: f32, max: f32, period: u32) -> f32 {
    let period = period.max(1);
    let theta = TAU * (frame % period) as f32 / period as f32;
    let percent = 0.5 * (theta.sin() + 1.0);
    ((min + percent * (max - min)) * 255.0) as i32 as f32 / 255.0
}

/// `W3DWaypointBuffer`'s line: EXLaser.tga on a SegmentedLineClass.
pub const WAYPOINT_LINE_TEXTURE: &str = "exlaser.tga";

/// A SegmentedLineClass's (or Line3DClass's) look: texture, shader, width, color and
/// opacity, TILED_TEXTURE_MAP tile factor, the current UV offset and whether it draws
/// over everything.
#[derive(Debug, Clone, PartialEq)]
pub struct LineStyle {
    pub texture: String,
    pub shader: Shader,
    pub width: f32,
    pub color: [f32; 3],
    pub alpha: f32,
    pub tile: f32,
    pub offset: [f32; 2],
    pub always: bool,
}
impl LineStyle {
    /// `W3DWaypointBuffer::setDefaultLineStyle`: EXLaser.tga, width 1.5, (0.25, 0.5,
    /// 1.0), one tile per segment.
    pub fn waypoint() -> Self {
        LineStyle {
            texture: WAYPOINT_LINE_TEXTURE.into(),
            shader: Shader::Additive,
            width: 1.5,
            color: [0.25, 0.5, 1.0],
            alpha: 1.0,
            tile: 1.0,
            offset: [0.0; 2],
            always: true,
        }
    }
}

/// `SegLineRendererClass` with TILED_TEXTURE_MAP: a camera-facing ribbon of the
/// style's width through the points, u across the width and v `tile` tiles per point,
/// both shifted by the UV offset, in one color.
pub fn segmented_line(
    points: &[[f32; 3]],
    style: &LineStyle,
    eye: [f32; 3],
    lift: f32,
    vertices: &mut Vec<Vertex>,
    batches: &mut Vec<Batch>,
) {
    if points.len() < 2 {
        return;
    }
    let start = vertices.len() as u32;
    let view: Vec<[f32; 3]> = points.iter().map(|p| [p[0], p[2] + lift, p[1]]).collect();
    let n = view.len();
    let side = |k: usize| {
        let (a, b) = (view[k.saturating_sub(1)], view[(k + 1).min(n - 1)]);
        let along = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let to_eye = [
            eye[0] - view[k][0],
            eye[1] - view[k][1],
            eye[2] - view[k][2],
        ];
        scale(normalize(cross(along, to_eye)), style.width / 2.0)
    };
    let c = style.color;
    let rgba = [c[0], c[1], c[2], style.alpha];
    let [du, dv] = style.offset;
    for k in 0..n - 1 {
        let (sa, sb) = (side(k), side(k + 1));
        let v = |p: [f32; 3], u: f32, t: usize| Vertex {
            position: p,
            uv: [u + du, t as f32 * style.tile + dv],
            color: rgba,
        };
        let (a0, a1) = (
            v(add(view[k], sa), 0.0, k),
            v(add(view[k], scale(sa, -1.0)), 1.0, k),
        );
        let (b0, b1) = (
            v(add(view[k + 1], sb), 0.0, k + 1),
            v(add(view[k + 1], scale(sb, -1.0)), 1.0, k + 1),
        );
        vertices.extend([a0, a1, b1, a0, b1, b0]);
    }
    batches.push(Batch {
        texture: style.texture.clone(),
        shader: style.shader,
        always: style.always,
        range: start..vertices.len() as u32,
        smudge: false,
    });
}

/// `W3DParticleSystemManager::doParticles`: each system's particles as camera-facing
/// quads (PointGroupClass QUADS, rotated by the quantized angle; flat on the ground
/// when IsGroundAligned) or a STREAK line through them (StreakLineClass, u across the
/// width). DRAWABLE and SMUDGE systems are not drawn, nor the systems whose texture
/// starts with "SMUD", which are the heat effects' screen smudges (`smudges`).
/// Also returns the drawn particles of ground-aligned AREA_EFFECT systems, which
/// the caller stores as `field_count`. Point particles outside the view-space
/// `visible` box (`getMaximumVisibleBox`) are culled, as in `doParticles`.
pub fn geometry(
    particles: &Particles,
    eye: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    lift: f32,
    visible: [[f32; 3]; 2],
) -> (Vec<Vertex>, Vec<Batch>, u32) {
    let view = |p: [f32; 3]| [p[0], p[2] + lift, p[1]];
    let mut vertices: Vec<Vertex> = vec![];
    let mut batches: Vec<Batch> = vec![];
    let mut field = 0;
    let center: [f32; 3] = std::array::from_fn(|i| (visible[0][i] + visible[1][i]) / 2.0);
    let extent: [f32; 3] = std::array::from_fn(|i| (visible[1][i] - visible[0][i]) / 2.0);
    let inside =
        |c: [f32; 3], size: f32| (0..3).all(|i| (c[i] - center[i]).abs() <= extent[i] + size);
    for s in &particles.systems {
        let t = &s.template;
        if s.particles.is_empty()
            || t.shader == Shader::Invalid
            || !matches!(t.kind, Kind::Particle | Kind::Streak | Kind::VolumeParticle)
            || t.texture.starts_with("SMUD")
        {
            continue;
        }
        let start = vertices.len() as u32;
        let rgba = |p: &Particle| [p.color[0], p.color[1], p.color[2], p.alpha];
        if t.kind == Kind::Streak && s.particles.len() >= 2 {
            let points: Vec<[f32; 3]> = s.particles.iter().map(|p| view(p.pos)).collect();
            let n = points.len();
            let edge = |k: usize| {
                let (a, b) = (points[k.saturating_sub(1)], points[(k + 1).min(n - 1)]);
                let along = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let to_eye = [
                    eye[0] - points[k][0],
                    eye[1] - points[k][1],
                    eye[2] - points[k][2],
                ];
                let side = normalize(cross(along, to_eye));
                scale(side, s.particles[k].size / 2.0)
            };
            for k in 0..n - 1 {
                let (sa, sb) = (edge(k), edge(k + 1));
                let (a, b) = (points[k], points[k + 1]);
                let (ca, cb) = (rgba(&s.particles[k]), rgba(&s.particles[k + 1]));
                let v = |p: [f32; 3], u: f32, color: [f32; 4]| Vertex {
                    position: p,
                    uv: [u, 0.0],
                    color,
                };
                let (a0, a1) = (v(add(a, sa), 0.0, ca), v(add(a, scale(sa, -1.0)), 1.0, ca));
                let (b0, b1) = (v(add(b, sb), 0.0, cb), v(add(b, scale(sb, -1.0)), 1.0, cb));
                vertices.extend([a0, a1, b1, a0, b1, b0]);
            }
        } else {
            // PointGroupClass::RenderVolumeParticle: a VOLUME_PARTICLE system draws
            // OPTIMUM_VOLUME_PARTICLE_DEPTH (6) unattenuated copies, the t-th moved
            // toward the camera by t * size * 0.1 / depth, where size is the first
            // particle's (`*current_size`) for every particle.
            let depth = if t.kind == Kind::VolumeParticle { 6 } else { 1 };
            let first = s.particles.first().map_or(0.0, |p| p.size);
            for layer in 0..depth {
                let shift = layer as f32 * first * (0.1 / depth as f32);
                for p in &s.particles {
                    let c = view(p.pos);
                    if !inside(c, p.size) {
                        continue;
                    }
                    if layer == 0 && t.priority == AREA_EFFECT && t.ground_aligned {
                        field += 1;
                    }
                    let c = if shift != 0.0 {
                        add(
                            c,
                            scale(
                                normalize([eye[0] - c[0], eye[1] - c[1], eye[2] - c[2]]),
                                shift,
                            ),
                        )
                    } else {
                        c
                    };
                    // The uint8 angle of the point group's orientation table.
                    let q = ((p.angle * 255.0 / TAU) as i32 as u8) as f32 * TAU / 256.0;
                    let (sin, cos) = q.sin_cos();
                    let (x_axis, y_axis) = if t.ground_aligned {
                        ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0])
                    } else {
                        (right, up)
                    };
                    let corner = |x: f32, y: f32, uv: [f32; 2]| {
                        let (rx, ry) = (x * cos - y * sin, x * sin + y * cos);
                        Vertex {
                            position: add(
                                c,
                                add(scale(x_axis, rx * p.size), scale(y_axis, ry * p.size)),
                            ),
                            uv,
                            color: rgba(p),
                        }
                    };
                    let q0 = corner(-0.5, 0.5, [0.0, 0.0]);
                    let q1 = corner(-0.5, -0.5, [0.0, 1.0]);
                    let q2 = corner(0.5, -0.5, [1.0, 1.0]);
                    let q3 = corner(0.5, 0.5, [1.0, 0.0]);
                    vertices.extend([q0, q1, q2, q0, q2, q3]);
                }
            }
        }
        let end = vertices.len() as u32;
        if end == start {
            continue;
        }
        let texture = t.texture.to_ascii_lowercase();
        match batches.last_mut() {
            Some(b)
                if b.texture == texture
                    && b.shader == t.shader
                    && !b.always
                    && b.range.end == start =>
            {
                b.range.end = end;
            }
            _ => batches.push(Batch {
                texture,
                shader: t.shader,
                always: false,
                range: start..end,
                smudge: false,
            }),
        }
    }
    w3d::geometry(particles, right, up, view, &mut vertices, &mut batches);
    traces::geometry(particles, eye, lift, &mut vertices, &mut batches);
    special::geometry(particles, eye, lift, &mut vertices, &mut batches);
    for (style, points) in &particles.lines {
        segmented_line(points, style, eye, lift, &mut vertices, &mut batches);
    }
    (vertices, batches, field)
}

/// A decoded particle texture (top mip, RGBA8).
pub struct Image {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
/// The stock textures of every drawn particle template, the waypoint line, the
/// InGameUI radius cursors and the logic's radius decals.
pub fn load_textures(
    lib: &Library,
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    bar: &rgenerals_scenario::templates::ControlBar,
) -> Vec<Image> {
    let mut names = lib.textures();
    names.push(WAYPOINT_LINE_TEXTURE.into());
    names.extend(bar.radius_cursors.values().map(|c| c.texture.clone()));
    names.extend(bar.decal_textures.iter().cloned());
    names.extend(lib.special.textures());
    let mut images = images(vfs, names);
    images.push(Image {
        name: "vfx-white".into(),
        width: 1,
        height: 1,
        rgba: vec![255; 4],
    });
    images
}
/// The named textures the install has, decoded.
pub fn images(vfs: &rgenerals_assets::vfs::VirtualFileSystem, names: Vec<String>) -> Vec<Image> {
    names
        .into_iter()
        .filter_map(|name| {
            let t = rgenerals_assets::texture::load(vfs, &name).ok()?;
            Some(Image {
                name,
                width: t.image.width,
                height: t.image.height,
                rgba: t.image.rgba,
            })
        })
        .collect()
}

const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x4];

/// The particle pass: one pipeline per sprite shader, depth tested without writes.
pub struct Gpu {
    pipelines: Vec<((Shader, bool), wgpu::RenderPipeline)>,
    textures: HashMap<String, wgpu::BindGroup>,
    buffer: wgpu::Buffer,
    capacity: u64,
    layout: wgpu::BindGroupLayout,
    /// The smudges' _PresetAlphaShader over the scene copy, clamped and filtered.
    smudge: wgpu::RenderPipeline,
    clamp: wgpu::Sampler,
    format: wgpu::TextureFormat,
    /// The scene copy the smudges sample, sized to the target.
    background: Option<(wgpu::Texture, wgpu::BindGroup)>,
}
impl Gpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        camera: &wgpu::BindGroupLayout,
        images: &[Image],
    ) -> Self {
        use wgpu::util::DeviceExt;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particle sprite layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("particle sprite repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bind = |width, height, rgba: &[u8]| {
            let view = device
                .create_texture_with_data(
                    queue,
                    &wgpu::TextureDescriptor {
                        label: Some("particle sprite"),
                        size: wgpu::Extent3d {
                            width,
                            height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    },
                    wgpu::util::TextureDataOrder::LayerMajor,
                    rgba,
                )
                .create_view(&Default::default());
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("particle sprite"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                ],
            })
        };
        let textures = images
            .iter()
            .map(|i| (i.name.clone(), bind(i.width, i.height, &i.rgba)))
            .collect();
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("particle pipeline layout"),
            bind_group_layouts: &[Some(camera), Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("particles"),
            source: wgpu::ShaderSource::Wgsl(include_str!("particle.wgsl").into()),
        });
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX_ATTRIBUTES,
        };
        let component = |src, dst| wgpu::BlendComponent {
            src_factor: src,
            dst_factor: dst,
            operation: wgpu::BlendOperation::Add,
        };
        use wgpu::BlendFactor as F;
        let pipelines = [
            (
                (Shader::Additive, true),
                component(F::One, F::One),
                "fs_main",
            ),
            (
                (Shader::Additive, false),
                component(F::One, F::One),
                "fs_main",
            ),
            (
                (Shader::Alpha, false),
                component(F::SrcAlpha, F::OneMinusSrcAlpha),
                "fs_main",
            ),
            (
                (Shader::AlphaTest, false),
                component(F::SrcAlpha, F::OneMinusSrcAlpha),
                "fs_test",
            ),
            (
                (Shader::Multiply, false),
                component(F::Zero, F::Src),
                "fs_main",
            ),
            (
                (Shader::Invalid, false),
                component(F::SrcAlpha, F::OneMinusSrcAlpha),
                "fs_smudge",
            ),
        ]
        .map(|(kind, color, entry)| {
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("particle sprites"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: std::slice::from_ref(&vertex_layout),
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: crate::terrain::DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(if kind.1 {
                        wgpu::CompareFunction::Always
                    } else {
                        wgpu::CompareFunction::LessEqual
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState {
                            color,
                            alpha: component(F::Zero, F::One),
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
            (kind, pipeline)
        })
        .into();
        let mut pipelines: Vec<_> = pipelines;
        let smudge = pipelines.pop().unwrap().1;
        let clamp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("smudge background"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let capacity = 4096 * std::mem::size_of::<Vertex>() as u64;
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("particle vertices"),
            contents: &vec![0; capacity as usize],
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        Gpu {
            pipelines,
            textures,
            buffer,
            capacity,
            layout,
            smudge,
            clamp,
            format,
            background: None,
        }
    }
    /// Copies the target drawn so far for the smudges to sample.
    pub fn copy_background(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
    ) {
        let size = target.size();
        if self
            .background
            .as_ref()
            .is_none_or(|(t, _)| t.size() != size)
        {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("smudge background"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("smudge background"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.clamp),
                    },
                ],
            });
            self.background = Some((texture, group));
        }
        let (background, _) = self.background.as_ref().unwrap();
        encoder.copy_texture_to_texture(target.as_image_copy(), background.as_image_copy(), size);
    }
    /// Draws the uploaded smudge batches over the copied background.
    pub fn draw_smudges(&self, pass: &mut wgpu::RenderPass<'_>, batches: &[Batch]) {
        let Some((_, group)) = &self.background else {
            return;
        };
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.set_pipeline(&self.smudge);
        pass.set_bind_group(1, group, &[]);
        for b in batches.iter().filter(|b| b.smudge) {
            pass.draw(b.range.clone(), 0..1);
        }
    }
    /// Upload this frame's particle vertices (before the pass begins).
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, vertices: &[Vertex]) {
        let bytes: &[u8] = bytemuck::cast_slice(vertices);
        if bytes.len() as u64 > self.capacity {
            self.capacity = (bytes.len() as u64).next_power_of_two();
            self.buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("particle vertices"),
                size: self.capacity,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.buffer, 0, bytes);
        }
    }
    /// Draw the uploaded batches; the camera is bound at group 0.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, batches: &[Batch]) {
        if batches.is_empty() {
            return;
        }
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        for b in batches.iter().filter(|b| !b.smudge) {
            let Some((_, pipeline)) = self
                .pipelines
                .iter()
                .find(|(s, _)| *s == (b.shader, b.always))
            else {
                continue;
            };
            pass.set_pipeline(pipeline);
            // A texture missing from the install draws nothing.
            let Some(texture) = self.textures.get(&b.texture) else {
                continue;
            };
            pass.set_bind_group(1, texture, &[]);
            pass.draw(b.range.clone(), 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A cull box that keeps every particle.
    const EVERYWHERE: [[f32; 3]; 2] = [[-1e9; 3], [1e9; 3]];

    /// Local integration of StealthDetectorUpdate's IR effects: a Troop Crawler pings
    /// every scan, loudly once Jarmen Kell's stealth is in range. Each ping attaches
    /// the IRLenzflare beacon at the IRFX position, and the ping sounds resolve
    /// to IRPing and IRPingLoud.
    #[test]
    fn stock_troop_crawler_pings_its_ir_beacon() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, x, y| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, y, 40.0],
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 300,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "ChinaVehicleTroopCrawler", 450.0, 450.0),
                object(2, 2, "GLAInfantryJarmenKell", 520.0, 450.0)],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(Library::load(&catalog, &prepared.templates, vfs));
        let crawler = prepared
            .templates
            .iter()
            .position(|t| t.name == "ChinaVehicleTroopCrawler")
            .unwrap();
        let (names, offset) = lib.detectors[crawler].clone().unwrap();
        assert_eq!(names[2], "IRLenzflare");
        // The model names its bone IRFX01, and a start index of 0 looks up the bare
        // IRFX only, so the original's default position stays.
        assert_eq!(offset, [-1.66, 5.5, 15.0]);
        let triggers = crate::sounds::Triggers::load(&catalog, &prepared.templates);
        let sound = |field| {
            let source =
                rgenerals_sim::objects::SoundSource::module("StealthDetectorUpdate", field);
            triggers.source(crawler, &source).map(str::to_owned)
        };
        assert_eq!(sound("PingSound").as_deref(), Some("IRPing"));
        assert_eq!(sound("LoudPingSound").as_deref(), Some("IRPingLoud"));
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        let mut pings = vec![];
        while player.world.tick() < 300 {
            player.single_step();
            for n in player.world.core().notices() {
                if let rgenerals_sim::objects::Notice::DetectorPing {
                    detector: 1, found, ..
                } = n
                {
                    pings.push((player.world.tick(), *found));
                    let p = player.particles.as_ref().unwrap();
                    assert!(
                        p.systems
                            .iter()
                            .any(|s| s.template.name == "IRLenzflare" && s.attached == Some(1))
                    );
                }
            }
        }
        assert!(pings.len() > 5, "{pings:?}");
        assert!(!pings[0].1 && pings.last().unwrap().1, "{pings:?}");
    }

    // Local integration: use the same draw bindings, animation metadata and bone
    // preparation as the game client, without a renderer or window.
    pub(super) fn bind_models(
        player: &mut crate::playback::Playback,
        vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    ) {
        let templates: std::collections::BTreeSet<_> =
            player.world.core().objects().map(|o| o.template).collect();
        let mut bound = vec![];
        for i in templates {
            let t = &player.templates[i];
            let mut draws = vec![];
            if let Some(draw) = &t.draw {
                draws.push((t.name.clone(), draw));
            }
            if let Some(extra) = player.control_bar.additional_draws.get(&t.name) {
                for (index, draw) in extra.iter().enumerate() {
                    draws.push((format!("{}:DRAW{index}", t.name), draw));
                }
            }
            if let Some(draw) = player.control_bar.scaffolds.get(&t.name) {
                draws.push((format!("{}:SCAFFOLD", t.name), draw));
            }
            for (key, draw) in draws {
                let mut metrics = std::collections::BTreeMap::new();
                let names: std::collections::BTreeSet<_> = draw
                    .condition_models
                    .iter()
                    .chain(&draw.transitions)
                    .map(|s| s.model.to_ascii_lowercase())
                    .collect();
                for name in names {
                    if let Ok(model) =
                        rgenerals_assets::w3d::load(vfs, &format!("art/w3d/{name}.w3d"))
                    {
                        crate::prepare_model_anim(vfs, &model, draw, &mut metrics, false);
                    }
                }
                bound.push((
                    key,
                    crate::draw_state::Binding::new(draw.clone(), metrics, vec![i], false),
                ));
            }
        }
        for (key, binding) in bound {
            player.bind(key, binding);
        }
        player
            .particles
            .as_mut()
            .unwrap()
            .prepare_models(vfs, &player.model_states);
    }

    /// Stock data: a powered Patriot's missiles trail MissileExhaust (with its MissileLenzflare
    /// slave) while they fly and leave WeaponFX_RocketBuggyMissileDetonation's
    /// explosion systems where they hit the Crusader.
    /// The first weapon detonation of `unit` force-firing from (x, 485) at the
    /// Winding River riverbed under the KandaharBridge (2060, 485), and the deck and
    /// riverbed heights under it.
    fn winding_river_bridge_detonation(unit: &str, x: f32) -> Option<([f32; 3], f32, f32)> {
        let install = rgenerals_assets::install::local()?;
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 400,
            "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": unit,
                "position": [x, 485.0, 0.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group",
                    "new_group": true, "objects": [1]}},
                {"tick": 1, "player": 1, "message": {"type": "do_force_attack_ground",
                    "position": [2060.0, 485.0, 0.0]}}],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true},
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let mut blasts = vec![];
        for _ in 0..400 {
            player.single_step();
            blasts.extend(player.world.core().detonations().iter().map(|d| d.1));
        }
        let terrain = player.world.core().terrain().unwrap();
        let b = *blasts.first().expect("a detonation");
        let layer = terrain.highest_layer_for_destination([b[0], b[1], 9999.0]);
        let deck = terrain.layer_height(b[0], b[1], layer);
        let riverbed = terrain.sample(b[0], b[1]).unwrap().height;
        Some((b, deck, riverbed))
    }

    /// Local integration on Winding River: a Tomahawk force-fired at the riverbed under
    /// the KandaharBridge comes down through the deck, where MissileAIUpdate::update's
    /// layer check (armed, dropping from the bridge layer to the ground while still
    /// over the bridge) detonates it 2 above the deck. The detonation FX play there.
    #[test]
    fn stock_tomahawk_detonates_on_the_bridge_deck_above_its_target() {
        let Some((b, deck, riverbed)) =
            winding_river_bridge_detonation("AmericaVehicleTomahawk", 2320.0)
        else {
            return;
        };
        assert!(
            (b[2] - (deck + 2.0)).abs() < 0.01,
            "{b:?} deck {deck} riverbed {riverbed}"
        );
        assert!(deck > riverbed + 30.0);
    }

    /// The same for an Inferno Cannon shell: DumbProjectileBehavior::update's layer check.
    #[test]
    fn stock_inferno_shell_detonates_on_the_bridge_deck_above_its_target() {
        let Some((b, deck, riverbed)) =
            winding_river_bridge_detonation("ChinaVehicleInfernoCannon", 2320.0)
        else {
            return;
        };
        assert!(
            (b[2] - (deck + 2.0)).abs() < 0.01,
            "{b:?} deck {deck} riverbed {riverbed}"
        );
        assert!(deck > riverbed + 30.0);
    }

    #[test]
    fn stock_patriot_and_crusader_fire_explode_damage_and_kill() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, player: u32, unit: &str, at: [f32; 2]| {
            serde_json::json!({"id": id, "player": player, "unit": unit,
                "position": [at[0], at[1], 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 900,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "AmericaPatriotBattery", [500.0, 500.0]),
                object(2, 2, "AmericaTankCrusader", [640.0, 500.0]),
                object(3, 1, "AmericaPowerPlant", [500.0, 750.0])],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}],
                "shroud_disabled": true},
        });
        let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Library::load(&catalog, &prepared.templates, vfs);
        let patriot = prepared
            .templates
            .iter()
            .position(|t| t.name == "AmericaPatriotBattery")
            .unwrap();
        let weapon = lib.slots[patriot][0][0].clone().unwrap();
        let fx = &lib.weapons[&weapon];
        assert_eq!(fx.exhaust[0].as_deref(), Some("MissileExhaust"));
        assert_eq!(
            fx.detonation[0].as_deref(),
            Some("WeaponFX_RocketBuggyMissileDetonation")
        );
        assert!(lib.textures().contains(&"excontrail.tga".to_owned()));
        let images = load_textures(&lib, vfs, &prepared.control_bar);
        assert!(
            images.iter().any(|i| i.name == WAYPOINT_LINE_TEXTURE),
            "W3DWaypointBuffer's EXLaser.tga"
        );
        assert!(
            images.iter().any(|i| i.name == "sccguard_generic.tga"),
            "GuardAreaRadiusCursor's SCCGuard_Generic"
        );
        let transitions = |name: &str| {
            let i = prepared
                .templates
                .iter()
                .position(|t| t.name == name)
                .unwrap();
            lib.transitions[i].clone()
        };
        // Bone:None RandomBone:No falls back to the Loc; ReallyDamaged slots 1..3.
        // WeaponFireFXBone PRIMARY TurretMS: the Crusader's muzzle, ahead of the hull.
        let crusader = prepared
            .templates
            .iter()
            .position(|t| t.name == "AmericaTankCrusader")
            .unwrap();
        let muzzle = lib.fire_bones[crusader][0][0];
        let turret = lib.turrets[crusader].unwrap();
        // A quarter turn of the turret carries the muzzle off the hull's axis.
        let turned = turret.apply(muzzle, std::f32::consts::FRAC_PI_2, 0.0);
        assert!(turned[1].abs() > 15.0, "{turned:?}");
        assert!(muzzle[0] > 25.0 && muzzle[2] > 5.0, "{muzzle:?}");
        let gun = &lib.weapons[lib.slots[crusader][0][0].as_ref().unwrap()];
        assert!(!gun.contact);
        let flash: Vec<String> = lib.fx[gun.fire[0].as_ref().unwrap()]
            .iter()
            .map(|n| n.name.clone())
            .collect();
        assert!(!flash.is_empty());
        let plant = transitions("AmericaPowerPlant");
        assert_eq!(plant.len(), 4);
        assert!(plant.iter().all(|t| t.system && t.at == [[0.0; 3]]));
        assert_eq!(plant[3].name, "StructureTransitionSmallShockwave");
        // A Loc FX list, then a PSys on one of the numbered random bones.
        let crusader = transitions("AmericaTankCrusader");
        assert_eq!(
            (
                crusader[0].state,
                crusader[0].system,
                crusader[0].name.as_str()
            ),
            (2, false, "FX_BattleMasterDamageTransition")
        );
        assert!(crusader[1].system && crusader[1].at.len() > 1);
        let mut player = crate::playback::Playback::new(prepared, false);
        // getStdGuardRange: VisionRange 150 x GuardInnerModifierHuman 1.8.
        let guard = player.world.core().std_guard_range(2).unwrap();
        assert!((guard - 270.0).abs() < 1e-3, "{guard}");
        player.particles = Some(Particles::new(Arc::new(lib)));
        let (mut trailed, mut exploded) = (false, false);
        let mut deaths = vec![];
        let mut smoked = false;
        let mut flashed = false;
        bind_models(&mut player, vfs);
        let mut posed_muzzle = false;
        let mut recoiled = false;
        let mut restored = false;
        for _ in 0..900 {
            player.single_step();
            if let Some(systems) = player.particles.as_ref().unwrap().damage.get(&2) {
                // The REALLY_DAMAGED smoke column stays attached until the RUBBLE change.
                let state = player.world.core().body_damage(2).map(|d| d as usize);
                smoked |= state == Some(2) && systems[2].len() == 1;
                assert!(state != Some(3) || systems[2].is_empty());
                // A loaded save keeps it and every other running system
                // (CHUNK_ParticleSystem).
                if smoked && !restored {
                    restored = true;
                    let p = player.particles.as_mut().unwrap();
                    let saved = serde_json::to_string(&p.save()).unwrap();
                    let positions = |p: &Particles| -> Vec<[f32; 3]> {
                        p.systems
                            .iter()
                            .flat_map(|s| &s.particles)
                            .map(|q| q.pos)
                            .collect()
                    };
                    let (damage, at, assets) = (p.damage.clone(), positions(p), p.models.len());
                    // A freshly set-up game's particles: prepared models, no systems.
                    p.reset();
                    assert!(p.systems.is_empty());
                    assert!(p.load(&serde_json::from_str(&saved).unwrap()));
                    assert_eq!(p.damage, damage);
                    assert_eq!(positions(p), at);
                    assert!(assets > 0 && p.models.len() == assets);
                }
            }
            let core = player.world.core();
            deaths.extend(core.effects().iter().map(|e| (core.tick(), e.fx.clone())));
            let ps = player.particles.as_ref().unwrap();
            if core.shots().iter().any(|s| s.source == 2) {
                posed_muzzle |= ps.models.fire.contains_key(&(2, 0, 0));
                let binding = player
                    .model_states
                    .iter()
                    .find(|(n, _)| n == "AmericaTankCrusader")
                    .unwrap();
                let track = binding.1.tracks.iter().find(|t| t.id == 2).unwrap();
                let state = binding.1.state(track).unwrap();
                let model = rgenerals_assets::w3d::load(
                    vfs,
                    &format!("art/w3d/{}.w3d", state.model.to_ascii_lowercase()),
                )
                .unwrap();
                recoiled |= track
                    .recoil_controls(&std::array::from_fn(|slot| {
                        crate::draw_state::effects::barrels(&model, state, slot)
                    }))
                    .iter()
                    .any(|(_, m)| m[0][3] < 0.0);
            }
            let live = |name: &str| {
                ps.systems
                    .iter()
                    .any(|s| s.template.name == name && !s.particles.is_empty())
            };
            trailed |= live("MissileExhaust") && live("MissileLenzflare");
            flashed |= flash.iter().any(|n| live(n));
            exploded |= live("BuggyMissileExplosion");
            assert!(ps.systems.iter().map(|s| s.particles.len()).sum::<usize>() <= 3000);
        }
        assert!(trailed, "a flying missile trails its exhaust");
        assert!(exploded, "a detonation plays its explosion");
        assert!(smoked, "a really damaged Crusader smokes");
        assert!(flashed, "the Crusader's gun plays its FireFX");
        assert!(
            posed_muzzle,
            "FireFX uses the selected model's sampled muzzle"
        );
        assert!(
            recoiled,
            "the shot drives the visible barrel's recoil control"
        );
        // One of the Crusader's two SlowDeathBehaviors: INITIAL then FINAL FX.
        let names: Vec<&str> = deaths.iter().map(|(_, n)| n.as_str()).collect();
        assert!(
            names == ["FX_CrusaderCatchFire", "FX_GenericTankDeathExplosion"]
                || names == ["FX_GenericTankDeathEffect", "FX_GenericTankDeathExplosion"],
            "{deaths:?}"
        );
        let ps = player.particles.as_ref().unwrap();
        // FX_GenericTankDeathExplosion's TerrainScorch (RANDOM, Radius 15) marks the
        // ground where the Crusader died; FX_CraterBombExplosion's is SCORCH_4.
        assert_eq!(
            ps.lib.scorches["FX_CraterBombExplosion"][0],
            crate::scorch::Nugget {
                kind: 3,
                radius: 250.0
            }
        );
        let mark = ps
            .scorches
            .marks
            .last()
            .expect("the Crusader's death scorch");
        assert_eq!(mark.radius, 15.0);
        assert!((0..4).contains(&mark.kind));
        assert!((mark.location[0] - 640.0).hypot(mark.location[1] - 500.0) < 40.0);
        let scorch =
            rgenerals_assets::texture::load_mipmapped(vfs, crate::scorch::TEXTURE).unwrap();
        assert!(scorch.image.width > 0 && !scorch.image.lower_mips.is_empty());
        let ps = player.particles.as_ref().unwrap();
        let [eye, right, up] = [[500.0, 300.0, 300.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let (vertices, batches, _) = geometry(ps, eye, right, up, 0.5, EVERYWHERE);
        assert_eq!(
            batches.last().map_or(0, |b| b.range.end) as usize,
            vertices.len()
        );
    }

    /// Local integration: all three stock BattlePlanUpdate animations use their
    /// seven-second duration, and the active plan reveals the matching equipment.
    #[test]
    fn stock_strategy_center_plans_animate_auxiliary_draws() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, y| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [1000.0, y, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let messages: Vec<_> =
            std::iter::once(serde_json::json!({"tick": 0, "player": 1, "message": {
                "type": "create_selected_group", "new_group": true, "objects": [1]}
            }))
            .chain(
                [(10, 2), (400, 1), (1100, 3)]
                    .into_iter()
                    .map(|(tick, option)| {
                        serde_json::json!({"tick": tick, "player": 1, "message": {
                "type": "do_special_power", "power": "SpecialAbilityChangeBattlePlans",
                "source": null, "option": option}})
                    }),
            )
            .collect();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 1600,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "AmericaStrategyCenter", 1000.0), object(2, "AmericaPowerPlant", 1200.0)],
            "messages": messages,
            "construction": {"players": [{"player": 1, "money": 5000}], "shroud_disabled": true}
        })).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(Library::load(&catalog, &prepared.templates, vfs));
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        bind_models(&mut player, vfs);
        let anchors = [
            (111, "DOOR_2_OPENING", "ABStrategy_A7", true),
            (300, "DOOR_2_WAITING_TO_CLOSE", "ABStrategy_A7", false),
            (501, "DOOR_2_CLOSING", "ABStrategy_A7", true),
            (712, "DOOR_1_OPENING", "ABStrategy_A1", true),
            (900, "DOOR_1_WAITING_TO_CLOSE", "ABStrategy_A8", false),
            (1210, "DOOR_1_CLOSING", "ABStrategy_A1", true),
            (1421, "DOOR_3_OPENING", "ABStrategy_A2", true),
            (1600, "DOOR_3_WAITING_TO_CLOSE", "ABStrategy_A3", false),
        ];
        let mut checked = 0;
        for _ in 0..1600 {
            player.single_step();
            let now = player.world.core().tick();
            let Some((_, flag, model, animated)) = anchors.iter().find(|(tick, ..)| *tick == now)
            else {
                continue;
            };
            let (binding, track) = player
                .model_states
                .iter()
                .flat_map(|(_, b)| b.tracks.iter().filter(|t| t.id == 1).map(move |t| (b, t)))
                .find(|(b, t)| {
                    b.state(t).is_some_and(|s| {
                        s.model.eq_ignore_ascii_case(model)
                            && s.flags.iter().flatten().any(|f| f == flag)
                    })
                })
                .unwrap_or_else(|| panic!("tick {now}: missing {model} for {flag}"));
            if *animated {
                let m = binding.metrics[binding.clip(track).unwrap()];
                let fraction = track.frame / m.frames as f32;
                assert!(
                    (0.4..0.6).contains(&fraction),
                    "tick {now}: seven-second animation fraction {fraction}"
                );
            } else if *model == "ABStrategy_A8" {
                assert!(
                    track
                        .visibility()
                        .any(|(name, hidden)| name.eq_ignore_ascii_case("Chassis") && !hidden)
                );
            }
            checked += 1;
        }
        assert_eq!(checked, anchors.len());
    }

    /// Local integration: a gathering Chinook's second W3DModelDraw shows the cargo
    /// net (AVChinook_A1MSH) while docked and nothing when it is not.
    #[test]
    fn stock_chinook_lowers_its_cargo_net() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, x| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, 500.0, 0.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 200,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "AmericaSupplyCenter", 600.0), object(2, 1000, "SupplyPileSmall", 900.0)],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(Library::load(&catalog, &prepared.templates, vfs));
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        let net = |player: &crate::playback::Playback| {
            player
                .model_states
                .iter()
                .filter(|(key, _)| key.starts_with("AmericaVehicleChinook:DRAW"))
                .flat_map(|(_, b)| b.tracks.iter().filter(|t| t.id == 3).map(move |t| (b, t)))
                .filter_map(|(b, t)| b.state(t))
                .map(|s| s.model.to_ascii_lowercase())
                .collect::<Vec<_>>()
        };
        // The center's free Chinook (id 3) exists only once it is built.
        for _ in 0..140 {
            player.single_step();
        }
        bind_models(&mut player, vfs);
        for _ in 140..150 {
            player.single_step();
        }
        let stowed = net(&player);
        assert!(
            !stowed.is_empty() && !stowed.iter().any(|m| m == "avchinook_a1msh"),
            "{stowed:?}"
        );
        for _ in 150..200 {
            player.single_step();
        }
        assert!(
            net(&player).iter().any(|m| m == "avchinook_a1msh"),
            "{:?}",
            net(&player)
        );
    }

    /// Local integration: a Helix (ChinookAIUpdate) evacuating its riders lands, and
    /// while it is landing, landed or taking off its RotorWashParticleSystem
    /// (HelixRotorWashRing) blows under it; none blows while it flies.
    #[test]
    fn stock_helix_blows_its_rotor_wash_as_it_lands() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, x| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [x, 500.0, 0.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 600,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "ChinaVehicleHelix", 600.0), object(2, "ChinaInfantryRedguard", 640.0)],
            "messages": [
                {"tick": 1, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [2]}},
                {"tick": 2, "player": 1, "message": {"type": "enter", "target": 1}},
                {"tick": 300, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 301, "player": 1, "message": {"type": "evacuate"}},
            ],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(Library::load(&catalog, &prepared.templates, vfs));
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        let helix = player.world.core().object(1).unwrap().template;
        let name = player.particles.as_ref().unwrap().lib.rotor_washes[helix]
            .clone()
            .unwrap();
        assert_eq!(name, "HelixRotorWashRing");
        let mut flying = 0;
        let mut landing = 0;
        for _ in 0..600 {
            let before = player.particles.as_ref().unwrap().next_id;
            player.single_step();
            let p = player.particles.as_ref().unwrap();
            let new = p
                .systems
                .iter()
                .filter(|s| s.id > before && s.template.name == name)
                .count();
            if player.world.core().chinook_near_ground(1) {
                landing += new;
            } else {
                flying += new;
            }
        }
        assert!(landing > 0 && flying == 0, "{landing} {flying}");
    }

    /// Local integration of NeutronMissileUpdate's presentation: the fired Nuke Silo
    /// missile shows its owner the SCCNuclearMissile_China DeliveryDecal (radius 210)
    /// at the target until it detonates, plays FX_NeutronMissileLaunch as it leaves
    /// the silo, trails its weapon's NeutronMissileExhaust from its first frame and
    /// shakes by up to SpecialJitterDistance while it rises.
    #[test]
    fn stock_neutron_missile_launches_with_its_fx_exhaust_and_decal() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, at: [f32; 2]| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [at[0], at[1], 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let fire = serde_json::json!({"tick": 10850, "player": 1, "message": {
            "type": "do_special_power_at_location", "power": "SuperweaponNeutronMissile",
            "position": [1600.0, 1600.0, 40.0], "angle": 0.0, "source": 1}});
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 11200,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "ChinaNuclearMissileLauncher", [1000.0, 1000.0]),
                object(3, "ChinaPowerPlant", [1000.0, 700.0])],
            "messages": [fire],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(Library::load(&catalog, &prepared.templates, vfs));
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        let (mut missile, mut launch, mut exhaust, mut decal, mut cleared) =
            (None, false, false, false, false);
        let mut jitter = 0.0f32;
        while player.world.tick() < 11200 {
            player.single_step();
            let core = player.world.core();
            if missile.is_none() {
                missile = core
                    .objects()
                    .map(|o| o.actor.id)
                    .find(|&id| core.neutron_missile(id).is_some());
            }
            let Some(id) = missile else { continue };
            if let Some(m) = core.neutron_missile(id) {
                jitter = jitter.max(m.jitter[0].abs()).max(m.jitter[1].abs());
            }
            launch |= core
                .effects()
                .iter()
                .any(|e| e.fx == "FX_NeutronMissileLaunch" && e.object == Some(id));
            let ps = player.particles.as_ref().unwrap();
            exhaust |= ps
                .systems
                .iter()
                .any(|s| s.attached == Some(id) && s.template.name == "NeutronMissileExhaust");
            let shown = core.radius_decals().iter().any(|d| {
                d.radius == 210.0
                    && d.template.texture == "sccnuclearmissile_china.tga"
                    && d.position[..2] == [1600.0, 1600.0]
            });
            if shown && core.object(id).is_some() {
                decal = true;
            } else if decal && !shown {
                cleared = true;
            }
        }
        assert!(
            missile.is_some() && launch && exhaust,
            "{missile:?} {launch} {exhaust}"
        );
        assert!(decal && cleared, "{decal} {cleared}");
        // SpecialJitterDistance 0.4 shakes the rising missile, less as it climbs.
        assert!(jitter > 0.0 && jitter <= 0.4, "{jitter}");
    }

    /// Local integration: a Leaflet Drop canister attaches its LeafletFXParticleSystem
    /// on its first frame, and an unpowered Patriot fades to DARK_GRAY_DISABLED_COLOR
    /// over 30 frames (TINT_STATUS_DISABLED).
    #[test]
    fn stock_leaflets_attach_and_unpowered_patriot_darkens() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, z| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [600.0, 500.0, z],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 200,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "AmericaPatriotBattery", 0.0), object(2, "LeafletContainer", 300.0)],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(Library::load(&catalog, &prepared.templates, vfs));
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        player.single_step();
        let ps = player.particles.as_ref().unwrap();
        assert!(ps.systems.iter().any(|s| s.attached == Some(2)));
        let mut tints = vec![];
        for _ in 0..40 {
            player.single_step();
            tints.push(player.tints.color(1)[0]);
        }
        // The attack stops once the rest is shorter than one step (as the original's
        // float sum may stop one step short), then sustains.
        assert!(tints[0] < 0.0 && tints[0] > -0.1, "{tints:?}");
        assert!(tints.windows(2).all(|w| w[1] <= w[0]), "{tints:?}");
        assert!((tints[39] + 0.5).abs() <= 1.0 / 60.0 + 1e-4, "{tints:?}");
        assert_eq!(tints[35], tints[39]);
    }

    /// Local integration: an EMP pulse sphere grows from StartScale toward its drawn
    /// target of 3..4 (most of the way by its death) from its first update, holds its saturated StartColor tint, and at StartFadeTime disables the
    /// Humvee beside it, attaching at least 15 EMPSparks emitters that wait their
    /// initial delays, while its own tint attacks toward the saturated EndColor. The
    /// Ox keeps its template Scale of 1.5.
    #[test]
    fn stock_emp_pulse_scales_tints_and_sparks_its_victim() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, x| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [x, 500.0, 0.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 400,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "EMPPulseEffectSpheroid", 600.0),
                object(2, "AmericaVehicleHumvee", 650.0), object(3, "Ox", 1500.0)],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(Library::load(&catalog, &prepared.templates, vfs));
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        let mut scales = vec![];
        let mut sparks = None;
        // Lifetime 90 frames, StartFadeTime 9.
        let mut fading = None;
        while player.world.tick() < 85 {
            player.single_step();
            let core = player.world.core();
            scales.push(crate::presentation::instance_scale(core, 1));
            if player.world.tick() == 40 {
                fading = Some(player.tints.color(1));
            }
            if player.world.tick() == 5 {
                let start = [32.0, 64.0, 255.0].map(|c: f32| c / 255.0 * 2.0 - 1.0);
                let tint = player.tints.color(1);
                assert!(
                    (0..3).all(|i| (tint[i] - start[i]).abs() < 1e-4),
                    "{tint:?}"
                );
            }
            for n in core.notices() {
                if let rgenerals_sim::objects::Notice::EmpSparks {
                    object,
                    emitters,
                    lifetime,
                    ..
                } = n
                {
                    // DisabledDuration 30 s, less 30 frames.
                    assert_eq!((*object, *lifetime), (2, 900 - 30));
                    sparks = Some((core.tick(), emitters.len()));
                }
            }
        }
        assert!(
            scales[1] < 0.2 && scales[1..].windows(2).all(|w| w[1] >= w[0]),
            "{scales:?}"
        );
        let last = *scales.last().unwrap();
        assert!((2.9..=4.0).contains(&last), "{last}");
        // Other drawables keep their template's Scale.
        let core = player.world.core();
        let scale = |id| crate::presentation::instance_scale(core, id);
        assert_eq!((scale(2), scale(3)), (1.0, 1.5));
        let (_, count) = sparks.expect("the Humvee is sparked");
        assert!(count >= 15, "{count}");
        assert!(player.world.core().emp_disabled(2));
        let attached = player
            .particles
            .as_ref()
            .unwrap()
            .systems
            .iter()
            .filter(|s| s.attached == Some(2))
            .count();
        assert!(attached >= 15, "{attached}");
        // Thirty frames into the fade the tint has left the start color for black.
        let tint = fading.unwrap();
        assert!(tint[2] < 1.0 && tint[0] < -0.75, "{tint:?}");
    }

    /// Local integration: the Dragon Tank's flame projectiles attach their six
    /// PristineParticleSystem trails at the origin (bone:NULL), and a Mogadishu tower
    /// resolves its rubble slots in its RUBBLE model.
    #[test]
    fn stock_bone_fx_trails_attach_to_dragon_tank_flames() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, x| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, 500.0, 0.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 200,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "ChinaTankDragon", 500.0),
                object(2, 2, "AmericaInfantryRanger", 560.0),
                object(3, 1000, "MogadishuTower04", 900.0)],
            "messages": [
                [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
                [2, 1, {"type": "do_attack_object", "target": 2}]],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}],
                "shroud_disabled": true}
        })).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(Library::load(&catalog, &prepared.templates, vfs));
        let tower = prepared
            .templates
            .iter()
            .position(|t| t.name == "MogadishuTower04")
            .unwrap();
        let rubble = &lib.bone_fx_updates[tower].slots;
        assert_eq!(rubble.len(), 2, "{rubble:?}");
        assert!(
            rubble
                .iter()
                .all(|s| s.state == 3 && s.once && s.delay == [90.0, 90.0])
        );
        // CBTower04_E, the RUBBLE model, has Smoke02 but no Fire02: the smoke trail
        // stays at the origin as in the original.
        assert_ne!(rubble[0].at, [0.0; 3]);
        assert_eq!(rubble[1].at, [0.0; 3]);
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        let mut trails = vec![];
        for _ in 0..120 {
            player.single_step();
            let ps = player.particles.as_ref().unwrap();
            for s in &ps.systems {
                let Some(o) = s.attached.and_then(|id| player.world.core().object(id)) else {
                    continue;
                };
                if player.world.core().templates()[o.template].name == "DragonTankFlameProjectile" {
                    trails.push(s.template.name.clone());
                }
            }
        }
        for name in [
            "FlameThrowerTrail01",
            "FlameThrowerTrail06",
            "FlameThrowerSmoke01",
        ] {
            assert!(trails.iter().any(|t| t == name), "{name}: {trails:?}");
        }
    }

    /// Local integration: a Toxin Tractor's spray draws W3DProjectileStreamDraw lines
    /// in EXToxinStream.tga through its projectiles, and the Quad Cannon draws as a
    /// W3DTankTruckDraw with its front tires and scrolling treads.
    #[test]
    fn stock_toxin_stream_lines_and_quad_cannon_draw() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, x| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, 500.0, 0.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 200,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "GLAVehicleToxinTruck", 500.0),
                object(2, 2, "AmericaInfantryRanger", 560.0),
                object(3, 1, "GLAVehicleQuadCannon", 900.0)],
            "messages": [
                [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
                [2, 1, {"type": "do_attack_object", "target": 2}]],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}],
                "shroud_disabled": true}
        })).unwrap();
        let quad = prepared
            .templates
            .iter()
            .find(|t| t.name == "GLAVehicleQuadCannon")
            .unwrap();
        let draw = quad.draw.as_ref().expect("the Quad Cannon draws");
        let Some(rgenerals_sim::objects::DrawVehicle::TankTruck(truck, tank)) = &draw.vehicle
        else {
            panic!("{:?}", draw.vehicle);
        };
        assert!(truck.tires[0][0].eq_ignore_ascii_case("tire01") && tank.rate > 0.0);
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(Library::load(&catalog, &prepared.templates, vfs));
        assert!(lib.textures().contains(&"extoxinstream.tga".to_owned()));
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        let mut longest = 0;
        for _ in 0..150 {
            player.single_step();
            let ps = player.particles.as_ref().unwrap();
            for (style, points) in &ps.lines {
                assert_eq!(style.texture, "extoxinstream.tga");
                assert!(style.offset[1] >= 0.0 && style.offset[1] < 1.0);
                longest = longest.max(points.len());
            }
        }
        assert!(longest >= 3, "{longest}");
    }
    /// Stock data with source-derived FirestormDynamicGeometryInfoUpdate: after
    /// InitialDelay (24 frames) FirestormSmall starts FireStormMain and its ring on
    /// the ground. Their cylinder radius follows the firestorm's growing major
    /// radius, and when it first turns back (ReverseAtTransitionTime) the logic
    /// places one ScorchSize (100) SCORCH_1 mark at it.
    #[test]
    fn stock_firestorm_starts_systems_tracks_radius_and_scorches() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 200,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "FirestormSmall", "position": [500.0, 500.0, 0.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(Library::load(&catalog, &prepared.templates, vfs));
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        let mut started = None;
        let mut radii = vec![];
        for _ in 0..170 {
            player.single_step();
            let core = player.world.core();
            let ps = player.particles.as_ref().unwrap();
            let Some(systems) = ps.firestorms.get(&1) else {
                assert!(core.firestorm(1).is_none_or(|f| !f.started));
                continue;
            };
            started.get_or_insert(core.tick());
            assert_eq!(systems.len(), 2);
            let f = core.firestorm(1).unwrap();
            for &id in systems {
                let s = &ps.systems[ps.index(id).unwrap()];
                assert!(["FireStormMain", "FireStormMainRing"].contains(&s.template.name.as_str()));
                assert_eq!(s.volume[0], f.geometry[1]);
            }
            radii.push(f.geometry[1]);
        }
        // The update first runs the frame after creation, then counts 24 frames.
        assert_eq!(started, Some(25), "InitialDelay 800 ms");
        // recordFirestormCreated once, for the firestorm's player.
        let academy = player.world.core().academy(1).map(|a| a.firestorms_created);
        assert_eq!(academy, Some(1));
        let peak = radii.iter().copied().fold(0.0, f32::max);
        assert!((peak - 90.0).abs() < 1.0, "FinalMajorRadius: {peak}");
        assert!(radii.last().unwrap() < &peak, "then it shrinks");
        let marks = &player.particles.as_ref().unwrap().scorches.marks;
        let firestorm: Vec<_> = marks.iter().filter(|m| m.radius == 100.0).collect();
        assert_eq!(firestorm.len(), 1, "{marks:?}");
        assert_eq!(firestorm[0].kind, 0);
    }

    /// Local integration: weapons fired by name play their FireFX. A poison field's
    /// FireWeaponUpdate shows its cloud at once; the nuke's radiation field holds
    /// its FX for SuspendFXDelay (10 s) after it is made.
    #[test]
    fn stock_field_weapons_play_fire_fx_after_suspend_delay() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, x| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [x, 500.0, 0.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 400,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "PoisonFieldLarge", 500.0),
                object(2, "NukeRadiationFieldWeapon", 900.0),
                // The fields have no vision; FX under the shroud do not play.
                object(3, "AmericaPatriotBattery", 560.0),
                object(4, "AmericaPatriotBattery", 960.0)],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(Library::load(&catalog, &prepared.templates, vfs));
        assert_eq!(lib.weapons["NukeRadiationFieldWeapon"].suspend, 300);
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        let radiation = |p: &crate::playback::Playback| {
            let ps = p.particles.as_ref().unwrap();
            ps.systems
                .iter()
                .any(|s| s.template.name == "RadiationFieldLarge")
        };
        let poison = |p: &crate::playback::Playback| {
            let ps = p.particles.as_ref().unwrap();
            ps.systems
                .iter()
                .any(|s| s.template.name.contains("Poison"))
        };
        let mut poisoned = false;
        while player.world.tick() < 290 {
            player.single_step();
            poisoned |= poison(&player);
            assert!(!radiation(&player), "tick {}", player.world.tick());
        }
        assert!(poisoned, "the poison cloud plays without a suspend delay");
        let mut radiated = false;
        while player.world.tick() < 360 {
            player.single_step();
            radiated |= radiation(&player);
        }
        assert!(radiated);
    }

    /// Local integration: a flashbang clears the bunker, then the projectile's
    /// GarrisonHitKillFX fans out over FIREPOINT bones and scales its pulse.
    #[test]
    fn stock_flashbang_effect_reaches_garrison_bones() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let rows = serde_json::json!([
            [1, 1, "AmericaBarracks", [400.0, 900.0, 40.0]],
            [2, 1, "AmericaInfantryRanger", [500.0, 560.0, 40.0]],
            [3, 1000, "CivilianBunker01", [700.0, 560.0, 40.0]],
            [4, 2, "AmericaInfantryRanger", [690.0, 540.0, 40.0]],
            [5, 2, "AmericaInfantryRanger", [690.0, 580.0, 40.0]],
            [6, 2, "AmericaInfantryRanger", [710.0, 580.0, 40.0]]
        ]);
        let orders = serde_json::json!([
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaRangerFlashBangGrenade"}],
            [3, 2, {"type": "create_selected_group", "new_group": true, "objects": [4, 5, 6]}],
            [4, 2, {"type": "enter", "target": 3}],
            [1100, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [1101, 1, {"type": "switch_weapons", "slot": 1}],
            [1102, 1, {"type": "do_attack_object", "target": 3}]]);
        let objects: Vec<_> = rows
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                serde_json::json!({
                    "id": r[0], "player": r[1], "unit": r[2], "position": r[3], "module_tags": null,
                    "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
                })
            })
            .collect();
        let messages: Vec<_> = orders
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                serde_json::json!({
                    "tick": r[0], "player": r[1], "message": r[2]
                })
            })
            .collect();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1500,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": objects, "messages": messages,
            "construction": {"players": [{"player": 1, "money": 5000}, {"player": 2, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(Library::load(&catalog, &prepared.templates, vfs));
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        bind_models(&mut player, vfs);
        let mut hit = false;
        for _ in 0..1500 {
            player.single_step();
            if player
                .world
                .core()
                .effects()
                .iter()
                .any(|e| e.fx == "FX_FlashBangGarrisonBuildingHit")
            {
                let p = player.particles.as_ref().unwrap();
                let bones = p
                    .models
                    .poses
                    .get(&3)
                    .or_else(|| p.models.previous.get(&3))
                    .unwrap();
                let points = bones.names().filter(|n| n.starts_with("firepoint")).count();
                assert!(points > 1);
                let names: Vec<_> = p.lib.fx["FX_FlashBangBuilding"]
                    .iter()
                    .map(|n| &n.name)
                    .collect();
                let systems: Vec<_> = p
                    .systems
                    .iter()
                    .filter(|s| names.contains(&&s.template.name))
                    .collect();
                assert!(
                    systems.len() >= points,
                    "{} systems for {points} fire points: {:?}",
                    systems.len(),
                    bones
                        .names()
                        .filter(|n| n.starts_with("firepoint"))
                        .collect::<Vec<_>>()
                );
                let core = player.world.core();
                let radius = core
                    .bounding_circle_radius(core.object(3).unwrap().template)
                    .unwrap();
                // The 150% object radius pulse has already had its first of
                // sixty decay frames when the client presents this hit.
                let end = (1.0 + radius * 1.5) * 59.0 / 60.0;
                assert!(
                    p.lights.list.iter().any(|l| {
                        l.position == core.object(3).unwrap().position && (l.end - end).abs() < 0.01
                    }),
                    "building pulse must scale with its bounding circle"
                );
                hit = true;
            }
        }
        assert!(hit);
        assert_eq!(player.world.core().object(3).unwrap().actor.player, 1000);
        assert!(player.world.core().object(4).is_none());
    }

    /// Local integration on Tournament Desert: the Humvee's FireFX
    /// (WeaponFX_TechnicalGunFire, LightPulse Radius 25) lights the ground at its
    /// muzzle, while the Crusader's WeaponFX_GenericTankGunNoTracer (Radius 15) is
    /// below createLightPulse's two-cell threshold and never lights it.
    #[test]
    fn stock_humvee_fire_pulses_terrain_light_and_crusader_gun_does_not() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, player: u32, unit: &str, at: [f32; 2]| {
            serde_json::json!({"id": id, "player": player, "unit": unit,
                "position": [at[0], at[1], 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 300,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "AmericaVehicleHumvee", [500.0, 500.0]),
                object(2, 2, "AmericaTankCrusader", [600.0, 500.0])],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}],
                "shroud_disabled": true},
        });
        let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Library::load(&catalog, &prepared.templates, vfs);
        let pulse = lib.pulses["WeaponFX_TechnicalGunFire"][0];
        assert_eq!(pulse.radius, 25.0);
        assert_eq!(pulse.decrease, 15, "DecreaseTime 500 ms");
        assert_eq!(
            lib.pulses["WeaponFX_GenericTankGunNoTracer"][0].radius,
            15.0
        );
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(Arc::new(lib)));
        let (mut humvee, mut crusader, mut fired) = (0, 0, false);
        for _ in 0..300 {
            player.single_step();
            let core = player.world.core();
            fired |= core.shots().iter().any(|s| s.source == 2);
            let lights = &player.particles.as_ref().unwrap().lights;
            for l in lights.terrain() {
                let near = |x: f32| (l.position[0] - x).hypot(l.position[1] - 500.0) < 40.0;
                humvee += usize::from(near(500.0));
                crusader += usize::from(near(600.0));
                assert!(l.end <= 26.0 && l.start == 1.0);
            }
            assert!(lights.terrain().count() <= crate::light::MAX_ENABLED);
        }
        assert!(fired, "the Crusader fires its gun");
        assert!(humvee > 0, "the Humvee's muzzle pulse lights the ground");
        assert_eq!(crusader, 0);
    }

    #[test]
    fn power_plant_bones_steam_then_spark_after_the_upgrade() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 1000,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "AmericaPowerPlant",
                "position": [600.0, 600.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group",
                    "new_group": true, "objects": [1]}},
                {"tick": 1, "player": 1, "message": {"type": "queue_upgrade",
                    "upgrade": "Upgrade_AmericaAdvancedControlRods"}}],
            "construction": {"players": [{"player": 1, "money": 5000}], "shroud_disabled": true},
        });
        let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Library::load(&catalog, &prepared.templates, vfs);
        let plant = prepared
            .templates
            .iter()
            .position(|t| t.name == "AmericaPowerPlant")
            .unwrap();
        let draw = &lib.bone_draws[plant][0];
        // ConditionState NONE, then the later states; the ignore list is empty.
        assert_eq!(draw.best(&[]), Some(0));
        let upgraded = draw.best(&["POWER_PLANT_UPGRADED"]).unwrap();
        assert!(
            draw.states[upgraded]
                .systems
                .iter()
                .any(|(n, _, _)| n == "LiveWireSparks")
        );
        let damaged = draw.best(&["DAMAGED", "POWER_PLANT_UPGRADED"]).unwrap();
        assert!(
            draw.states[damaged].yes[0].len() == 2,
            "{:?}",
            draw.states[damaged].yes
        );
        let steam = &draw.states[0].systems[0];
        assert_eq!(steam.0, "SteamVent");
        assert_ne!(steam.1, [0.0; 3], "Smoke02 is a bone of ABPWRPLANT");
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(Arc::new(lib)));
        let live = |player: &crate::playback::Playback, name: &str| {
            player
                .particles
                .as_ref()
                .unwrap()
                .systems
                .iter()
                .any(|s| s.template.name == name)
        };
        player.single_step();
        assert!(live(&player, "SteamVent") && !live(&player, "LiveWireSparks"));
        for _ in 0..1000 {
            player.single_step();
        }
        assert!(live(&player, "SteamVent") && live(&player, "LiveWireSparks"));
    }

    #[test]
    fn construction_raises_health_without_damage_transitions() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 700,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "AmericaVehicleDozer",
                // Shroud off leaves fog: keep the site within the dozer's sight.
                "position": [450.0, 500.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group",
                    "new_group": true, "objects": [1]}},
                {"tick": 30, "player": 1, "message": {"type": "dozer_construct",
                    "unit": "AmericaPowerPlant", "position": [600, 500, 0], "angle": 0}}],
            "construction": {"players": [{"player": 1, "money": 5000}], "shroud_disabled": true},
        });
        let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Library::load(&catalog, &prepared.templates, vfs);
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(Arc::new(lib)));
        let mut built = false;
        for _ in 0..700 {
            player.single_step();
            let core = player.world.core();
            // The dozer's internalChangeHealth from 1 to full calls no damage module.
            assert!(core.transitions().is_empty(), "{:?}", core.transitions());
            built |= core.objects().any(|o| {
                player.templates[o.template].name == "AmericaPowerPlant"
                    && core.body_damage(o.actor.id)
                        == Some(rgenerals_sim::objects::body::BodyDamage::Pristine)
            });
        }
        assert!(built, "the plant reaches full health");
        let ps = player.particles.as_ref().unwrap();
        assert!(
            ps.systems
                .iter()
                .all(|s| !s.template.name.starts_with("StructureTransition"))
        );
    }

    /// Local integration of ActiveBody::updateBodyParticleSystems: an Overlord
    /// shelling a Barracks starts the GameData auto fire and smoke systems at
    /// distinct FireS/SmokeS.. bones of its damaged model, at most each Max, and
    /// replaces them all on the next damage state.
    #[test]
    fn stock_damaged_barracks_burns_at_its_fire_bones() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, x| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, 500.0, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 3000,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "AmericaBarracks", 500.0),
                object(2, 2, "ChinaTankOverlord", 650.0)],
            "messages": [
                {"tick": 1, "player": 2, "message": {"type": "create_selected_group",
                    "new_group": true, "objects": [2]}},
                {"tick": 2, "player": 2, "message": {"type": "do_attack_object", "target": 1}}],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}],
                "shroud_disabled": true}
        })).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(Library::load(&catalog, &prepared.templates, vfs));
        assert_eq!(lib.body[0], ("fires".into(), "FireFactionSmall".into(), 2));
        assert_eq!(
            lib.body[6],
            ("aflame".into(), "FireBuildingSmall".into(), 4)
        );
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib.clone()));
        bind_models(&mut player, vfs);
        use rgenerals_sim::objects::body::BodyDamage;
        let mut seen: Vec<(BodyDamage, Vec<u32>)> = vec![];
        for _ in 0..3000 {
            player.single_step();
            let Some(state) = player.world.core().body_damage(1) else {
                break;
            };
            let p = player.particles.as_ref().unwrap();
            let Some((_, systems)) = p.body.get(&1) else {
                continue;
            };
            if seen.last().is_none_or(|(s, _)| *s != state) {
                seen.push((state, systems.clone()));
                let live: Vec<_> = (p.systems.iter())
                    .filter(|s| s.attached == Some(1) && systems.contains(&s.id))
                    .collect();
                assert_eq!(live.len(), systems.len());
                for (slot, (_, name, max)) in lib.body[..6].iter().enumerate() {
                    let n = live.iter().filter(|s| &s.template.name == name).count();
                    assert!(n as i32 <= *max, "{slot}: {n}");
                }
                let mut at: Vec<_> = (live.iter())
                    .map(|s| (&s.template.name, s.local.translation()))
                    .collect();
                at.sort_by(|a, b| a.partial_cmp(b).unwrap());
                at.dedup();
                assert_eq!(at.len(), live.len(), "one system of a prefix per bone");
            }
        }
        let states: Vec<_> = seen.iter().map(|(s, _)| *s).collect();
        assert!(states.contains(&BodyDamage::ReallyDamaged), "{states:?}");
        let damaged = seen
            .iter()
            .find(|(s, _)| *s == BodyDamage::Damaged)
            .unwrap();
        assert!(!damaged.1.is_empty(), "the damaged model has fire bones");
        let worse = seen
            .iter()
            .find(|(s, _)| *s == BodyDamage::ReallyDamaged)
            .unwrap();
        assert!(damaged.1.iter().all(|id| !worse.1.contains(id)));
    }

    fn template(fields: &[(&str, Value)]) -> Template {
        let entries: Vec<Entry> = fields
            .iter()
            .map(|(t, v)| Entry {
                token: (*t).to_owned(),
                line: 0,
                value: v.clone(),
            })
            .collect();
        Template::parse("Test", &entries)
    }
    fn toks(s: &str) -> Value {
        Value::Tokens(s.split_whitespace().map(str::to_owned).collect())
    }

    /// Synthetic: keyframes, the velocity union and a hollow box that falls into LINE.
    #[test]
    fn template_fields_follow_the_parse_table() {
        let t = template(&[
            ("Shader", Value::Index(2)),
            ("Type", Value::Index(3)),
            ("Alpha2", toks("0.5 1.0 12")),
            ("Color2", toks("R:255 G:0 B:51 30")),
            ("VelOrthoX", toks("1 2")),
            ("VelOutward", toks("5 6")),
            ("VolBoxHalfSize", Value::Reals(vec![1.0, 2.0, 3.0])),
            ("VolCylinderLength", Value::Real(9.0)),
        ]);
        assert_eq!(t.shader, Shader::Alpha);
        assert_eq!(t.kind, Kind::Streak);
        assert_eq!(t.alpha[1], (Range(0.5, 1.0), 12));
        assert_eq!(t.color[1], ([1.0, 0.0, 0.2], 30));
        assert_eq!(t.velocity[0], Range(5.0, 6.0));
        assert_eq!(t.volume[..3], [1.0, 9.0, 3.0]);
    }

    /// Synthetic: an additive particle fades along its color keys and dies once black;
    /// alpha keys only apply to the other shaders.
    #[test]
    fn particles_follow_color_keys_and_die_when_invisible() {
        let t = Arc::new(template(&[
            ("Shader", Value::Index(1)),
            ("Type", Value::Index(1)),
            ("Lifetime", toks("100 100")),
            ("Size", toks("2 2")),
            ("SizeRate", toks("1 1")),
            ("SizeRateDamping", toks("1 1")),
            ("VelocityDamping", toks("1 1")),
            ("AngularDamping", toks("1 1")),
            ("BurstCount", toks("1 1")),
            ("BurstDelay", toks("100 100")),
            ("SystemLifetime", Value::UInt(1)),
            ("Color1", toks("R:255 G:255 B:255 0")),
            ("Color2", toks("R:0 G:0 B:0 10")),
            ("Alpha1", toks("1 1 0")),
            ("Alpha2", toks("0 0 10")),
        ]));
        let mut lib = Library::default();
        lib.templates.insert("Test".into(), t);
        lib.max_particles = 10;
        let mut ps = Particles::new(Arc::new(lib));
        let id = ps.create("Test", true).unwrap();
        let mut frames = 0;
        let player = crate::playback::tests::playback();
        let scene = Scene {
            core: player.world.core(),
            local: None,
            reveal: true,
        };
        ps.update(&scene);
        let p = &ps.systems[0].particles[0];
        assert_eq!(p.size, 3.0);
        assert!((p.color[0] - 0.9).abs() < 1e-5, "{:?}", p.color);
        assert_eq!(p.alpha, 1.0, "additive particles keep their first alpha");
        while ps.index(id).is_some() {
            ps.frame += 1;
            ps.update(&scene);
            frames += 1;
            assert!(frames < 50);
        }
        assert_eq!(frames, 10, "black at the second key, then gone");
    }

    /// Local integration: the stock DynamicGameLOD levels, Low to VeryHigh.
    #[test]
    fn stock_dynamic_lods_load() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Library::load(&catalog, &[], vfs);
        let lod = |min_fps, skip_mask, min_priority| DynamicLod {
            min_fps,
            skip_mask,
            min_priority,
            min_skip_priority: 12,
        };
        assert_eq!(
            lib.dynamic_lods,
            [lod(0, 3, 11), lod(10, 1, 10), lod(20, 0, 6), lod(25, 0, 1)]
        );
    }

    /// Synthetic (GameLOD.ini's values): the average frame rate picks the highest level
    /// whose MinimumFPS it beats; Medium makes nothing below WEAPON_TRAIL and, below
    /// CRITICAL, only every second particle (ParticleSkipMask 1).
    #[test]
    fn dynamic_lod_skips_particles_below_its_priorities() {
        let lod = |min_fps, skip_mask, min_priority| DynamicLod {
            min_fps,
            skip_mask,
            min_priority,
            min_skip_priority: 12,
        };
        let lib = Library {
            dynamic_lods: [lod(0, 3, 11), lod(10, 1, 10), lod(20, 0, 6), lod(25, 0, 1)],
            ..Default::default()
        };
        assert_eq!(
            [30.0, 25.9, 20.5, 11.0, 10.0, 3.0].map(|f| lib.find_dynamic_lod(f)),
            [3, 2, 1, 1, 0, 0]
        );
        let mut ps = Particles::new(Arc::new(lib));
        assert!(!ps.lod_skipped(1), "VeryHigh skips nothing");
        ps.set_dynamic_lod(1);
        assert!(ps.lod_skipped(9), "under WEAPON_TRAIL");
        let made: Vec<bool> = (0..4).map(|_| !ps.lod_skipped(11)).collect();
        assert_eq!(made, [true, false, true, false]);
        assert!(!ps.lod_skipped(12), "CRITICAL never skips");
    }

    /// Synthetic: a ground-aligned AREA_EFFECT system that has particles makes no more
    /// while the last draw showed over MaxFieldParticleCount of them; the draw counts
    /// only the particles inside the cull box.
    #[test]
    fn field_particles_stop_past_the_on_screen_cap() {
        let t = Arc::new(template(&[
            ("Shader", Value::Index(1)),
            ("Type", Value::Index(1)),
            ("Priority", Value::Index(11)),
            ("IsGroundAligned", Value::Bool(true)),
            ("Lifetime", toks("100 100")),
            ("Size", toks("2 2")),
            ("SizeRateDamping", toks("1 1")),
            ("VelocityDamping", toks("1 1")),
            ("AngularDamping", toks("1 1")),
            ("BurstCount", toks("3 3")),
            ("BurstDelay", toks("0 0")),
            ("Color1", toks("R:255 G:255 B:255 0")),
        ]));
        let mut lib = Library::default();
        lib.templates.insert("Test".into(), t);
        lib.max_particles = 100;
        lib.max_field = 2;
        let mut ps = Particles::new(Arc::new(lib));
        ps.create("Test", true).unwrap();
        let player = crate::playback::tests::playback();
        let scene = Scene {
            core: player.world.core(),
            local: None,
            reveal: true,
        };
        ps.update(&scene);
        assert_eq!(ps.systems[0].particles.len(), 3);
        let eye = [0.0, 0.0, 300.0];
        let (_, _, field) = geometry(&ps, eye, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.0, EVERYWHERE);
        assert_eq!(field, 3);
        let away = [[1e6; 3], [2e6; 3]];
        let (vertices, _, none) = geometry(&ps, eye, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.0, away);
        assert_eq!((vertices.len(), none), (0, 0));
        ps.field_count = field;
        ps.frame += 1;
        ps.update(&scene);
        assert_eq!(ps.systems[0].particles.len(), 3, "over the cap: none made");
        ps.field_count = 2;
        ps.frame += 1;
        ps.update(&scene);
        assert_eq!(ps.systems[0].particles.len(), 6, "at the cap: a full burst");
    }

    /// Synthetic: RenderVolumeParticle draws a VOLUME_PARTICLE six times, each copy a
    /// further size * 0.1 / 6 toward the camera.
    #[test]
    fn volume_particles_draw_six_layers_toward_the_camera() {
        let t = Arc::new(template(&[
            ("Shader", Value::Index(1)),
            ("Type", Value::Index(4)),
            ("Lifetime", toks("100 100")),
            ("Size", toks("30 30")),
            ("SizeRateDamping", toks("1 1")),
            ("VelocityDamping", toks("1 1")),
            ("AngularDamping", toks("1 1")),
            ("BurstCount", toks("1 1")),
            ("BurstDelay", toks("100 100")),
            ("Color1", toks("R:255 G:255 B:255 0")),
        ]));
        let mut lib = Library::default();
        lib.templates.insert("Test".into(), t);
        lib.max_particles = 10;
        let mut ps = Particles::new(Arc::new(lib));
        ps.create("Test", true).unwrap();
        let player = crate::playback::tests::playback();
        let scene = Scene {
            core: player.world.core(),
            local: None,
            reveal: true,
        };
        ps.update(&scene);
        let size = ps.systems[0].particles[0].size;
        let eye = [0.0, 0.0, 300.0];
        let (vertices, ..) = geometry(&ps, eye, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.0, EVERYWHERE);
        assert_eq!(vertices.len(), 36);
        let center = |k: usize| {
            let (a, b) = (vertices[k * 6].position, vertices[k * 6 + 2].position);
            [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0)
        };
        let moved = center(5)[2] - center(0)[2];
        assert!(
            (moved - 5.0 * size * 0.1 / 6.0).abs() < 1e-4,
            "{moved} {size}"
        );
        // doParticles takes a "SMUD" texture for a heat smudge, never a quad.
        let mut smudge = ps.systems[0].template.as_ref().clone();
        smudge.texture = "SMUDGE.tga".into();
        ps.systems[0].template = Arc::new(smudge);
        assert!(
            geometry(&ps, eye, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.0, EVERYWHERE)
                .0
                .is_empty()
        );
        // W3DSmudgeManager::render: four triangles about the center, the corners
        // clear, the center the particle's opacity, its sample point moved by the
        // offset's x part on both axes.
        let mut camera = crate::camera::Camera::looking_at([0.0; 3], 0.0, 0.65, 150.0);
        camera.stock([37.5, 0.0, 232.0]);
        camera.screen = [800.0, 600.0];
        let (mut vertices, mut batches) = (vec![], vec![]);
        smudges(&mut ps, &camera, 0.0, &mut vertices, &mut batches);
        assert_eq!(vertices.len(), 12);
        assert_eq!(
            (batches.len(), batches[0].smudge, batches[0].range.clone()),
            (1, true, 0..12)
        );
        let alpha = ps.systems[0].particles[0].alpha;
        let mid = vertices[1];
        assert_eq!(mid.color[3], (alpha * 255.0).trunc() / 255.0);
        assert_eq!(
            mid.color[..3],
            [1.0, 0xee as f32 / 255.0, 0xdd as f32 / 255.0]
        );
        let (top_left, top_right, bottom_left) = (vertices[0], vertices[2], vertices[8]);
        assert_eq!((top_left.color[3], top_right.color[3]), (0.0, 0.0));
        let fx = (mid.uv[0] - top_left.uv[0]) / (top_right.uv[0] - top_left.uv[0]);
        let fy = (mid.uv[1] - top_left.uv[1]) / (bottom_left.uv[1] - top_left.uv[1]);
        assert!(
            (fx - fy).abs() < 1e-3 && (fx - 0.5).abs() <= 0.06 + 1e-3,
            "{fx} {fy}"
        );
    }

    /// Synthetic: a TILED segmented line tiles v once per point, spans u across its
    /// width and draws over everything.
    #[test]
    fn segmented_line_tiles_one_texture_per_segment() {
        let (mut vertices, mut batches) = (vec![], vec![]);
        let points = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]];
        segmented_line(
            &points,
            &LineStyle::waypoint(),
            [5.0, 100.0, 5.0],
            0.0,
            &mut vertices,
            &mut batches,
        );
        assert_eq!(vertices.len(), 12);
        assert_eq!(batches.len(), 1);
        assert!(batches[0].always && batches[0].shader == Shader::Additive);
        let vs: Vec<f32> = vertices.iter().map(|v| v.uv[1]).collect();
        assert_eq!(
            vs,
            [0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 2.0, 2.0]
        );
        let width = (0..3)
            .map(|i| (vertices[0].position[i] - vertices[1].position[i]).powi(2))
            .sum::<f32>()
            .sqrt();
        assert!((width - 1.5).abs() < 1e-5);
    }

    /// Synthetic: RadiusDecal::update's throb starts halfway, peaks a quarter period
    /// in, and the decal covers twice the radius.
    #[test]
    fn radius_decal_throbs_and_spans_its_diameter() {
        assert!((throb(0, 0.5, 1.0, 30) - 0.749).abs() < 0.01);
        assert!((throb(7, 0.5, 1.0, 30) - 0.99).abs() < 0.02);
        let (mut vertices, mut batches) = (vec![], vec![]);
        radius_decal(
            "A.tga",
            false,
            [100.0, 100.0, 0.0],
            50.0,
            [1.0; 4],
            |_, _| 7.0,
            0.5,
            &mut vertices,
            &mut batches,
        );
        let xs: Vec<f32> = vertices.iter().map(|v| v.position[0]).collect();
        let lo = xs.iter().cloned().fold(f32::MAX, f32::min);
        let hi = xs.iter().cloned().fold(f32::MIN, f32::max);
        assert_eq!((lo, hi), (50.0, 150.0));
        assert!(vertices.iter().all(|v| v.position[1] == 7.5));
        assert_eq!(batches[0].texture, "a.tga");
    }
}
