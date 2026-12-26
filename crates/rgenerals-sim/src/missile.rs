//! `MissileAIUpdate` state: the module data, the missile's state machine fields and
//! the slice of `AIUpdateInterface` a projectile uses (AI_IDLE / AI_MOVE_TO with an
//! object or position goal, quick straight paths and `doLocomotor`). World
//! integration lives in `objects/missile.rs`. See docs/PROJECTILE.md.
use crate::route::Path;
use rgenerals_compat::checksum::Crc;
use serde::{Deserialize, Serialize};

/// MissileAIUpdate.cpp BIGNUM.
pub const BIGNUM: f32 = 99999.0;
/// `projectileFireAtObjectOrPosition`'s APPROACH_HEIGHT.
pub const APPROACH_HEIGHT: f32 = 10.0;
/// `m_nextTargetTrackTime`'s and `m_fuelExpirationDate`'s "never".
pub const NEVER: u32 = 0x7fff_ffff;

/// `MissileAIUpdateModuleData`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub try_to_follow_target: bool,
    /// FuelLifetime in frames (0: never runs out).
    pub fuel_lifetime: u32,
    pub ignition_delay: u32,
    /// InitialVelocity per frame.
    pub initial_velocity: f32,
    /// DistanceToTravelBeforeTurning.
    pub initial_distance: f32,
    /// DistanceToTargetBeforeDiving.
    pub dive_distance: f32,
    /// DistanceToTargetForLock.
    pub lock_distance: f32,
    pub use_weapon_speed: bool,
    pub detonate_on_no_fuel: bool,
    pub detonate_calls_kill: bool,
    pub kill_self_delay: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garrison_hit_kill: Option<crate::projectile::GarrisonHitKill>,
    /// CloseEnoughDist of the THRUST locomotor (getCloseEnoughDist).
    pub close_enough: f32,
    /// DistanceScatterWhenJammed.
    #[serde(default = "default_jammed_scatter")]
    pub jammed_scatter: f32,
}
fn default_jammed_scatter() -> f32 {
    75.0
}

/// `MissileStateType`, in the original order (`m_state >= IGNITION` compares it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Prelaunch,
    Launch,
    Ignition,
    AttackNoTurn,
    Attack,
    Kill,
    KillSelf,
    Dead,
}

/// The projectile's AIStateMachine states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiState {
    Idle,
    MoveTo,
    /// AI_FOLLOW_WAYPOINT_PATH (a script's NAMED_FIRE_WEAPON_FOLLOWING_WAYPOINT_PATH).
    FollowPath,
    Dead,
}

/// One flying missile.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Missile {
    pub data: Data,
    pub state: State,
    pub state_timestamp: u32,
    pub launcher: u32,
    /// `m_victimID`.
    pub victim: Option<u32>,
    pub armed: bool,
    pub fuel_expiration: u32,
    /// `m_noTurnDistLeft`.
    pub no_turn_left: f32,
    pub prev_position: [f32; 3],
    pub max_accel: f32,
    pub tracking: bool,
    pub original_target: [f32; 3],
    /// `m_detonationWeaponTmpl` (None: detonate kills the missile itself).
    pub weapon: Option<crate::projectile::Weapon>,
    pub damage: f32,
    pub damage_type: crate::damage_types::DamageType,
    pub death_type: String,
    pub launcher_player: u32,
    pub bonus_flags: u32,
    pub bonus_set: Option<crate::veterancy::BonusSet>,
    /// OBJECT_STATUS_NO_COLLISIONS / MISSILE_KILLING_SELF, the hidden drawable.
    pub no_collisions: bool,
    pub hidden: bool,
    /// `m_framesTillDecoyed`: the frame the missile turns to a countermeasure (0: never).
    pub decoy_frame: u32,
    /// `m_noDamage`: a decoyed missile's detonation deals no damage.
    pub no_damage: bool,
    /// MODELCONDITION_JAMMED, set by `projectileNowJammed`.
    #[serde(default)]
    pub jammed: bool,
    /// `Object::getLayer`: the bridge layer the missile flies over, else the ground.
    #[serde(default = "ground_layer")]
    pub layer: u8,
    pub ai: Ai,
}
fn ground_layer() -> u8 {
    crate::route::LAYER_GROUND
}

