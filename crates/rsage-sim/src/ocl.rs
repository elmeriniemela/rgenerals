//! ObjectCreationList data: the `CreateObject` / `CreateDebris` nuggets
//! (`GenericObjectCreationNugget`). World execution lives in `objects/ocl.rs`.
use serde::{Deserialize, Serialize};

/// `DebrisDisposition` flags the nugget tests.
pub const LIKE_EXISTING: u32 = 1 << 0;
pub const ON_GROUND_ALIGNED: u32 = 1 << 1;
pub const SEND_IT_FLYING: u32 = 1 << 2;
pub const SEND_IT_UP: u32 = 1 << 3;
pub const SEND_IT_OUT: u32 = 1 << 4;
pub const RANDOM_FORCE: u32 = 1 << 5;
pub const FLOATING: u32 = 1 << 6;
pub const INHERIT_VELOCITY: u32 = 1 << 7;
pub const WHIRLING: u32 = 1 << 8;

/// One `GenericObjectCreationNugget`. Rates default to -1 ("derive from intensity").
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Generic {
    /// `m_names`; template names (`CreateObject`) or debris model names (`CreateDebris`).
    pub names: Vec<String>,
    pub names_are_objects: bool,
    pub count: i32,
    pub offset: [f32; 3],
    pub disposition: u32,
    pub intensity: f32,
    pub spin_rate: f32,
    pub yaw_rate: f32,
    pub roll_rate: f32,
    pub pitch_rate: f32,
    pub min_magnitude: f32,
    pub max_magnitude: f32,
    pub min_pitch: f32,
    pub max_pitch: f32,
    pub mass: f32,
    pub extra_friction: f32,
    pub min_frames: u32,
    pub max_frames: u32,
    pub min_health: f32,
    pub max_health: f32,
    pub orient_in_force_direction: bool,
    pub requires_live_player: bool,
    pub skip_if_airborne: bool,
    /// `AnimationSet` lines (each is a logic draw for debris).
    pub anim_sets: u32,
    /// Original fields that are set but not ported; executing the nugget records them.
    pub unsupported: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Nugget {
    Generic(Box<Generic>),
    /// A nugget kind that is not ported (`FireWeapon`, `DeliverPayload`, ...).
    Unsupported {
        name: String,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ocl {
    pub nuggets: Vec<Nugget>,
}
