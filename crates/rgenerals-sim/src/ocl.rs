//! ObjectCreationList data: object/debris creation, payloads and force effects.
//! World execution lives in `objects/ocl.rs`.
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

/// The AnimationSet a debris object was given (`setAnimNames`), with FXFinal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DebrisAnim {
    pub clips: [String; 3],
    pub fx_final: Option<String>,
}
/// One `GenericObjectCreationNugget`. Rates default to -1 ("derive from intensity").
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Generic {
    /// `m_names`; template names (`CreateObject`) or debris model names (`CreateDebris`).
    pub names: Vec<String>,
    pub names_are_objects: bool,
    /// ContainInsideSourceObject: the creation goes into the source's contain.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub contain_inside: bool,
    /// PreserveLayer (default on): an uncontained creation takes its source's
    /// non-ground layer, so a hulk stays on a bridge deck.
    #[serde(default = "preserve_layer_default")]
    pub preserve_layer: bool,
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
    /// `InheritsVeterancy`: a trainable object takes the source's level.
    #[serde(default)]
    pub inherits_veterancy: bool,
    /// `InvulnerableTime` (frames): `goInvulnerable`, an undetected defector.
    #[serde(default)]
    pub invulnerable_frames: u32,
    /// `PutInContainer`: a container template the first creation rides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub put_in_container: Option<String>,
    pub skip_if_airborne: bool,
    /// `FadeIn`/`FadeOut` over `FadeTime` frames: the creation's drawable fades
    /// (`Drawable::fadeIn`/`fadeOut`; FadeOut wins when both are set).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade: Option<(bool, u32)>,
    /// `IgnorePrimaryObstacle`: the creation's physics ignores the source.
    #[serde(default)]
    pub ignore_primary: bool,
    /// `AnimationSet` lines: debris INITIAL, FLYING and FINAL clips (FINAL may be
    /// `STOP`), one picked per creation with the logic random stream.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anim_sets: Vec<[String; 3]>,
    /// `FXFinal`: played as the debris starts its FINAL clip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fx_final: Option<String>,
    /// `SpreadFormation` with MinDistanceAFormation, MinDistanceBFormation and
    /// MaxDistanceFormation: each creation is placed by findPositionAround.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spread_formation: Option<[f32; 3]>,
    /// `DiesOnBadLand`: a creation off the map or on bad land dies.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dies_on_bad_land: bool,
    /// `FadeSound`, once for each of FadeIn and FadeOut.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fade_sounds: Vec<String>,
}

/// `DeliverPayloadNugget` and its `DeliverPayloadData`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delivery {
    pub transport: String,
    pub formation_size: i32,
    pub formation_spacing: f32,
    pub convergence_factor: f32,
    pub error_radius: f32,
    /// Payload template and count.
    pub payload: Vec<(String, i32)>,
    pub put_in_container: Option<String>,
    pub distance_to_target: f32,
    pub pre_open_distance: f32,
    pub max_attempts: i32,
    pub drop_offset: [f32; 3],
    pub drop_variance: [f32; 3],
    /// `DropDelay` in frames.
    pub drop_delay: u32,
    /// VisibleSubObjectBaseName: the transport shows `<name>NN` for each visible bone
    /// and hides it as that payload drops.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_object: Option<String>,
    /// VisibleDropBoneBaseName's pristine `<name>NN` positions, one per visible bone
    /// (host-prepared; a missing bone drops from the transport's position).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drop_bones: Vec<Option<[f32; 3]>>,
    /// VisibleDropBoneBaseName.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drop_bone: Option<String>,
    /// `DelayDeliveryMax` in frames: each transport starts disabled for up to this long.
    #[serde(default)]
    pub delay_max: u32,
    pub fire_weapon: bool,
    pub self_destruct: bool,
    pub visible_bones: i32,
    pub visible_template: Option<String>,
    pub visible_weapon: Option<String>,
    pub visible_per_interval: i32,
    pub inherit_velocity: bool,
    pub parachute_directly: bool,
    pub dive_start_distance: f32,
    pub dive_end_distance: f32,
    /// StrafingWeaponSlot (None: -1).
    pub strafing_slot: Option<usize>,
    /// `StrafeWeaponFX`, played at each strafe point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strafe_fx: Option<String>,
    /// The transport's locomotor speed and turn rate, per frame, and preferred height.
    pub speed: f32,
    pub turn_rate: f32,
    pub preferred_height: f32,
    /// `calcMinTurnRadius`'s time to travel that distance, in frames.
    pub turn_time: f32,
    /// The transport's `DoorDelay` in frames.
    pub door_delay: u32,
    /// `StartAtPreferredHeight` (default true) and `StartAtMaxSpeed`.
    #[serde(default)]
    pub start_at_preferred_height: bool,
    #[serde(default)]
    pub start_at_max_speed: bool,
    /// `ExitPitchRate` (radians per frame).
    #[serde(default)]
    pub exit_pitch_rate: f32,
    /// `DeliveryDecal` and `DeliveryDecalRadius` (client presentation only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decal: Option<(crate::objects::RadiusDecalTemplate, f32)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Nugget {
    Generic(Box<Generic>),
    /// `DeliverPayload`.
    DeliverPayload(Box<Delivery>),
    /// `FireWeapon`: `createAndFireTempWeapon` at the secondary position.
    FireWeapon {
        weapon: String,
    },
    /// `ApplyRandomForce`: impulse and angular rates on the primary object.
    ApplyRandomForce {
        spin_rate: f32,
        min_magnitude: f32,
        max_magnitude: f32,
        min_pitch: f32,
        max_pitch: f32,
    },
    /// `Attack`: the primary locks WeaponSlot temporarily and attacks the secondary
    /// position with NumberOfShots. Its DeliveryDecal is client presentation only.
    Attack {
        slot: usize,
        shots: i32,
    },
    /// A nugget kind that is not ported.
    Unsupported {
        name: String,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ocl {
    pub nuggets: Vec<Nugget>,
}

fn preserve_layer_default() -> bool {
    true
}