/// The `AIUpdateInterface` fields a missile uses.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Ai {
    pub state: AiState,
    /// The state machine's goal object and goal position.
    pub goal_object: Option<u32>,
    pub goal_position: [f32; 3],
    /// AIMoveToState / AIInternalMoveToState `m_goalPosition`, `m_pathGoalPosition`.
    pub move_goal: [f32; 3],
    pub path_goal: [f32; 3],
    pub path_timestamp: u32,
    /// AIInternalMoveToState `m_waitingForPath`.
    pub waiting: bool,
    pub path: Option<Path>,
    /// `m_locomotorGoalType == POSITION_ON_PATH` (else NONE).
    pub on_path: bool,
    pub movement_complete: bool,
    pub desired_speed: f32,
    /// `m_isAiDead`.
    pub dead: bool,
    /// AIIdleState's random sleep offset (the onEnter draw).
    pub idle_offset: u32,
    /// A temporary AI_MOVE_TO state's end frame (`m_temporaryStateFramEnd`).
    pub temporary: Option<u32>,
    /// AIFollowWaypointPathState `m_currentWaypoint` / `m_priorWaypoint`.
    #[serde(default)]
    pub waypoint: Option<usize>,
    #[serde(default)]
    pub prior_waypoint: Option<usize>,
}

impl Missile {
    /// The constructor (before `projectileLaunchAtObjectOrPosition`).
    pub fn new(data: Data, now: u32, position: [f32; 3]) -> Self {
        let no_turn_left = data.initial_distance;
        Self {
            data,
            state: State::Prelaunch,
            state_timestamp: now,
            launcher: 0,
            victim: None,
            armed: false,
            fuel_expiration: 0,
            no_turn_left,
            prev_position: position,
            max_accel: BIGNUM,
            tracking: false,
            original_target: [0.0; 3],
            weapon: None,
            damage: 0.0,
            damage_type: crate::damage_types::DamageType::Explosion,
            death_type: "NORMAL".into(),
            launcher_player: 0,
            bonus_flags: 0,
            bonus_set: None,
            no_collisions: false,
            hidden: false,
            decoy_frame: 0,
            no_damage: false,
            jammed: false,
            layer: crate::route::LAYER_GROUND,
            ai: Ai {
                state: AiState::Idle,
                goal_object: None,
                goal_position: [0.0; 3],
                move_goal: [0.0; 3],
                path_goal: [0.0; 3],
                path_timestamp: 0,
                waiting: false,
                path: None,
                on_path: false,
                movement_complete: false,
                desired_speed: crate::motion::FAST_AS_POSSIBLE,
                dead: false,
                idle_offset: 0,
                temporary: None,
                waypoint: None,
                prior_waypoint: None,
            },
        }
    }
    /// `switchToState`.
    pub fn switch_to(&mut self, state: State, now: u32) {
        if self.state != state {
            self.state = state;
            self.state_timestamp = now;
        }
    }
    pub fn hash_state(&self, id: u32, crc: &mut Crc) {
        let mut word = |v: u32| crc.update(&v.to_le_bytes());
        let opt = |v: Option<u32>| v.unwrap_or(u32::MAX);
        word(id);
        word(self.state as u32);
        word(self.state_timestamp);
        word(self.launcher);
        word(opt(self.victim));
        word(u32::from(self.armed));
        word(self.fuel_expiration);
        word(self.no_turn_left.to_bits());
        word(self.max_accel.to_bits());
        word(u32::from(self.tracking));
        word(u32::from(self.no_collisions));
        for v in self
            .prev_position
            .iter()
            .chain(&self.original_target)
            .chain(&self.ai.goal_position)
            .chain(&self.ai.move_goal)
            .chain(&self.ai.path_goal)
        {
            word(v.to_bits());
        }
        word(self.ai.state as u32);
        word(opt(self.ai.goal_object));
        word(self.ai.path_timestamp);
        word(self.ai.path.as_ref().map_or(0, |p| p.nodes.len() as u32));
        word(u32::from(self.ai.on_path));
        word(u32::from(self.ai.waiting));
        word(u32::from(self.ai.dead));
        word(self.ai.idle_offset);
        word(self.ai.temporary.unwrap_or(u32::MAX));
    }
}

/// `AIStates.cpp isSamePosition`: 2D, tolerance (distance/10) squared.
pub fn is_same_position(ours: [f32; 3], prev: [f32; 3], cur: [f32; 3]) -> bool {
    let diff = [cur[0] - prev[0], cur[1] - prev[1]];
    let to = [cur[0] - ours[0], cur[1] - ours[1]];
    let tolerance = (to[0] * to[0] + to[1] * to[1]) * (1.0 / (10.0 * 10.0));
    diff[0] * diff[0] + diff[1] * diff[1] <= tolerance
}

/// `AIUpdateInterface::computeQuickPath` for a projectile: keep a path that already
/// ends at the destination, else a fresh two-node straight path.
pub fn quick_path(
    path: &mut Option<Path>,
    position: [f32; 3],
    layer: u8,
    destination: [f32; 3],
) -> bool {
    if let Some(p) = path {
        let last = p.last();
        if last.next_optimized.is_none() {
            let d: [f32; 3] = std::array::from_fn(|i| destination[i] - last.pos[i]);
            if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < 0.25 {
                return false;
            }
        }
    }
    *path = Some(Path::quick(position, layer, destination));
    true
}
