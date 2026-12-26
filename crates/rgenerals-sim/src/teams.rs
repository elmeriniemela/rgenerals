//! TeamTemplateInfo and runtime Team instances. Asset dictionaries stay in the host.
use crate::scripts::Script;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Unit {
    pub name: String,
    pub min: i32,
    pub max: i32,
}
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Spec {
    pub prototype: usize,
    pub units: Vec<Unit>,
    /// TeamTemplateInfo m_transportUnitType, m_teamStartsFull and
    /// m_startReinforceWaypoint (a waypoint name) for CREATE_REINFORCEMENT_TEAM.
    #[serde(default)]
    pub transport: String,
    #[serde(default)]
    pub starts_full: bool,
    #[serde(default)]
    pub reinforcement_origin: String,
    /// `m_transportsExit`: reinforcement transports leave the map after unloading.
    #[serde(default)]
    pub transports_exit: bool,
    /// Host capability boundaries, never substituted with another product.
    pub unavailable_products: Vec<(String, String)>,
    pub priority: i32,
    /// teamProductionPrioritySuccessIncrease / FailureDecrease.
    #[serde(default)]
    pub priority_success: i32,
    #[serde(default)]
    pub priority_failure: i32,
    pub max_instances: i32,
    pub idle_frames: i32,
    pub condition: String,
    pub execute_actions: bool,
    pub on_create: String,
    pub home: Option<[f32; 3]>,
    pub recruitable: bool,
    pub reinforce: bool,
    /// teamOnIdleScript.
    #[serde(default)]
    pub on_idle: String,
    /// teamOnDestroyedScript and teamDestroyedThreshold.
    #[serde(default)]
    pub on_destroyed: String,
    #[serde(default)]
    pub destroyed_threshold: f32,
    /// teamOnUnitDestroyedScript, teamEnemySightedScript and teamAllClearScript.
    #[serde(default)]
    pub on_unit_destroyed: String,
    #[serde(default)]
    pub on_enemy_sighted: String,
    #[serde(default)]
    pub on_all_clear: String,
    /// teamGenericScriptHook0..15 (empty names included).
    #[serde(default)]
    pub generic_hooks: Vec<String>,
    /// teamAttackCommonTarget.
    #[serde(default)]
    pub attack_common_target: bool,
}
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Rules {
    pub seconds: f32,
    pub poor_rate: f32,
    pub wealthy_rate: f32,
    pub resources_to_build: f32,
    pub max_recruit_distance: f32,
    /// AIData AttackPriorityDistanceModifier.
    pub attack_priority_distance: f32,
}
/// AttackPriorityInfo: a script-named set of per-template attack priorities.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct AttackPriority {
    pub name: String,
    pub default: i32,
    pub priorities: std::collections::BTreeMap<String, i32>,
}
impl AttackPriority {
    /// ATTACK_PRIORITY_DEFAULT.
    pub const DEFAULT: i32 = 1;
    pub fn priority(&self, template: &str) -> i32 {
        self.priorities
            .get(template)
            .copied()
            .unwrap_or(self.default)
    }
}
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Instance {
    pub prototype: usize,
    pub active: bool,
    pub created: bool,
    pub removed: bool,
    /// m_shouldAttemptGenericScript.
    pub generic: [bool; 16],
    /// m_currentWaypoint (an index into the map's waypoints).
    pub waypoint: Option<usize>,
    /// m_commonAttackTarget (teamAttackCommonTarget teams' shared victim).
    pub common_target: Option<u32>,
    pub hooks: Hooks,
    /// m_enteredOrExited: a member entered or left a trigger area since the last
    /// Team::updateState.
    pub entered_or_exited: bool,
    /// m_isRecruitablitySet / m_isRecruitable: overrides the prototype's
    /// teamIsAIRecruitable.
    pub recruitable: Option<bool>,
    /// Team::m_teamRelations: overrides of this team's view of other team instances.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub relations: std::collections::BTreeMap<u32, crate::players::Relationship>,
    /// Team::m_playerRelations: overrides of this team's view of players.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub player_relations: std::collections::BTreeMap<u32, crate::players::Relationship>,
    /// Team::m_state (TEAM_SET_STATE).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub state: String,
}
/// Team::updateState's onDestroyed and onIdle bookkeeping.
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
pub struct Hooks {
    /// m_curUnits.
    pub units: i32,
    /// m_destroyThreshold (-1 once fired).
    pub destroy_threshold: i32,
    /// m_wasIdle.
    pub was_idle: bool,
    /// m_seeEnemy (m_prevSeeEnemy is its value before the frame's check).
    #[serde(default)]
    pub see_enemy: bool,
}
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
pub struct ConditionCopy {
    pub checked: bool,
    pub script: Option<Script>,
}
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct System {
    pub specs: Vec<Spec>,
    pub rules: Rules,
    /// Stable instance identities; removed non-singletons never alias later teams.
    pub instances: Vec<Instance>,
    pub conditions: Vec<ConditionCopy>,
    /// ScriptEngine's named attack priority sets (the default set is `None`).
    pub attack_sets: Vec<AttackPriority>,
    /// TeamPrototype::getAttackPriorityName, per prototype.
    pub attack_set_of: Vec<Option<usize>>,
    /// Player::m_teamRelations: each player's overrides of its view of team instances.
    #[serde(default)]
    pub player_team_relations: std::collections::BTreeMap<
        u32,
        std::collections::BTreeMap<u32, crate::players::Relationship>,
    >,
}
