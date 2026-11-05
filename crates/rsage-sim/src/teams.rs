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
    /// Host capability boundaries, never substituted with another product.
    pub unavailable_products: Vec<(String, String)>,
    pub priority: i32,
    pub max_instances: i32,
    pub idle_frames: i32,
    pub condition: String,
    pub execute_actions: bool,
    pub on_create: String,
    pub home: Option<[f32; 3]>,
    pub recruitable: bool,
    pub reinforce: bool,
    /// Idle/destroyed/sighted hooks, decoded but not executed.
    pub other_hooks: Vec<String>,
    /// teamGenericScriptHook0..15 (empty names included).
    #[serde(default)]
    pub generic_hooks: Vec<String>,
    /// teamAttackCommonTarget.
    #[serde(default)]
    pub attack_common_target: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct Rules {
    pub seconds: f32,
    pub poor_rate: f32,
    pub wealthy_rate: f32,
    pub resources_to_build: f32,
    pub max_recruit_distance: f32,
}
#[derive(Debug, Clone, Serialize)]
pub struct Instance {
    pub prototype: usize,
    pub active: bool,
    pub created: bool,
    pub removed: bool,
    /// m_shouldAttemptGenericScript.
    pub generic: [bool; 16],
    /// m_currentWaypoint (an index into the map's waypoints).
    pub waypoint: Option<usize>,
}
#[derive(Debug, Clone, Default, Serialize)]
pub struct ConditionCopy {
    pub checked: bool,
    pub script: Option<Script>,
}
#[derive(Debug, Clone, Serialize)]
pub struct System {
    pub specs: Vec<Spec>,
    pub rules: Rules,
    /// Stable instance identities; removed non-singletons never alias later teams.
    pub instances: Vec<Instance>,
    pub conditions: Vec<ConditionCopy>,
}
