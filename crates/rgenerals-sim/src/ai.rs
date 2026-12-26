//! AIUpdateInterface's main AIStateMachine subset (AIStates.cpp / AIUpdate.cpp):
//! AI_IDLE, AI_MOVE_TO and AI_ATTACK_OBJECT, with the ported aim/fire child
//! machine inside the attack state. Original source copyright Electronic Arts;
//! see docs/LICENSE.md and docs/NOTICE.md.
//!
//! Explicit boundaries (recorded as diagnostics, never approximated):
//! crates remain boundaries. AI_MOVE_TO follows original ground paths when the world
//! lends movement services (see `motion`), otherwise the unit holds position;
//! attacks need the ported weapon subset.
pub mod chinook;
mod dock;
mod guard;
pub mod jet;
mod rappel;
mod truck;
mod waypoint;
use crate::attack::{self, Attack};
use crate::motion::{self, Motion};
use crate::scheduler::{SLEEP_FOREVER, SLEEP_NONE};
use crate::state_machine::{self as sm, Bindings, Definition, Machine};
use crate::supply::{FindOptions, Hub, Truck};
use crate::turret::{self, Turret};
use rgenerals_compat::random::Random;
use serde::{Deserialize, Serialize};

pub const AI_IDLE: u32 = 0;
pub const AI_MOVE_TO: u32 = 1;
pub const AI_FOLLOW_WAYPOINT_PATH_AS_TEAM: u32 = 2;
pub const AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS: u32 = 3;
pub const AI_FOLLOW_WAYPOINT_PATH_AS_TEAM_EXACT: u32 = 4;
pub const AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS_EXACT: u32 = 5;
pub const AI_FOLLOW_PATH: u32 = 6;
pub const AI_FOLLOW_EXITPRODUCTION_PATH: u32 = 7;
pub const AI_MOVE_OUT_OF_THE_WAY: u32 = 23;
pub const AI_MOVE_AND_TIGHTEN: u32 = 24;
/// AIMoveAndEvacuateState: move, then empty the transport (and, for the exiting
/// variant, AIMoveAndDeleteState back to where it started).
pub const AI_MOVE_AND_EVACUATE: u32 = 25;
pub const AI_MOVE_AND_EVACUATE_AND_EXIT: u32 = 26;
pub const AI_MOVE_AND_DELETE: u32 = 27;
pub const AI_ATTACK_OBJECT: u32 = 10;
/// AIAttackState(follow false, attacking an object, force attacking).
pub const AI_FORCE_ATTACK_OBJECT: u32 = 11;
pub const AI_ATTACK_POSITION: u32 = 9;
pub const AI_DEAD: u32 = 13;
pub const AI_DOCK: u32 = 14;
pub const AI_ENTER: u32 = 15;
pub const AI_FACE_OBJECT: u32 = 33;
pub const AI_FACE_POSITION: u32 = 34;
pub const AI_RAPPEL_INTO: u32 = 35;
pub const AI_EXIT: u32 = 37;
pub const AI_BUSY: u32 = 41;
pub const AI_WANDER: u32 = 18;
pub const AI_PANIC: u32 = 19;
pub const AI_MOVE_AWAY_FROM_REPULSORS: u32 = 39;
pub const AI_WANDER_IN_PLACE: u32 = 40;
pub const AI_GUARD_RETALIATE: u32 = 43;
pub const AI_GUARD_TUNNEL_NETWORK: u32 = 21;
pub const AI_GUARD: u32 = 16;
pub const AI_HUNT: u32 = 17;
pub const AI_ATTACK_SQUAD: u32 = 20;
pub const AI_ATTACK_AREA: u32 = 28;
pub const AI_ATTACK_MOVE_TO: u32 = 30;
pub const AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS: u32 = 31;
pub const AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_TEAM: u32 = 32;
/// AttitudeType (TeamTemplateInfo m_initialTeamAttitude, `teamAggressiveness`).
pub const AI_SLEEP: i8 = -2;
pub const AI_PASSIVE: i8 = -1;
pub const AI_NORMAL: i8 = 0;
pub const AI_ALERT: i8 = 1;
pub const AI_AGGRESSIVE: i8 = 2;
/// AIStates.h ATTACK_RETRY_COUNT / ATTACK_CLOSE_ENOUGH_CELLS.
const ATTACK_RETRY_COUNT: i32 = 5;
const ATTACK_CLOSE_ENOUGH_CELLS: f32 = 8.0;
/// AIStates.cpp IDLE_COUNTDOWN_DELAY = LOGICFRAMES_PER_SECOND * 2.
pub const IDLE_COUNTDOWN_DELAY: u32 = 60;
/// Nested AIAttackMoveStateMachines the AIStateMachine constructor initializes.
pub const NESTED_IDLE_MACHINES: usize = 3;
/// Human-controlled, uncontained infantry with default attack priorities.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mood {
    pub idle: bool,
    /// `AAS_Idle_Attack_Buildings`: idle acquisition may target enemy structures.
    #[serde(default)]
    pub attack_buildings: bool,
    /// `AAS_Idle_Stealthed`: idle acquisition continues while stealthed.
    #[serde(default)]
    pub stealthed: bool,
    /// `AAS_Idle_Not_While_Attacking`: no automatic targets while attacking.
    #[serde(default)]
    pub not_while_attacking: bool,
    /// `canAutoAcquire`: any AutoAcquireEnemiesWhenIdle bit, `No` included.
    #[serde(default)]
    pub auto_acquire: bool,
    pub check_rate: u32,
    pub vision_range: f32,
    /// VisionRange × GuardOuterModifierAI, for units an AI player controls.
    #[serde(default)]
    pub ai_vision_range: f32,
    /// AIData AlertRangeModifier and AggressiveRangeModifier (AI units only).
    #[serde(default)]
    pub alert: f32,
    #[serde(default)]
    pub aggressive: f32,
    #[serde(default)]
    pub guard: GuardData,
}
/// AIData guard settings as one unit sees them (`GuardInnerModifierHuman` applied to
/// its vision range, scan rates and chase duration in frames).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardData {
    pub inner_range: f32,
    /// VisionRange × GuardInnerModifierAI.
    #[serde(default)]
    pub ai_inner_range: f32,
    pub scan_rate: u32,
    pub return_scan_rate: u32,
    pub chase_frames: u32,
}

pub const NO_MAX_SHOTS_LIMIT: i32 = 0x7fff_ffff;

/// `AI::findClosestEnemy` qualifiers beyond CAN_ATTACK.
#[derive(Debug, Clone, Copy, Default)]
pub struct Qualifiers {
    pub attack_buildings: bool,
    pub within_attack_range: bool,
    /// CAN_SEE for a unit that needs line of sight to attack.
    pub can_see: bool,
    /// UNFOGGED: only targets whose shroud status is clear to the controller.
    pub unfogged: bool,
    /// PartitionFilterPolygonTrigger: only targets inside this trigger area.
    pub area: Option<usize>,
    /// IGNORE_INSIGNIFICANT_BUILDINGS when AIData AttackIgnoreInsignificantBuildings.
    pub ignore_insignificant: bool,
    /// Search without the unit's attack priority set (a NULL AttackPriorityInfo).
    pub no_attack_info: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandSource {
    Player,
    /// CMD_FROM_SCRIPT.
    Script,
    Ai,
    /// CMD_FROM_DOZER: a bored dozer going after a mine (mines are not attackable
    /// from the AI).
    Dozer,
}

/// Team::getTeamTargetObject for the object's team; a target that fails its checks
/// is cleared.
fn team_target_object<W: World>(world: &W, effects: &mut Effects, id: u32) -> Option<u32> {
    let target = effects
        .team_target
        .unwrap_or_else(|| world.team_target(id))?;
    if world.team_target_valid(target) {
        return Some(target);
    }
    effects.team_target = Some(None);
    None
}
/// Team::setTeamTargetObject: only computer players above Easy share a target.
fn set_team_target_object<W: World>(
    world: &W,
    effects: &mut Effects,
    id: u32,
    target: Option<u32>,
) {
    if target.is_none()
        || (world.ai_controlled(id) && world.difficulty(id) != crate::scripts::Difficulty::Easy)
    {
        effects.team_target = Some(target);
    }
}
/// AIAttackFireWeaponState::onEnter: a common-target team without a target adopts
/// the victim.
fn claim_team_target<W: World>(world: &W, effects: &mut Effects, id: u32, victim: u32) {
    if world.team_attacks_common_target(id) && team_target_object(world, effects, id).is_none() {
        set_team_target_object(world, effects, id, Some(victim));
    }
}

/// What the AI needs to know about the world for one callback.
pub trait World {
    fn now(&self) -> u32;
    /// `AI::findClosestRepulsor(obj, obj->getVisionRange())` (None unless repulsors
    /// are enabled and the object is CAN_BE_REPULSED).
    fn closest_repulsor(&self, _id: u32, _ctx: Option<&motion::Ctx>) -> Option<u32> {
        None
    }
    /// `getVisionRange() + RepulsedDistance`.
    fn repulsed_radius(&self, _id: u32) -> f32 {
        0.0
    }
    /// The current locomotor's WanderWidthFactor.
    fn wander_width(&self, _id: u32) -> f32 {
        0.0
    }
    /// WanderAboutPointRadius of the locomotor chooseLocomotorSet(SET_WANDER) leaves
    /// current.
    fn wander_about_point_radius(&self, _id: u32) -> Option<f32> {
        None
    }
    /// `AI::findClosestEnemy` as `getNextMoodTarget` calls it.
    fn closest_enemy(
        &self,
        _id: u32,
        _range: f32,
        _qualifiers: Qualifiers,
        _ctx: Option<&motion::Ctx>,
    ) -> Option<u32> {
        None
    }
    /// Squad::getLiveObjects: the squad's existing selectable objects, in order.
    fn squad_live(&self, _squad: &[u32]) -> Vec<u32> {
        vec![]
    }
    /// getClosestObject over the squad with the same map status (2-D, from centers).
    fn closest_on_squad(&self, _id: u32, _squad: &[u32]) -> Option<u32> {
        None
    }
    /// ScriptEngine::getChooseVictimAlwaysUsesNormal.
    fn choose_victim_always_normal(&self) -> bool {
        false
    }
    /// `AI::findClosestEnemy(9999.9, CAN_ATTACK)` as AIHuntState calls it (again
    /// without the attack priority set when the player hunts with everything).
    fn hunt_target(&self, _id: u32, _ctx: Option<&motion::Ctx>) -> Option<u32> {
        None
    }
    /// The controlling player's `getUnitsShouldHunt` (PLAYER_HUNT).
    fn units_should_hunt(&self, _id: u32) -> bool {
        false
    }
    /// The same inside a trigger area, as AIAttackAreaState calls it.
    fn area_target(&self, _id: u32, _area: usize, _ctx: Option<&motion::Ctx>) -> Option<u32> {
        None
    }
    /// ThingTemplate::isEnterGuard.
    fn enter_guard(&self, _id: u32) -> bool {
        false
    }
    /// The object's team template sets m_attackCommonTarget.
    fn team_attacks_common_target(&self, _id: u32) -> bool {
        false
    }
    /// The object's team's m_commonAttackTarget, unchecked.
    fn team_target(&self, _id: u32) -> Option<u32> {
        None
    }
    /// Team::getTeamTargetObject's checks: the target is not stealthed and undetected
    /// (unless disguised), dead, contained or an aircraft.
    fn team_target_valid(&self, _target: u32) -> bool {
        false
    }
    /// AttackPriorityInfo::getPriority of the object's attack info for `target`
    /// (`None` without attack info).
    fn attack_priority(&self, _id: u32, _target: u32) -> Option<i32> {
        None
    }
    /// The identity of an object's Team, stable until it changes teams.
    fn team_identity(&self, _id: u32) -> Option<u32> {
        None
    }
    /// getAbleToAttackSpecificObject(ATTACK_NEW_TARGET, CMD_FROM_AI) is possible,
    /// perhaps after moving.
    fn able_to_attack_new(&self, _id: u32, _target: u32) -> bool {
        false
    }
    /// ActionManager::getCanAttackObject(ATTACK_NEW_TARGET) from `source` is POSSIBLE
    /// or POSSIBLE_AFTER_MOVING.
    fn can_attack_object_from(&self, _id: u32, _target: u32, _source: CommandSource) -> bool {
        false
    }
    /// TerrainLogic waypoint `index`: its snapped location and links in getLink order.
    fn waypoint(&self, _index: usize) -> Option<([f32; 3], Vec<usize>)> {
        None
    }
    /// Team::getCurrentWaypoint of the object's team.
    fn team_waypoint(&self, _id: u32) -> Option<usize> {
        None
    }
    /// AIGroup::getSpeed and getCenter of the object's team as an AI group.
    fn team_group_motion(&self, _id: u32) -> Option<(f32, [f32; 3])> {
        None
    }
    /// For a skirmish AI player's object, its team group's center and arrival
    /// distance (member count × SkirmishGroupFudgeDistance).
    fn skirmish_team_arrival(&self, _id: u32) -> Option<([f32; 3], f32)> {
        None
    }
    /// `AIGuardMachine::lookForInnerTarget`'s closest-object query, inside trigger
    /// area `area` when guarding one.
    fn guard_target(
        &self,
        _id: u32,
        _center: [f32; 3],
        _range: f32,
        _flying_only: bool,
        _area: Option<usize>,
        _reject_buildings: bool,
    ) -> Option<u32> {
        None
    }
    /// getMoodMatrixValue's MM_Controller_AI: the controlling player is not human.
    fn ai_controlled(&self, _id: u32) -> bool {
        false
    }
    /// Player::getPlayerDifficulty of the object's controlling player.
    fn difficulty(&self, _id: u32) -> crate::scripts::Difficulty {
        crate::scripts::Difficulty::Normal
    }
    /// The battle plans' sight scalar on `Object::m_visionRange`.
    fn sight_scalar(&self, _id: u32) -> f32 {
        1.0
    }
    /// getMoodMatrixActionAdjustment applies: AI-controlled and not an angry-mob
    /// member (INFANTRY with IGNORED_IN_GUI).
    fn mood_adjusts(&self, _id: u32) -> bool {
        false
    }
    /// Trigger area `area`'s getCenterPoint and getRadius.
    fn trigger_area(&self, _area: usize) -> Option<([f32; 3], f32)> {
        None
    }
    /// GameLogic::getFrameObjectsChangedTriggerAreas.
    fn triggers_changed(&self) -> u32 {
        0
    }
    /// `hasAttackedMeAndICanReturnFire` (consumes the clearable last attacker).
    fn attacker_to_return_fire(&self, _id: u32) -> Option<u32> {
        None
    }
    /// The source of the body's last damage info.
    fn last_damage_source(&self, _id: u32) -> Option<u32> {
        None
    }
    /// The same unless that damage was DAMAGE_HEALING.
    fn last_attacker(&self, _id: u32) -> Option<u32> {
        None
    }
    /// OBJECT_STATUS_IS_USING_ABILITY.
    fn using_ability(&self, _id: u32) -> bool {
        false
    }
    /// The bounding circle radius of the object's container (0 when uncontained).
    fn container_radius(&self, _id: u32) -> f32 {
        0.0
    }
    /// setGoalPositionClipped's map-edge clip of a player's goal.
    fn clip_goal(&self, _id: u32, position: [f32; 3]) -> [f32; 3] {
        position
    }
    /// privateGuardPosition's clip of a player's guard point outside the map.
    fn guard_point_on_map(&self, position: [f32; 3]) -> [f32; 3] {
        position
    }
    /// The current weapon slot (getCurrentWeapon).
    fn current_slot(&self, _id: u32) -> usize {
        0
    }
    /// A contained object's getLargestWeaponRange (-1 unarmed); None when uncontained.
    fn contained_weapon_range(&self, _id: u32) -> Option<f32> {
        None
    }
    fn effectively_dead(&self, id: u32) -> bool;
    fn exists(&self, id: u32) -> bool;
    /// Child attack-machine inputs for `id` attacking `victim`.
    fn attack_inputs(&self, id: u32, victim: u32) -> attack::Inputs;
    fn position_attack_inputs(&self, id: u32, _position: [f32; 3]) -> attack::Inputs {
        self.attack_inputs(id, 0)
    }
    fn position_attack_target(
        &self,
        _id: u32,
        _position: [f32; 3],
    ) -> Option<motion::AttackTarget> {
        None
    }
    fn choose_position_weapon(&self, id: u32) -> Option<usize> {
        self.can_attack(id).then_some(0)
    }
    fn position_turret_inputs(&self, _id: u32, _position: [f32; 3]) -> Option<turret::Inputs> {
        None
    }
    /// Whether the ported weapon/attack subset can drive this object's attacks.
    fn can_attack(&self, id: u32) -> bool;
    /// Whether weapon slot `slot` is in the ported firing subset.
    fn slot_fires(&self, _id: u32, slot: usize) -> bool {
        slot == 0
    }
    fn choose_weapon(&self, id: u32, _victim: u32, _from: CommandSource) -> Option<usize> {
        self.can_attack(id).then_some(0)
    }
    /// The slot held by `WeaponSet::m_curWeaponLockedStatus`, if any.
    fn weapon_lock(&self, _id: u32) -> Option<usize> {
        None
    }
    /// `Weapon::getMaxShotCount` of the slot.
    fn max_shots(&self, _id: u32, _slot: usize) -> i32 {
        NO_MAX_SHOTS_LIMIT
    }
    /// Weapon/victim inputs of attack movement for a ground mover.
    fn attack_target(&self, id: u32, victim: u32) -> Option<motion::AttackTarget>;
    /// The same inputs for an attacker without movement (an IMMOBILE structure),
    /// against `position` when given; outOfWeaponRangeObject/Position read them.
    fn fixed_attack_target(
        &self,
        _id: u32,
        _victim: u32,
        _position: Option<[f32; 3]>,
    ) -> Option<motion::AttackTarget> {
        None
    }
    fn turret_inputs(&self, _id: u32, _victim: u32) -> Option<turret::Inputs> {
        None
    }
    /// `TurretAI::m_enabled`.
    fn turret_enabled(&self, _id: u32) -> bool {
        true
    }
    /// The supply hub (dock modules and manager lists), when supply is enabled.
    fn hub(&self) -> Option<std::cell::RefMut<'_, Hub>> {
        None
    }
    fn facts(&self, _id: u32) -> Option<Facts> {
        None
    }
    /// `ActionManager::canTransferSuppliesAt`'s other refusals: a dock being sold, or
    /// one still shrouded to a human player's gatherer (fogged is fine).
    fn supply_dock_refused(&self, _truck: u32, _dock: u32) -> bool {
        false
    }
    /// The object has a ParkingPlaceBehavior (ChinookAIUpdate's getPP).
    fn has_parking(&self, _id: u32) -> bool {
        false
    }
    /// AIDockProcessDockState::findMyDrone: the player's KINDOF_DRONE produced by `id`.
    fn my_drone(&self, _id: u32) -> Option<u32> {
        None
    }
    /// The object's exit interface rally point, when set.
    fn rally_point(&self, _id: u32) -> Option<[f32; 3]> {
        None
    }
    /// The object's AI path (getAI()->getPath()).
    fn ai_path(&self, _id: u32) -> Option<&crate::route::Path> {
        None
    }
    /// Pathfinder::getRadiusAndCenter of the object.
    fn path_radius(&self, _id: u32) -> Option<(i32, bool)> {
        None
    }
    /// `ActionManager::canEnterObject` (CHECK_CAPACITY or not).
    fn can_enter(
        &self,
        _id: u32,
        _target: u32,
        _check_capacity: bool,
        _source: CommandSource,
    ) -> bool {
        false
    }
    /// ContainModuleInterface::isValidContainerFor.
    fn valid_container_for(&self, _container: u32, _rider: u32, _check_capacity: bool) -> bool {
        false
    }
    /// DISABLED_HELD (riding in a transport).
    fn held(&self, _id: u32) -> bool {
        false
    }
    /// KINDOF_AIRCRAFT and isAirborneTarget.
    fn airborne_aircraft(&self, _id: u32) -> bool {
        false
    }
    /// The current weapon set names no weapons (chooseWeapon always fails).
    fn unarmed(&self, _id: u32) -> bool {
        false
    }
    /// `getContainedBy` is set.
    fn contained(&self, _id: u32) -> bool {
        false
    }
    /// The owner's TunnelTracker container list: (tunnel, position).
    fn tunnels(&self, _id: u32) -> Vec<(u32, [f32; 3])> {
        vec![]
    }
    /// The owner's TunnelTracker `m_curNemesisID` and `m_nemesisTimestamp`.
    fn tunnel_nemesis(&self, _id: u32) -> Option<(u32, u32)> {
        None
    }
    /// TunnelTracker::getCurNemesis's target checks: alive and not stealthed and
    /// undetected unless disguised.
    fn nemesis_valid(&self, _target: u32) -> bool {
        false
    }
    /// TunnelTracker::updateNemesis's kinds: VEHICLE, STRUCTURE, INFANTRY or AIRCRAFT.
    fn nemesis_kind(&self, _target: u32) -> bool {
        false
    }
    /// The AI goal object of another object (a tunnel's victim).
    fn goal_object_of(&self, _id: u32) -> Option<u32> {
        None
    }
    /// `lookForInnerTarget`'s tunnel body check: the source of damage `tunnel` took
    /// less than `frames` ago, when an enemy of `id` that it can attack.
    fn tunnel_attacker(&self, _id: u32, _tunnel: u32, _frames: u32) -> Option<u32> {
        None
    }
    /// AIExitState's container checks: `None` fails (no exit interface), else
    /// whether the exit is busy (wait) or a door can be reserved.
    fn exit_door(&self, _id: u32, _container: u32) -> Option<ExitDoor> {
        None
    }
    fn enemies(&self, _a: u32, _b: u32) -> bool {
        false
    }
    /// `getProducerID` (0 = none).
    fn producer(&self, _id: u32) -> u32 {
        0
    }
    /// `getPP(producer)` and the PPInfo of the space the object holds.
    fn parking_info(&self, _id: u32) -> Option<crate::production::PpInfo> {
        None
    }
    /// `getPP(producer)->getApproachHeight()` when the producer has parking.
    fn parking_approach_height(&self, _id: u32) -> Option<f32> {
        None
    }
    /// The object is within 0.25 of its highest layer's height plus its producer's
    /// LandingDeckHeightOffset (JetTakeoffOrLandingState's wheel-screech test).
    fn touched_down(&self, _id: u32) -> bool {
        false
    }
    /// JetAIUpdate's `m_producerLocation`.
    fn producer_location(&self, _id: u32) -> [f32; 3] {
        [0.0; 3]
    }
    /// Whether `findSuitableAirfield` would find an airfield now.
    fn suitable_airfield(&self, _id: u32) -> bool {
        false
    }
    /// `getOrientation`.
    fn orientation(&self, _id: u32) -> f32 {
        0.0
    }
    /// An object's position (`getPosition`).
    fn object_position(&self, _id: u32) -> Option<[f32; 3]> {
        None
    }
    /// The current locomotor's MinSpeed is zero (AIFaceState::m_canTurnInPlace).
    fn turns_in_place(&self, _id: u32) -> bool {
        true
    }
    /// `Object::isMobile`.
    fn mobile(&self, _id: u32) -> bool {
        true
    }
    /// Clip state of each firing weapon slot.
    fn reload_data(&self, _id: u32) -> Vec<jet::ReloadData> {
        vec![]
    }
    /// OBJECT_STATUS_STEALTHED, not OBJECT_STATUS_DETECTED and not
    /// OBJECT_STATUS_DISGUISED (a disguised bomb truck can still be approached).
    fn hidden_victim(&self, _id: u32) -> bool {
        false
    }
    /// `getNextMoodTarget`'s idle veto: OBJECT_STATUS_STEALTHED (detected or not)
    /// and not riding a container whose passengers may fire.
    fn stealth_holds_fire(&self, _id: u32) -> bool {
        false
    }
    /// `Object::isOutOfAmmo` of a non-PROJECTILE: every weapon spent and never
    /// auto-reloading.
    fn out_of_ammo(&self, _id: u32) -> bool {
        false
    }
    /// `JetAIUpdate::isOutOfSpecialReloadAmmo`.
    fn out_of_special_reload_ammo(&self, _id: u32) -> bool {
        false
    }
    /// What `reserveRunway(id, landing)` would answer now.
    fn runway_available(&self, _id: u32, _landing: bool) -> bool {
        false
    }
    /// JetPauseBeforeTakeoffState::findWaiter: another jet holding one of the
    /// airfield's runways while taxiing to takeoff.
    fn runway_takeoff_waiter(&self, _id: u32) -> Option<u32> {
        None
    }
    /// OpenContain's active enter/exit requests, registered by AI_ENTER/AI_EXIT.
    fn transport_wanters(&self, _id: u32) -> bool {
        false
    }
    fn transport_empty(&self, _id: u32) -> bool {
        true
    }
    fn above_terrain(&self, _id: u32) -> bool {
        false
    }
    fn preferred_height(&self, _id: u32) -> f32 {
        0.0
    }
    fn structure_height(&self, _id: u32) -> Option<f32> {
        None
    }
    fn can_rappel(&self, _id: u32) -> bool {
        false
    }
    fn can_combat_drop(&self, _id: u32, _target: u32) -> bool {
        false
    }
    fn rappellers(&self, _id: u32) -> Vec<u32> {
        vec![]
    }
    fn gravity(&self, _id: u32) -> f32 {
        -1.0
    }
    fn transform(&self, id: u32) -> crate::matrix::Matrix {
        crate::matrix::Matrix::from_yaw(
            self.facts(id).map_or([0.0; 3], |f| f.position),
            self.orientation(id),
        )
    }
    /// OBJECT_STATUS_DECK_HEIGHT_OFFSET: parked on (or assigned to) a carrier deck.
    fn on_deck(&self, _id: u32) -> bool {
        false
    }
    /// OBJECT_STATUS_REASSIGN_PARKING.
    fn reassign_parking(&self, _id: u32) -> bool {
        false
    }
    /// FlightDeckBehavior::getTaxiLocations and getCreationLocations of the jet's
    /// runway.
    fn deck_taxi(&self, _id: u32) -> Option<Vec<[f32; 3]>> {
        None
    }
    fn deck_creation(&self, _id: u32) -> Option<Vec<[f32; 3]>> {
        None
    }
    /// calcBestParkingAssignment: where to park and whether a better space was found.
    fn deck_best_parking(&self, _id: u32) -> Option<([f32; 3], bool)> {
        None
    }
    /// The movement inputs of a locomotor set (`taxi`: SET_TAXIING).
    fn locomotor_set(&self, _id: u32, _taxi: bool) -> Option<jet::LocoSet> {
        None
    }
    /// `Player::hasUpgradeComplete` for the owner of `id`.
    fn upgrade_complete(&self, _id: u32, _upgrade: &str) -> bool {
        false
    }
    /// Computer-controlled trucks double their warehouse scan radius.
    fn computer_controlled(&self, _id: u32) -> bool {
        false
    }
    /// The object's controlling player (its team for AIAttackState::m_victimTeam).
    fn player(&self, _id: u32) -> Option<u32> {
        None
    }
    /// Player::findClosestByKindOf over the querying object's player (2D center distance).
    fn closest_of_kind(&self, _id: u32, _kind: &str) -> Option<u32> {
        None
    }
    /// PartitionManager::findPositionAround, including its start-angle draw.
    fn find_position_around(
        &self,
        _center: [f32; 3],
        _options: &FindOptions,
        _rng: &mut Random,
        _ctx: &motion::Ctx,
    ) -> Option<[f32; 3]> {
        None
    }
}

/// What the supply code reads about an object.
/// `isExitBusy` / `reserveDoorForExit` outcome for one exiting rider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExitDoor {
    Busy,
    /// Not busy: the container's position and layer for the rider's terrain test.
    Ready([f32; 3], u8),
    /// OpenContain's DOOR_1 without a rider test (garrisons).
    Open,
}
#[derive(Debug, Clone, Copy)]
pub struct Facts {
    pub position: [f32; 3],
    pub player: u32,
    /// isEffectivelyDead.
    pub dead: bool,
    /// OBJECT_STATUS_UNDER_CONSTRUCTION.
    pub constructing: bool,
    pub bounding_radius: f32,
    pub health: f32,
    pub max_health: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub state: Option<u32>,
    pub sleep_till: u32,
    pub initialized: bool,
    pub dead: bool,
    pub locked: bool,
    pub idle_inited: bool,
    pub goal_object: Option<u32>,
    pub goal_position: [f32; 3],
    pub current_victim: Option<u32>,
    pub next_mood_check: u32,
    pub idle_sleep_offset: u16,
    pub randomly_offset_mood: bool,
    pub attacking: bool,
    pub last_source: Option<CommandSource>,
    pub attack: attack::Snapshot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<motion::Snapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turret: Option<turret::Snapshot>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Ai {
    machine: Machine,
    s: AiState,
    attack: Attack,
    last_source: Option<CommandSource>,
    /// m_isAiDead (markAsDead) and the machine lock taken when entering AI_DEAD.
    dead: bool,
    locked: bool,
    /// Ground movement state (AIUpdateInterface path/locomotor goal fields).
    motion: Option<Motion>,
    /// SupplyTruckStateMachine (SupplyTruckAIUpdate only).
    supply: Option<Machine>,
    /// `m_turretAI`: TURRET_MAIN, then TURRET_ALT.
    turrets: Vec<Turret>,
    /// RailedTransportAIUpdate: only its own commands come from the player.
    #[serde(default)]
    railed: bool,
    /// FlightDeckBehavior: every command only designates its aircraft's order.
    #[serde(default)]
    deck: bool,
    /// HackInternetAIUpdate's UNPACKING, HACK_INTERNET or PACKING state (the world
    /// runs that machine while this one idles): not idle.
    #[serde(default)]
    hack_machine: bool,
}

/// Outputs of one callback chain that the caller applies to the world.
#[derive(Debug, Default)]
pub struct Effects {
    pub fired: Option<u32>,
    pub fired_position: Option<[f32; 3]>,
    /// AIDeadState::onEnter's notifyOfObjectCreationOrDestruction.
    pub count_changed: bool,
    /// The turret FIRE state's `preFireCurrentWeapon` / pre-attack reset, in order.
    pub weapon_calls: Vec<turret::Fire>,
    mood_target: Option<u32>,
    /// AIEnterState::update's enemy-held goal: aiAttackObject from the last source.
    enter_attack: Option<(u32, CommandSource)>,
    /// AIMoveToState::update's mood conversion: aiAttackMoveToPosition(CMD_FROM_AI).
    attack_move: Option<[f32; 3]>,
    /// AIFollowWaypointPathState::update's: aiAttackFollowWaypointPathAsTeam (true) or
    /// aiAttackFollowWaypointPath.
    attack_follow: Option<(usize, bool)>,
    /// Team::setCurrentWaypoint on the object's team.
    pub team_waypoint: Option<Option<usize>>,
    /// Team::setTeamTargetObject on the object's team.
    pub team_target: Option<Option<u32>>,
    /// doLocomotor's command and sleep for a ground mover.
    pub loco: Option<(motion::LocoCommand, u32)>,
    /// Diagnostic boundary notes (not authoritative state).
    pub boundaries: Vec<&'static str>,
    /// Player money deposits: (player, amount).
    pub deposits: Vec<(u32, u32)>,
    /// SupplyCenterDockUpdate::action's floating cash: (dock, docker position, owner,
    /// amount).
    pub cash: Vec<(u32, [f32; 3], u32, u32)>,
    /// Objects the update destroys (an emptied supply pile).
    pub destroy: Vec<u32>,
    /// RepairDockUpdate::action's attemptHealing: (object, amount, source).
    pub heals: Vec<(u32, f32, u32)>,
    /// SupplyCenterDockUpdate::action's GrantTemporaryStealth: (center, docker, frames).
    pub stealth_grants: Vec<(u32, u32, u32)>,
    /// AIEnterState: force this rider into the container (`addToContain`).
    pub force_contain: Option<u32>,
    /// RailedTransportDockUpdate::action took this docker: (dock, docker, orientation).
    pub railed_docking: Option<(u32, u32, f32)>,
    /// RailedTransportAIUpdate::privateEvacuate.
    pub railed_evacuate: bool,
    /// AssaultTransportAIUpdate::aiDoCommand: a non-AI command's state and goal position.
    pub assault_order: Option<(u32, [f32; 3])>,
    /// FlightDeckBehavior::aiDoCommand's designated order.
    pub deck_order: Option<crate::production::DeckOrder>,
    /// AIExitState: `exitObjectViaDoor` from this container.
    pub exit_via_door: Option<u32>,
    /// AITNGuardIdleState: `exitObjectInAHurry` from this tunnel.
    pub exit_in_a_hurry: Option<u32>,
    /// The owner's TunnelTracker nemesis and its timestamp, as last written.
    pub tunnel_nemesis: Option<Option<(u32, u32)>>,
    pub evacuate: Option<CommandSource>,
    pub held: Option<bool>,
    pub preferred_height: Option<f32>,
    pub reset_physics: bool,
    pub rappelling: Option<bool>,
    /// MODELCONDITION_PANICKING set or cleared.
    pub panicking: Option<bool>,
    pub rappel_velocity: Option<f32>,
    pub finish_rappel: Option<u32>,
    pub drop_riders: Vec<chinook::DropRider>,
    pub stop_rappellers: Vec<u32>,
    /// JetAIUpdate `friend_setAllowAirLoco` (and the forced taxiing set).
    pub jet_air_loco: Option<bool>,
    /// JetAIUpdate::friend_enableAfterburners: a persistent model condition event.
    pub jet_afterburner: Option<bool>,
    /// The states' `addAudioEvent` calls for the owner, in order.
    pub sounds: Vec<crate::objects::SoundSource>,
    /// JetOrHeliTaxiState(TO_PARKING): `reloadCountermeasures` at once.
    pub reload_countermeasures: bool,
    /// JetOrHeliCirclingDeadAirfieldState: a frame of OutOfAmmoDamagePerSecond, then
    /// (`rehome`) `setProducer(findSuitableAirfield())`.
    pub out_of_ammo_damage: bool,
    pub rehome: bool,
    /// The current locomotor's ultra-accurate/precise-Z/invalid-position flags.
    pub ultra_accurate: Option<bool>,
    /// JetOrHeliParkOrientState: scrubVelocity2D(0) and setPosition.
    pub park_at: Option<[f32; 3]>,
    /// JetOrHeliReloadAmmoState: setClipPercentFull's new ammo per weapon slot.
    pub clip_refill: Vec<(usize, u32)>,
    /// ParkingPlaceBehavior runway calls: reserveRunway(landing),
    /// transferRunwayReservationToNextInLineForTakeoff, releaseRunway, releaseSpace.
    pub reserve_runway: Option<bool>,
    /// calcBestParkingAssignment's swap into the better deck space.
    pub deck_promote: bool,
    /// clearStatus(OBJECT_STATUS_REASSIGN_PARKING).
    pub clear_reassign: bool,
    pub transfer_runway: bool,
    pub release_runway: bool,
    pub release_space: bool,
    /// Object::releaseWeaponLock(LOCKED_TEMPORARILY).
    pub release_temporary_lock: bool,
    /// JetAIUpdate::notifyVictimIsDead: a runway jet heads home once idle
    /// (m_returnToBaseFrame = now).
    pub return_to_base_now: bool,
    /// Locomotor::setMaxLift.
    pub loco_max_lift: Option<f32>,
    /// Locomotor::setMaxSpeed (until the next locomotor set change).
    pub loco_max_speed: Option<f32>,
    /// ParkingPlaceBehavior::setHealee calls: (airfield, add), in order.
    pub healees: Vec<(u32, bool)>,
    /// AIAttackState::onEnter's `setMaxShotCount(NO_MAX_SHOTS_LIMIT)` per slot.
    pub reset_max_shots: Vec<usize>,
    /// AIAttackState::onExit's `clearLeechRangeModeForAllWeapons`.
    pub clear_leech: bool,
    /// OBJECT_STATUS_IGNORING_STEALTH: set by AIAttackState::onEnter (for a weapon
    /// with a ContinueAttackRange), cleared by onExit.
    pub ignoring_stealth: Option<bool>,
    /// AIIdleState::update's `setState(AI_MOVE_AWAY_FROM_REPULSORS)`.
    repulsed: bool,
    /// `chooseLocomotorSet` from a state's onEnter (SET_PANIC, SET_WANDER).
    pub locomotor_set: Option<u8>,
    /// `getTeam()->setActive()` on the object's team.
    pub team_active: bool,
    /// ChinookEvacuateState: `removeAllContained(FALSE)`.
    pub remove_all_contained: bool,
}

/// AIMoveAndEvacuateState's m_origin and AIMoveAndDeleteState's
/// m_appendGoalPosition, with the internal move state they share (only one runs).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct EvacuateMove {
    st: motion::MoveState,
    origin: [f32; 3],
    append: bool,
}

struct Bound<'a, 'c, W: World> {
    ai: &'a mut AiState,
    attack: &'a mut Attack,
    turrets: &'a mut [Turret],
    world: &'a W,
    id: u32,
    rng: &'a mut Random,
    effects: &'a mut Effects,
    motion: Option<&'a mut Motion>,
    ctx: Option<&'a mut motion::Ctx<'c>>,
    last_source: Option<CommandSource>,
    /// The nested machine being run, if any (it has its own goal object).
    nest: Nest,
    /// The outer machine's current state when the callback chain began.
    outer: Option<u32>,
}
/// Which nested machine a callback chain runs inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nest {
    None,
    /// AIAttackMoveStateMachine: its idle does not scan.
    AttackMove,
    /// AIGuardMachine.
    Guard,
    /// AIAttackThenIdleStateMachine: its idle does not scan.
    Hunt,
}
/// The AI fields other than the machines (split from them for borrowing).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct AiState {
    // AIStateMachine goals
    goal_object: Option<u32>,
    /// AIFaceState::m_canTurnInPlace.
    face_turns_in_place: bool,
    /// privateMoveToObject: AI_MOVE_TO follows the goal object.
    move_to_object: bool,
    goal_position: [f32; 3],
    current_victim: Option<u32>,
    // AIIdleState
    idle_inited: bool,
    idle_sleep_offset: u16,
    // AIUpdateInterface mood timing and m_attitude
    next_mood_check: u32,
    attitude: i8,
    randomly_offset_mood: bool,
    mood: Option<Mood>,
    /// `m_allowedToChase` (an assault transport's members chase AI-ordered victims).
    allowed_to_chase: bool,
    // AIAttackState status/condition
    attacking: bool,
    position_attack: bool,
    /// AIAttackState::m_victimTeam.
    victim_player: Option<u32>,
    /// AIAttackState::m_originalVictimPos.
    #[serde(default)]
    original_victim_pos: Option<[f32; 3]>,
    /// AIAttackState::m_lockedWeaponOnEnter.
    locked_on_enter: Option<usize>,
    /// AIAttackApproachTargetState/PursueTargetState m_isInitialApproach, and the
    /// turret's temporary target found during that first approach.
    initial_approach: bool,
    temporary_target: Option<u32>,
    /// AIAttackPursueTargetState's own m_isInitialApproach.
    #[serde(default)]
    initial_pursuit: bool,
    /// AIData ForceIdleMSEC (frames).
    force_idle_frames: u32,
    /// The AI_MOVE_TO state's AIInternalMoveToState instance.
    move_to: motion::MoveState,
    goal_path: Vec<[f32; 3]>,
    /// ignoreObstacle argument of the pending follow-path command.
    goal_ignore: u32,
    follow: motion::Follow,
    tighten: motion::Tighten,
    group_used: bool,
    /// The AI_DOCK state's AIDockMachine.
    dock: Option<dock::Run>,
    /// SupplyTruckAIUpdate's carried state.
    truck: Option<Truck>,
    /// The AI_ATTACK_MOVE_TO state instance and its nested machine.
    attack_move: AttackMove,
    /// The AI_GUARD state's carried data and machine.
    guard: guard::Guard,
    /// The AI_ENTER state's AIInternalMoveToState instance.
    enter: motion::MoveState,
    /// JetAIUpdate's state.
    jet: Option<jet::Jet>,
    chinook: Option<chinook::Chinook>,
    rappel: rappel::Rappel,
    /// AIStateMachine::m_goalWaypoint.
    goal_waypoint: Option<usize>,
    /// The AI_FOLLOW_WAYPOINT_PATH_AS_TEAM and AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_TEAM
    /// state instances.
    waypoints: [waypoint::Follow; 2],
    /// The AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS and
    /// AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS state instances.
    #[serde(default)]
    alone: [waypoint::Follow; 2],
    /// The AI_FOLLOW_WAYPOINT_PATH_AS_TEAM_EXACT and _AS_INDIVIDUALS_EXACT states'
    /// AIInternalMoveToState instances and m_lastWaypoint.
    #[serde(default)]
    exact: [motion::MoveState; 2],
    #[serde(default)]
    exact_last: [Option<usize>; 2],
    /// AIUpdateInterface::m_completedWaypoint.
    #[serde(default)]
    completed_waypoint: Option<usize>,
    /// AIStateMachine::m_goalSquad (`squadFromTeam`: the team's members then).
    #[serde(default)]
    squad: Vec<u32>,
    /// The AI_HUNT state instance, also AI_ATTACK_AREA's (only one is ever current).
    hunt: waypoint::Hunt,
    /// AIStateMachine's temporary state and its last frame (m_temporaryStateFramEnd).
    temporary: Option<(u32, u32)>,
    /// The AI_MOVE_OUT_OF_THE_WAY state's AIInternalMoveToState instance.
    out_of_way: motion::MoveState,
    /// m_moveOutOfWay1 and m_moveOutOfWay2.
    move_out_of_way: [u32; 2],
    /// AI_MOVE_AWAY_FROM_REPULSORS and AI_WANDER_IN_PLACE.
    #[serde(default)]
    move_away: motion::MoveAway,
    /// The AI_MOVE_AND_EVACUATE(_AND_EXIT) and AI_MOVE_AND_DELETE states' instances.
    #[serde(default)]
    evacuate_move: EvacuateMove,
    /// StateMachine::lock taken by a state's onEnter (released by its onExit).
    #[serde(default)]
    state_lock: bool,
    #[serde(default)]
    wander_in_place: WanderInPlace,
    /// AI_WANDER: its AIFollowWaypointPathState and repulsor check timer.
    #[serde(default)]
    wander: Wander,
    /// AI_PANIC (AIPanicState): its own waypoint state and repulsor check timer.
    #[serde(default)]
    panic: Wander,
}
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct Wander {
    follow: waypoint::Follow,
    wait_frames: i32,
    timer: i32,
}
/// AIWanderInPlaceState: its own move state, origin and repulsor check timer.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct WanderInPlace {
    st: motion::MoveState,
    origin: [f32; 3],
    wait_frames: i32,
    timer: i32,
}
/// AIAttackMoveToState: its own move state, retry counters and the nested
/// AIAttackMoveStateMachine (AI_IDLE without scanning, AI_ATTACK_OBJECT).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct AttackMove {
    machine: Option<Machine>,
    /// The nested machine's goal object.
    goal: Option<u32>,
    st: motion::MoveState,
    frame_to_sleep: u32,
    retry: i32,
    command_src: Option<CommandSource>,
    used: bool,
}

struct VictimContext<'a, W: World> {
    world: &'a W,
    id: u32,
    victim: u32,
    position: Option<[f32; 3]>,
    /// outOfWeaponRangeObject/Position for the immobile machine; neither side moves
    /// during its step.
    out_of_range: bool,
}
impl<W: World> attack::Context for VictimContext<'_, W> {
    fn inputs(&self) -> attack::Inputs {
        match self.position {
            Some(position) => self.world.position_attack_inputs(self.id, position),
            None => self.world.attack_inputs(self.id, self.victim),
        }
    }
    fn out_of_range(&self) -> bool {
        self.out_of_range
    }
}

/// Movement services for the mobile attack machine (disjoint Bound borrows).
#[allow(clippy::too_many_arguments)]
fn mobile<'x, 'c, W: World>(
    machine_is_mobile: bool,
    world: &W,
    id: u32,
    victim: u32,
    position: Option<[f32; 3]>,
    last_source: Option<CommandSource>,
    no_air_chase: bool,
    motion: Option<&'x mut Motion>,
    ctx: Option<&'x mut motion::Ctx<'c>>,
) -> Option<attack::Mobile<'x, 'c>> {
    // A held rider is not mobile (`Object::isMobile`), but AIAttackAimAtTargetState
    // still turns it with its locomotor.
    if !machine_is_mobile {
        return None;
    }
    let target = match position {
        Some(p) => world.position_attack_target(id, p)?,
        None => world.attack_target(id, victim)?,
    };
    Some(attack::Mobile {
        motion: motion?,
        ctx: ctx?,
        target,
        // Only a human player's auto-acquired attack refuses to chase.
        from_ai: last_source == Some(CommandSource::Ai) && !world.ai_controlled(id),
        no_air_chase,
        held: world.held(id),
    })
}

/// Attack inputs for a victim or weapon that no longer exists, read by no exit.
fn gone_target(id: u32, victim: u32) -> motion::AttackTarget {
    motion::AttackTarget {
        victim,
        exists: false,
        query: crate::route::AttackQuery {
            shooter: id,
            attack_range: 0.0,
            minimum_range: 0.0,
            shooter_radius: 0.0,
            shooter_height: 0.0,
            line_of_sight: false,
            victim: None,
            victim_pos: [0.0; 3],
            container: 0,
            slaver: 0,
        },
        within_range: false,
        leech: false,
        center: [0.0; 3],
        orientation: 0.0,
        victim_immobile: false,
        turn_in_place: true,
        cannot_attack: false,
        pursuit: Default::default(),
    }
}

impl<'c, W: World> Bound<'_, 'c, W> {
    /// Run `f` on the nested AIAttackMoveStateMachine with its own goal object.
    fn nested_run<R>(&mut self, f: impl FnOnce(&mut Machine, &mut Self) -> R) -> R {
        self.run_nest(Nest::AttackMove, f)
    }
    /// Run `f` on a nested machine, whose goal object is swapped in for the call.
    fn run_nest<R>(&mut self, nest: Nest, f: impl FnOnce(&mut Machine, &mut Self) -> R) -> R {
        let mut machine = match nest {
            Nest::AttackMove => self.ai.attack_move.machine.take(),
            Nest::Guard => self.ai.guard.machine.take(),
            Nest::Hunt => self.ai.hunt.machine.take(),
            Nest::None => unreachable!(),
        }
        .expect("nested machine");
        self.swap_goal(nest);
        let outer = std::mem::replace(&mut self.nest, nest);
        let result = f(&mut machine, self);
        self.nest = outer;
        self.swap_goal(nest);
        match nest {
            Nest::AttackMove => self.ai.attack_move.machine = Some(machine),
            Nest::Guard => self.ai.guard.machine = Some(machine),
            Nest::Hunt => self.ai.hunt.machine = Some(machine),
            Nest::None => unreachable!(),
        }
        result
    }
    fn swap_goal(&mut self, nest: Nest) {
        let slot = match nest {
            Nest::AttackMove => &mut self.ai.attack_move.goal,
            Nest::Guard => &mut self.ai.guard.goal,
            Nest::Hunt => &mut self.ai.hunt.goal,
            Nest::None => return,
        };
        std::mem::swap(&mut self.ai.goal_object, slot);
    }
    fn nested_idle(&self) -> bool {
        self.ai
            .attack_move
            .machine
            .as_ref()
            .and_then(|m| m.snapshot().current)
            == Some(AI_IDLE)
    }
    /// `AI::getAdjustedVisionRangeForObject` with OWNERTYPE | MOOD, plus GUARDINNER
    /// when `inner`.
    fn adjusted_vision_range(&self, inner: bool) -> f32 {
        let Some(m) = self.ai.mood else { return 0.0 };
        // A contained unit uses its largest weapon range, without mood factors.
        if let Some(range) = self.world.contained_weapon_range(self.id) {
            return range;
        }
        let sight = self.world.sight_scalar(self.id);
        if !self.world.ai_controlled(self.id) {
            return sight
                * if inner {
                    m.guard.inner_range
                } else {
                    m.vision_range
                };
        }
        let range = sight
            * if inner {
                m.guard.ai_inner_range
            } else {
                m.ai_vision_range
            };
        match self.ai.attitude {
            AI_SLEEP => 0.0,
            AI_ALERT => range * m.alert,
            AI_AGGRESSIVE => range * m.aggressive,
            _ => range,
        }
    }
    /// `AIUpdateInterface::getNextMoodTarget`.
    fn next_mood_target(&mut self, called_by_ai: bool, during_idle: bool) -> Option<u32> {
        let now = self.world.now();
        let mood = self.ai.mood?;
        // Dead units and units doing a special ability acquire nothing.
        if self.world.effectively_dead(self.id)
            || self.world.using_ability(self.id)
            || (during_idle && !mood.idle)
            || (mood.not_while_attacking && self.ai.attacking)
        {
            return None;
        }
        // Stealthed units keep idle without AutoAcquireEnemiesWhenIdle Stealthed.
        if during_idle && !mood.stealthed && self.world.stealth_holds_fire(self.id) {
            return None;
        }
        // A common-target team's victim, if this member can attack it.
        if called_by_ai && self.world.team_attacks_common_target(self.id) {
            let victim = team_target_object(self.world, self.effects, self.id)
                .filter(|&v| self.world.able_to_attack_new(self.id, v));
            if victim.is_some() && self.ai.attitude >= AI_NORMAL {
                return victim;
            }
        }
        if called_by_ai {
            if now < self.ai.next_mood_check {
                return None;
            }
            self.ai.next_mood_check = now.wrapping_add(mood.check_rate);
            if self.ai.randomly_offset_mood {
                let half = (mood.check_rate as i32) >> 1;
                self.ai.next_mood_check = self
                    .ai
                    .next_mood_check
                    .wrapping_add(self.rng.int(-half, half) as u32);
                self.ai.randomly_offset_mood = false;
            }
        }
        let range = self.adjusted_vision_range(false);
        if range <= 0.0 {
            return None;
        }
        // A container's radius lets large buildings acquire across their outer range.
        let range = range + self.world.container_radius(self.id);
        // A computer player's passive unit answers only whoever damaged it last.
        if self.ai.attitude == AI_PASSIVE && self.world.ai_controlled(self.id) {
            return self.world.last_attacker(self.id);
        }
        let qualifiers = Qualifiers {
            attack_buildings: mood.attack_buildings,
            within_attack_range: called_by_ai && !self.world.ai_controlled(self.id),
            can_see: true,
            // Shroud limits a human player's automatic targeting, not attacking.
            unfogged: called_by_ai && !self.world.ai_controlled(self.id),
            area: None,
            ignore_insignificant: true,
            no_attack_info: false,
        };
        self.world
            .closest_enemy(self.id, range, qualifiers, self.ctx.as_deref())
    }
    /// `AIAttackMoveToState::update`.
    fn update_attack_move(&mut self) -> i32 {
        let now = self.world.now();
        if self.ai.jet.is_some() && self.world.out_of_special_reload_ammo(self.id) {
            // "We need to return to base to reload!"
            return sm::SUCCESS;
        }
        let mut force_retarget = false;
        let mut repath = false;
        if !self.nested_idle() {
            if let Some((m, _)) = self.moving() {
                m.set_goal_none();
            }
            self.nested_run(|m, b| m.update(now, b));
            if self.nested_idle() {
                force_retarget = true;
                repath = true;
                self.last_source = self.ai.attack_move.command_src;
            } else {
                return sm::CONTINUE;
            }
        }
        if self.nested_idle()
            && let Some(target) = self.next_mood_target(!force_retarget, false)
        {
            if let Some((m, _)) = self.moving() {
                m.ending_move_from_state();
            }
            self.ai.attack_move.goal = Some(target);
            self.nested_run(|m, b| m.set(AI_ATTACK_OBJECT, now, b).unwrap());
            // The attack was picked up from the AI; no update until next frame.
            self.last_source = Some(CommandSource::Ai);
            return sm::CONTINUE;
        }
        if self.ai.attack_move.frame_to_sleep > now {
            return sm::CONTINUE;
        } else if self.ai.attack_move.frame_to_sleep == now {
            repath = true;
        }
        let goal = self.ai.goal_position;
        let (mut st, position) = (
            std::mem::take(&mut self.ai.attack_move.st),
            self.ctx.as_deref().map(|c| c.position),
        );
        let mut ret = sm::CONTINUE;
        if let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
            if repath {
                m.enter_move_to(&mut st, c, goal);
                st.force_repath();
            }
            ret = m.update_move_to(&mut st, c);
        }
        if ret != sm::CONTINUE
            && self.ai.attack_move.retry >= 1
            && let Some(position) = position
        {
            let path_goal = st.path_goal();
            let (dx, dy) = (position[0] - path_goal[0], position[1] - path_goal[1]);
            let close = ATTACK_CLOSE_ENOUGH_CELLS * crate::pathfinding::CELL_SIZE;
            if dx * dx + dy * dy >= close * close {
                ret = sm::CONTINUE;
                self.ai.attack_move.retry -= 1;
                // Sleep 3 seconds: attacks continue, movement does not.
                self.ai.attack_move.frame_to_sleep = now + 3 * 30;
            }
        }
        self.ai.attack_move.st = st;
        ret
    }
    /// `AIAttackState::onEnter`; `exit` are the guard machine's attack parameters.
    fn attack_enter(&mut self, exit: Option<&guard::Exit>, follow: bool) -> i32 {
        self.attack.set_follow(follow);
        let now = self.world.now();
        if exit.is_some_and(|e| {
            e.should_exit(
                self.world.now(),
                self.attack_goal_position(),
                self.own_position(),
            )
        }) {
            return sm::SUCCESS;
        }
        if self.world.facts(self.id).is_some_and(|f| f.constructing)
            || self.world.out_of_ammo(self.id)
        {
            return sm::FAILURE;
        }
        let victim = self.ai.goal_object.unwrap_or(0);
        if !self.ai.position_attack
            && (!self.world.exists(victim) || self.world.effectively_dead(victim))
        {
            self.notify_victim_is_dead();
            return sm::FAILURE;
        }
        self.ai.victim_player = self.world.player(victim);
        // !isAbleToAttack (a passenger that may not fire, a sold or subdued unit, a
        // carrier without aircraft): the original's attack machine ends with failure
        // on its first update (cannotPossiblyAttackObject); this fails one frame
        // sooner.
        if !self.world.can_attack(self.id) {
            return sm::FAILURE;
        }
        // chooseWeapon fails (no weapon can target the victim, or it is outside every
        // weapon's target pitch): STATE_FAILURE.
        let Some(slot) = self.choose_attack_weapon(victim) else {
            return sm::FAILURE;
        };
        if !self.world.slot_fires(self.id, slot) {
            self.effects
                .boundaries
                .push("attack: selected weapon slot unsupported");
            return sm::FAILURE;
        }
        self.effects.reset_max_shots.push(slot);
        // m_originalVictimPos, and IGNORING_STEALTH for a ContinueAttackRange (the
        // world applies it only to such a weapon).
        self.ai.original_victim_pos = if self.ai.position_attack {
            Some(self.ai.goal_position)
        } else {
            self.world.object_position(victim)
        };
        self.effects.ignoring_stealth = Some(true);
        self.ai.locked_on_enter = self.world.weapon_lock(self.id).filter(|&s| s == slot);
        // A new AttackStateMachine: its approach is the initial one.
        self.ai.initial_approach = true;
        self.ai.initial_pursuit = true;
        self.ai.temporary_target = None;
        let context = VictimContext {
            world: self.world,
            id: self.id,
            victim,
            position: self.ai.position_attack.then_some(self.ai.goal_position),
            out_of_range: self.fixed_out_of_range(victim),
        };
        // Leaving a move state needs only the locomotor, so a victim or weapon that
        // is already gone still lets the chase end its move.
        let position = self.ai.position_attack.then_some(self.ai.goal_position);
        let target = match position {
            Some(p) => self.world.position_attack_target(self.id, p),
            None => self.world.attack_target(self.id, victim),
        }
        .unwrap_or_else(|| gone_target(self.id, victim));
        let from_ai =
            self.chase_source() == Some(CommandSource::Ai) && !self.world.ai_controlled(self.id);
        let held = self.world.held(self.id);
        let no_air_chase = self.no_air_chase(victim);
        let mut mobile = match (
            self.attack.is_mobile(),
            self.motion.as_deref_mut(),
            self.ctx.as_deref_mut(),
        ) {
            (true, Some(motion), Some(ctx)) => Some(attack::Mobile {
                motion,
                ctx,
                target,
                from_ai,
                no_air_chase,
                held,
            }),
            _ => None,
        };
        let firing = self.attack.snapshot().firing;
        let status = self.attack.begin(now, &context, mobile.as_mut());
        self.fire_entered(firing, victim);
        if status == sm::CONTINUE {
            self.ai.attacking = true;
            // AIAttackAimAtTargetState: linked turrets all take the target.
            for turret in self.turrets.iter_mut() {
                let target = turret.aims_for(slot).then_some(victim);
                let fire = turret.set_target(target, now, self.ai.next_mood_check, self.rng);
                self.effects.weapon_calls.push(fire);
                if fire.pre_fire && !self.ai.position_attack {
                    claim_team_target(self.world, self.effects, self.id, victim);
                }
            }
        }
        status
    }
    /// The attack machine entered its FIRE state (AIAttackFireWeaponState::onEnter:
    /// the team target, then `preFireCurrentWeapon`) or left it (`onExit` cancels a
    /// pre-attack still running).
    fn fire_entered(&mut self, was_firing: bool, victim: u32) {
        let firing = self.attack.snapshot().firing;
        if !was_firing && firing {
            if !self.ai.position_attack {
                claim_team_target(self.world, self.effects, self.id, victim);
            }
            self.effects.weapon_calls.push(turret::Fire {
                pre_fire: true,
                cancel_pre_attack: false,
            });
        } else if was_firing && !firing {
            self.effects.weapon_calls.push(turret::Fire {
                pre_fire: false,
                cancel_pre_attack: true,
            });
        }
    }
    /// `AIUpdateInterface::notifyVictimIsDead`: only JetAIUpdate's runway jets react.
    fn notify_victim_is_dead(&mut self) {
        if self.ai.jet.as_ref().is_some_and(|j| j.needs_runway) {
            self.effects.return_to_base_now = true;
        }
    }
    /// `AIAttackState::update`.
    fn attack_update(&mut self, exit: Option<&guard::Exit>) -> i32 {
        let now = self.world.now();
        if exit
            .is_some_and(|e| e.should_exit(now, self.attack_goal_position(), self.own_position()))
        {
            return sm::SUCCESS;
        }
        // "units which never auto-reload, like the Raptor".
        if self.world.out_of_ammo(self.id) {
            return sm::FAILURE;
        }
        let victim = self.ai.goal_object.unwrap_or(0);
        if !self.ai.position_attack
            && (!self.world.exists(victim) || self.world.effectively_dead(victim))
        {
            self.notify_victim_is_dead();
            return sm::SUCCESS; // "my, that was easy"
        }
        // "If obj is stealthed, can no longer approach."
        if !self.ai.position_attack && self.world.hidden_victim(victim) {
            return sm::FAILURE;
        }
        self.ai.current_victim = self.ai.goal_object;
        // The victim's team changed (a degarrisoned building): keep attacking only
        // an enemy (the de-garrison failsafe's NEUTRAL case is subsumed by this).
        if !self.ai.position_attack
            && self.world.player(victim) != self.ai.victim_player
            && !self.world.enemies(self.id, victim)
        {
            self.ai.goal_object = None;
            if team_target_object(self.world, self.effects, self.id) == Some(victim) {
                set_team_target_object(self.world, self.effects, self.id, None);
            }
            // "well, not "dead", but longer attackable"
            self.notify_victim_is_dead();
            return sm::FAILURE;
        }
        // chooseWeapon fails (no weapon can target the victim, or it is outside every
        // weapon's target pitch): STATE_FAILURE.
        let Some(slot) = self.choose_attack_weapon(victim) else {
            return sm::FAILURE;
        };
        if !self.world.slot_fires(self.id, slot) {
            self.effects
                .boundaries
                .push("attack: selected weapon slot unsupported");
            return sm::FAILURE;
        }
        // A locked entry weapon must stay current; a finite shot count must remain.
        if self.ai.locked_on_enter.is_some_and(|locked| locked != slot)
            || self.world.max_shots(self.id, slot) <= 0
        {
            return sm::FAILURE;
        }
        let context = VictimContext {
            world: self.world,
            id: self.id,
            victim,
            position: self.ai.position_attack.then_some(self.ai.goal_position),
            out_of_range: self.fixed_out_of_range(victim),
        };
        let mut mobile = mobile(
            self.attack.is_mobile(),
            self.world,
            self.id,
            victim,
            self.ai.position_attack.then_some(self.ai.goal_position),
            self.chase_source(),
            self.no_air_chase(victim),
            self.motion.as_deref_mut(),
            self.ctx.as_deref_mut(),
        );
        let firing = self.attack.snapshot().firing;
        let approaching = |a: &Attack| a.snapshot().machine.current == Some(attack::APPROACH);
        let chasing = |a: &Attack| a.snapshot().machine.current == Some(attack::CHASE);
        let was_approaching = approaching(self.attack);
        let was_chasing = chasing(self.attack);
        let (status, fired) = self.attack.step(now, &context, mobile.as_mut());
        self.fire_entered(firing, victim);
        // The pursuit's first pass lets a turret fire at other enemies on the way;
        // its exit ends that (the approach is only reached through it).
        if (was_chasing && !chasing(self.attack)) || approaching(self.attack) {
            if was_chasing && !chasing(self.attack) {
                self.ai.temporary_target = None;
            }
            self.ai.initial_pursuit = false;
        }
        if chasing(self.attack)
            && self.ai.initial_pursuit
            && self.turrets.iter().any(|t| t.controls(slot))
            && let Some(target) = self.next_mood_target(true, false)
        {
            self.ai.temporary_target = Some(target);
        }
        // Only the first approach lets a turret fire at other enemies on the way
        // (AIAttackApproachTargetState::update's temporary target).
        if was_approaching && !approaching(self.attack) {
            self.ai.initial_approach = false;
            self.ai.temporary_target = None;
        }
        if approaching(self.attack)
            && self.ai.initial_approach
            && self.turrets.iter().any(|t| t.controls(slot))
            && let Some(target) = self.next_mood_target(true, false)
        {
            self.ai.temporary_target = Some(target);
        }
        let temporary = self
            .ai
            .temporary_target
            .filter(|&t| self.world.exists(t) && !self.world.effectively_dead(t));
        self.ai.temporary_target = temporary;
        for turret in self.turrets.iter_mut() {
            let target = turret.aims_for(slot).then_some(temporary.unwrap_or(victim));
            let fire = turret.set_target(target, now, self.ai.next_mood_check, self.rng);
            self.effects.weapon_calls.push(fire);
            if fire.pre_fire && !self.ai.position_attack {
                claim_team_target(self.world, self.effects, self.id, victim);
            }
        }
        if fired {
            if self.ai.position_attack {
                self.effects.fired_position = Some(self.ai.goal_position);
            } else {
                self.effects.fired = Some(victim);
            }
        }
        // CONVERT_SLEEP_TO_CONTINUE
        if status > 0 { sm::CONTINUE } else { status }
    }
    fn choose_attack_weapon(&self, victim: u32) -> Option<usize> {
        if self.ai.position_attack {
            self.world.choose_position_weapon(self.id)
        } else {
            self.world.choose_weapon(
                self.id,
                victim,
                self.last_source.unwrap_or(CommandSource::Ai),
            )
        }
    }
    /// `AIAttackState::onExit`.
    fn attack_exit(&mut self) {
        // AIAttackState::onExit deletes the child machine and clears attack state.
        let now = self.world.now();
        let victim = self.ai.goal_object.unwrap_or(0);
        let context = VictimContext {
            world: self.world,
            id: self.id,
            victim,
            position: self.ai.position_attack.then_some(self.ai.goal_position),
            out_of_range: self.fixed_out_of_range(victim),
        };
        let mut mobile = mobile(
            self.attack.is_mobile(),
            self.world,
            self.id,
            victim,
            self.ai.position_attack.then_some(self.ai.goal_position),
            self.chase_source(),
            self.no_air_chase(victim),
            self.motion.as_deref_mut(),
            self.ctx.as_deref_mut(),
        );
        let firing = self.attack.snapshot().firing;
        self.attack.stop_with(now, &context, mobile.as_mut());
        self.fire_entered(firing, victim);
        for turret in self.turrets.iter_mut() {
            let fire = turret.set_target(None, now, self.ai.next_mood_check, self.rng);
            self.effects.weapon_calls.push(fire);
        }
        self.effects.clear_leech = true;
        self.effects.ignoring_stealth = Some(false);
        self.ai.attacking = false;
        self.ai.position_attack = false;
        self.ai.current_victim = None;
        self.ai.goal_object = None;
    }
    /// outOfWeaponRangeObject/Position for an attacker without movement: its view
    /// is always checked as a ground attacker's (KINDOF_IMMOBILE).
    fn fixed_out_of_range(&self, victim: u32) -> bool {
        if self.attack.is_mobile() {
            return false;
        }
        let position = self.ai.position_attack.then_some(self.ai.goal_position);
        let Some(t) = self.world.fixed_attack_target(self.id, victim, position) else {
            return false;
        };
        // A leech-range weapon has unlimited range and is locked onto its target.
        !t.leech
            && (!t.within_range
                || !t.query.is_contact()
                    && t.query.checks_view()
                    && self
                        .ctx
                        .as_deref()
                        .is_some_and(|c| c.finder.attack_view_blocked(&t.query, c.position)))
    }
    /// The machine goal object's position when it exists (`ExitConditions` input).
    fn own_position(&self) -> [f32; 3] {
        self.ctx.as_ref().map_or_else(
            || self.world.facts(self.id).map_or([0.0; 3], |f| f.position),
            |c| c.position,
        )
    }
    /// The command source the attack's approach and pursuit test: an allowed chase
    /// or a retaliation behaves as a player's attack.
    /// AIAttackApproachTargetState::onEnter: outside AI_GUARD_RETALIATE, a computer
    /// player's unit does not chase an airborne aircraft unless it is hunting.
    fn no_air_chase(&self, victim: u32) -> bool {
        !self.ai.guard.retaliate
            && self.world.ai_controlled(self.id)
            && self.outer != Some(AI_HUNT)
            && !self.ai.position_attack
            && self.world.airborne_aircraft(victim)
    }
    fn chase_source(&self) -> Option<CommandSource> {
        self.last_source
            .filter(|_| !self.ai.allowed_to_chase && !self.ai.guard.retaliate)
    }
    fn attack_goal_position(&self) -> Option<[f32; 3]> {
        let goal = self.ai.goal_object?;
        self.world.facts(goal).map(|f| f.position)
    }
    /// AIEnterState::onEnter.
    fn enter_container(&mut self) -> i32 {
        let Some(goal) = self.ai.goal_object else {
            return sm::FAILURE;
        };
        let source = self.last_source.unwrap_or(CommandSource::Ai);
        if !self.world.can_enter(self.id, goal, true, source) {
            return sm::FAILURE;
        }
        let Some(position) = self.world.facts(goal).map(|f| f.position) else {
            return sm::FAILURE;
        };
        // ignoreObstacle(goal), and setAllowInvalidPosition so a ground rider may
        // drive into a container parked on water or off the map.
        match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
            (Some(m), Some(c)) => {
                m.mover.ignored_obstacle = goal;
                m.set_allow_invalid_position(true);
                m.enter_move_with(&mut self.ai.enter, c, position, false)
            }
            _ => sm::FAILURE,
        }
    }
    /// AIEnterState::update.
    fn update_enter(&mut self) -> i32 {
        let Some(goal) = self.ai.goal_object else {
            return sm::FAILURE;
        };
        let Some(facts) = self.world.facts(goal) else {
            return sm::FAILURE;
        };
        self.ai.enter.goal = facts.position;
        let source = self.last_source.unwrap_or(CommandSource::Ai);
        if !self.world.can_enter(self.id, goal, true, source) {
            // An enemy container (say a building the enemy garrisoned first) is
            // attacked instead; the state continues until the attack replaces it.
            if self.world.enemies(self.id, goal)
                && self.world.can_attack_object_from(self.id, goal, source)
            {
                self.effects.enter_attack = Some((goal, source));
                return sm::CONTINUE;
            }
            return sm::FAILURE;
        }
        if self.world.held(self.id) {
            return sm::SUCCESS;
        }
        let code = match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
            (Some(m), Some(c)) => m.update_move_to(&mut self.ai.enter, c),
            _ => return sm::FAILURE,
        };
        if code == sm::SUCCESS
            && self.world.above_terrain(goal)
            && !self.world.above_terrain(self.id)
        {
            return sm::CONTINUE;
        }
        if code == sm::SUCCESS {
            // Close enough without a collision: force ourselves in.
            self.effects.force_contain = Some(goal);
        }
        code
    }
    /// AIExitState::update.
    fn update_exit(&mut self) -> i32 {
        // exitObjectViaDoor runs after the machine update. With no exit path,
        // finish here on the next update (AIExitState::update returns success).
        if !self.world.held(self.id) {
            return sm::SUCCESS;
        }
        let Some(goal) = self.ai.goal_object else {
            return sm::FAILURE;
        };
        match self.world.exit_door(self.id, goal) {
            None => sm::FAILURE,
            Some(ExitDoor::Busy) => sm::CONTINUE,
            Some(ExitDoor::Open) => {
                self.effects.exit_via_door = Some(goal);
                sm::CONTINUE
            }
            Some(ExitDoor::Ready(at, layer)) => {
                // reserveDoorForExit: validMovementTerrain on the container's layer for
                // the rider's locomotor.
                let free = match (self.motion.as_deref(), self.ctx.as_deref()) {
                    (Some(m), Some(c)) => {
                        c.finder
                            .valid_movement_terrain_on(layer, m.mover.surfaces, at)
                    }
                    _ => false,
                };
                if !free {
                    return sm::FAILURE;
                }
                // exitObjectViaDoor switches the rider to AI_FOLLOW_PATH.
                self.effects.exit_via_door = Some(goal);
                sm::CONTINUE
            }
        }
    }
    fn moving(&mut self) -> Option<(&mut Motion, &mut motion::Ctx<'c>)> {
        match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
            (Some(m), Some(c)) => Some((m, c)),
            _ => None,
        }
    }
}

impl<W: World> Bound<'_, '_, W> {
    /// AIMoveAwayFromRepulsorsState::onEnter: SET_PANIC, then a safe path away from
    /// the closest repulsor (PANICKING is presentation only).
    fn move_away_enter(&mut self) -> i32 {
        let Some(enemy) = self.world.closest_repulsor(self.id, self.ctx.as_deref()) else {
            return sm::FAILURE;
        };
        self.effects.locomotor_set = Some(crate::objects::LOCOMOTORSET_PANIC);
        self.effects.panicking = Some(true);
        let radius = self.world.repulsed_radius(self.id);
        match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
            (Some(m), Some(c)) => self.ai.move_away.enter(m, c, enemy, radius),
            _ => sm::FAILURE,
        }
    }
    /// AIWanderInPlaceState: a random cell offset of up to WanderAboutPointRadius
    /// (3 cells without a locomotor) around the origin.
    fn wander_in_place_goal(&mut self) -> [f32; 3] {
        let cell = crate::pathfinding::CELL_SIZE;
        let delta = self
            .world
            .wander_about_point_radius(self.id)
            .map_or(3, |r| (r / cell + 0.5).floor() as i32);
        let x = self.rng.int(-delta, delta) as f32 * cell;
        let y = self.rng.int(-delta, delta) as f32 * cell;
        let o = self.ai.wander_in_place.origin;
        [o[0] + x, o[1] + y, o[2]]
    }
    /// AIWanderInPlaceState::onEnter: SET_WANDER around the current position.
    fn wander_in_place_enter(&mut self) -> i32 {
        let Some(position) = self.ctx.as_deref().map(|c| c.position) else {
            return sm::FAILURE;
        };
        self.ai.wander_in_place.origin = position;
        self.effects.locomotor_set = Some(crate::objects::mob::LOCOMOTORSET_WANDER);
        let goal = self.wander_in_place_goal();
        self.ai.wander_in_place.timer = 0;
        self.ai.wander_in_place.wait_frames = 10 + (self.id & 7) as i32;
        let mut st = std::mem::take(&mut self.ai.wander_in_place.st);
        let ret = match self.moving() {
            Some((m, c)) => m.enter_move_with(&mut st, c, goal, true),
            None => sm::FAILURE,
        };
        self.ai.wander_in_place.st = st;
        ret
    }
    /// AIWanderInPlaceState::update: it never ends on its own; a repulsor in range
    /// (checked every 10-17 frames) fails it back to AI_MOVE_AWAY_FROM_REPULSORS.
    fn wander_in_place_update(&mut self) -> i32 {
        let mut st = std::mem::take(&mut self.ai.wander_in_place.st);
        let status = match self.moving() {
            Some((m, c)) => m.update_move_to(&mut st, c),
            None => {
                self.ai.wander_in_place.st = st;
                return sm::FAILURE;
            }
        };
        self.ai.wander_in_place.st = st;
        let w = &mut self.ai.wander_in_place;
        w.timer -= 1;
        if w.timer < 0 {
            w.timer = w.wait_frames;
            if self
                .world
                .closest_repulsor(self.id, self.ctx.as_deref())
                .is_some()
            {
                return sm::FAILURE;
            }
        }
        if status != sm::CONTINUE {
            let goal = self.wander_in_place_goal();
            let mut st = std::mem::take(&mut self.ai.wander_in_place.st);
            if let Some((m, c)) = self.moving() {
                m.enter_move_with(&mut st, c, goal, true);
            }
            self.ai.wander_in_place.st = st;
        }
        sm::CONTINUE
    }
    /// privateMoveToObject's goal object and its position, while it exists.
    fn move_goal_object(&self) -> Option<(u32, [f32; 3])> {
        let t = self.ai.goal_object.filter(|_| self.ai.move_to_object)?;
        Some((t, self.world.object_position(t)?))
    }
    /// AIFaceState's goal: the machine goal object's position, or its goal position.
    fn face_goal(&self) -> Option<[f32; 3]> {
        self.ai
            .goal_object
            .and_then(|t| self.world.object_position(t))
    }
    /// AIFaceState::update: done within REL_THRESH, else turn in place or steer at it.
    fn face_state_update(&mut self, state: u32) -> i32 {
        let goal = if state == AI_FACE_OBJECT {
            match self.face_goal() {
                Some(p) => p,
                None => return sm::FAILURE,
            }
        } else {
            self.ai.goal_position
        };
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref()) else {
            return sm::FAILURE;
        };
        let orientation = self.world.orientation(self.id);
        let rel = crate::objects::relative_angle(
            goal[0] - c.position[0],
            goal[1] - c.position[1],
            orientation,
        );
        if rel.abs() < 0.035 {
            return sm::SUCCESS;
        }
        if self.ai.face_turns_in_place {
            m.set_goal_orientation(orientation + rel);
        } else {
            m.set_goal_position_explicit(goal);
        }
        sm::CONTINUE
    }
}
impl<W: World> Bindings for Bound<'_, '_, W> {
    fn enter(&mut self, state: u32) -> i32 {
        // MOVE_TO_AND_LAND and the evacuation moves are AIMoveToStates.
        let state = if self.ai.chinook.is_some() && chinook::is_move_state(state) {
            AI_MOVE_TO
        } else {
            state
        };
        if self.ai.chinook.is_some() && chinook::is_flight_state(state) {
            return self.chinook_flight_enter(state);
        }
        if self.ai.chinook.is_some() && chinook::is_instant_state(state) {
            return self.chinook_instant_enter(state);
        }
        if self.ai.chinook.is_some() && chinook::is_drop_state(state) {
            return self.chinook_drop_enter(state);
        }
        let now = self.world.now();
        match state {
            AI_FACE_OBJECT | AI_FACE_POSITION => {
                // AIFaceState::onEnter.
                self.ai.face_turns_in_place = self.world.turns_in_place(self.id);
                if state == AI_FACE_OBJECT && self.face_goal().is_none() {
                    return sm::FAILURE;
                }
                sm::CONTINUE
            }
            AI_RAPPEL_INTO => self.rappel_enter(),
            AI_MOVE_AWAY_FROM_REPULSORS => self.move_away_enter(),
            AI_WANDER_IN_PLACE => self.wander_in_place_enter(),
            AI_WANDER => self.wander_enter(false),
            AI_PANIC => self.wander_enter(true),
            AI_MOVE_OUT_OF_THE_WAY => match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
                // AIMoveOutOfTheWayState::onEnter: the existing path is required.
                (Some(m), Some(c)) => match m.take_path() {
                    Some(path) => m.enter_out_of_the_way(&mut self.ai.out_of_way, c, path),
                    None => sm::FAILURE,
                },
                _ => sm::FAILURE,
            },
            AI_IDLE => {
                // AIIdleState::onEnter: resetNextMoodCheckTime, then a random offset.
                self.ai.next_mood_check = now.wrapping_add(self.ai.force_idle_frames);
                self.ai.randomly_offset_mood = true;
                self.ai.idle_inited = true;
                self.ai.idle_sleep_offset = self.rng.int(0, IDLE_COUNTDOWN_DELAY as i32) as u16;
                sm::CONTINUE
            }
            AI_MOVE_TO => {
                // AIMoveToState::onEnter: a goal object is the goal; when it is the
                // ignored obstacle the destination is not adjusted (to get really close).
                let object = self.move_goal_object();
                let goal = object.map_or(self.ai.goal_position, |(_, p)| p);
                self.ai.move_to.goal = goal;
                if let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
                    let adjusts = object.is_none_or(|(t, _)| m.mover.ignored_obstacle != t);
                    return m.enter_move_with(&mut self.ai.move_to, c, goal, adjusts);
                }
                // An empty locomotor set (Locomotor = SET_NORMAL None): computePath
                // fails. Without movement services the unit holds position.
                if self.ctx.is_some() {
                    return sm::FAILURE;
                }
                self.effects
                    .boundaries
                    .push("move: locomotor/pathfinder not ported");
                sm::CONTINUE
            }
            AI_ATTACK_MOVE_TO => {
                self.nested_run(|m, b| {
                    m.clear(b);
                    m.set(AI_IDLE, now, b).unwrap();
                });
                self.ai.attack_move.command_src = self.last_source;
                self.ai.attack_move.retry = ATTACK_RETRY_COUNT;
                self.ai.attack_move.frame_to_sleep = 0;
                self.ai.attack_move.used = true;
                let goal = self.ai.goal_position;
                let mut st = std::mem::take(&mut self.ai.attack_move.st);
                let result = match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
                    (Some(m), Some(c)) => m.enter_move_to(&mut st, c, goal),
                    (None, Some(_)) => sm::FAILURE,
                    _ => {
                        self.effects
                            .boundaries
                            .push("move: locomotor/pathfinder not ported");
                        sm::CONTINUE
                    }
                };
                self.ai.attack_move.st = st;
                result
            }
            AI_FOLLOW_PATH | AI_FOLLOW_EXITPRODUCTION_PATH => {
                let exit = state == AI_FOLLOW_EXITPRODUCTION_PATH;
                match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
                    (Some(m), Some(c)) => {
                        // privateFollowPath: ignoreObstacle precedes setState.
                        m.mover.ignored_obstacle = self.ai.goal_ignore;
                        self.ai.follow.enter(m, c, &self.ai.goal_path, exit)
                    }
                    _ => sm::FAILURE,
                }
            }
            AI_MOVE_AND_TIGHTEN => match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
                (Some(m), Some(c)) => self.ai.tighten.enter(m, c, self.ai.goal_position),
                _ => sm::FAILURE,
            },
            AI_MOVE_AND_EVACUATE | AI_MOVE_AND_EVACUATE_AND_EXIT | AI_MOVE_AND_DELETE => {
                self.evacuate_move_enter(state)
            }
            AI_DOCK => dock::enter(self),
            AI_ENTER => self.enter_container(),
            jet::TAXI_FROM_HANGAR => self.jet_taxi_enter(false),
            jet::TAXI_TO_TAKEOFF => self.jet_taxi_enter(true),
            // HeliAIStateMachine: both clearances are SuccessStates.
            jet::TAKING_OFF_AWAIT_CLEARANCE | jet::LANDING_AWAIT_CLEARANCE
                if self.heli_machine() =>
            {
                sm::SUCCESS
            }
            jet::TAKING_OFF_AWAIT_CLEARANCE => self.jet_await_runway_enter(),
            jet::PAUSE_BEFORE_TAKEOFF => self.jet_pause_enter(),
            jet::TAKING_OFF if self.heli_machine() => self.heli_takeoff_or_landing_enter(false),
            jet::TAKING_OFF => self.jet_takeoff_enter(),
            jet::RETURNING_FOR_LANDING => self.jet_return_enter(),
            jet::LANDING_AWAIT_CLEARANCE => self.jet_await_landing_enter(),
            jet::LANDING if self.heli_machine() => self.heli_takeoff_or_landing_enter(true),
            jet::LANDING => self.jet_landing_enter(),
            jet::TAXI_FROM_LANDING => self.jet_taxi_to_parking_enter(),
            jet::ORIENT_FOR_PARKING_PLACE => self.jet_orient_enter(),
            jet::RELOAD_AMMO => self.jet_reload_enter(),
            jet::RETURN_TO_DEAD_AIRFIELD => self.jet_dead_airfield_return_enter(),
            jet::CIRCLING_DEAD_AIRFIELD => self.jet_circling_enter(),
            AI_EXIT => {
                // AIExitState::onEnter: its active goal registers a WANTS_TO_EXIT request.
                if self.ai.goal_object.is_some() {
                    sm::CONTINUE
                } else {
                    sm::FAILURE
                }
            }
            AI_ATTACK_OBJECT | AI_FORCE_ATTACK_OBJECT | AI_ATTACK_POSITION => {
                self.attack_enter(None, false)
            }
            AI_FOLLOW_WAYPOINT_PATH_AS_TEAM => self.waypoint_enter(waypoint::FOLLOW),
            AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS => self.waypoint_enter(waypoint::FOLLOW_ALONE),
            AI_FOLLOW_WAYPOINT_PATH_AS_TEAM_EXACT => self.exact_enter(true),
            AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS_EXACT => self.exact_enter(false),
            AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_TEAM => self.attack_follow_enter(waypoint::ATTACK),
            AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS => {
                self.attack_follow_enter(waypoint::ATTACK_ALONE)
            }
            AI_HUNT | AI_ATTACK_AREA => self.hunt_enter(),
            AI_ATTACK_SQUAD => self.attack_squad_enter(),
            AI_GUARD => self.guard_enter(),
            AI_GUARD_RETALIATE => self.retaliate_enter(),
            AI_GUARD_TUNNEL_NETWORK => self.tunnel_guard_enter(),
            guard::INNER..=guard::AGGRESSOR => self.guard_state_enter(state),
            _ => sm::CONTINUE,
        }
    }
    fn update(&mut self, state: u32) -> i32 {
        // MOVE_TO_AND_LAND and the evacuation moves are AIMoveToStates.
        let state = if self.ai.chinook.is_some() && chinook::is_move_state(state) {
            AI_MOVE_TO
        } else {
            state
        };
        if self.ai.chinook.is_some() && chinook::is_flight_state(state) {
            return self.chinook_flight_update();
        }
        if self.ai.chinook.is_some() && chinook::is_instant_state(state) {
            return sm::SUCCESS;
        }
        if self.ai.chinook.is_some() && chinook::is_drop_state(state) {
            return self.chinook_drop_update(state);
        }
        let now = self.world.now();
        match state {
            AI_FACE_OBJECT | AI_FACE_POSITION => self.face_state_update(state),
            AI_RAPPEL_INTO => self.rappel_update(),
            AI_MOVE_OUT_OF_THE_WAY => {
                if self.world.effectively_dead(self.id) {
                    return sm::SUCCESS;
                }
                match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
                    (Some(m), Some(c)) => m.update_out_of_the_way(&mut self.ai.out_of_way, c),
                    _ => sm::FAILURE,
                }
            }
            AI_IDLE => {
                // doInitIdleState: ground movers settle onto their goal cell.
                if self.ai.idle_inited {
                    self.ai.idle_inited = false;
                    if let Some((m, c)) = self.moving() {
                        m.settle_idle(c);
                    }
                    self.ai.current_victim = None;
                }
                let mut time_to_sleep = IDLE_COUNTDOWN_DELAY + u32::from(self.ai.idle_sleep_offset);
                let old_offset = self.ai.idle_sleep_offset;
                self.ai.idle_sleep_offset = 0;
                // AIIdleState::DO_NOT_LOOK_FOR_TARGETS (the attack-move machine's idle).
                if matches!(self.nest, Nest::AttackMove | Nest::Hunt) {
                    return time_to_sleep as i32;
                }
                // Repulsor logic: a repulsible idle object runs from the closest one.
                if self.nest == Nest::None
                    && self
                        .world
                        .closest_repulsor(self.id, self.ctx.as_deref())
                        .is_some()
                {
                    self.effects.repulsed = true;
                    return sm::CONTINUE;
                }
                // getNextMoodTarget(true, true): gates precede the timer/random draw.
                if let Some(target) = self.next_mood_target(true, true) {
                    self.effects.mood_target = Some(target);
                    return sm::CONTINUE;
                }
                if self.ai.next_mood_check > now {
                    let mood_sleep = self.ai.next_mood_check - now;
                    if mood_sleep < time_to_sleep {
                        time_to_sleep = mood_sleep;
                        self.ai.idle_sleep_offset = old_offset;
                    }
                }
                time_to_sleep as i32
            }
            AI_FOLLOW_PATH | AI_FOLLOW_EXITPRODUCTION_PATH => {
                match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
                    (Some(m), Some(c)) => {
                        self.ai
                            .follow
                            .update(m, c, &self.ai.goal_path, &mut self.ai.goal_position)
                    }
                    _ => sm::FAILURE,
                }
            }
            AI_MOVE_AND_TIGHTEN => match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
                (Some(m), Some(c)) => self.ai.tighten.update(m, c),
                _ => sm::FAILURE,
            },
            AI_MOVE_AND_EVACUATE | AI_MOVE_AND_EVACUATE_AND_EXIT | AI_MOVE_AND_DELETE => {
                self.evacuate_move_update(state)
            }
            AI_MOVE_AWAY_FROM_REPULSORS => {
                match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
                    (Some(m), Some(c)) => self.ai.move_away.update(m, c),
                    _ => sm::FAILURE,
                }
            }
            AI_WANDER_IN_PLACE => self.wander_in_place_update(),
            AI_WANDER => self.wander_update(false),
            AI_PANIC => self.wander_update(true),
            AI_MOVE_TO => {
                // MM_Action_Move: an alert or aggressive AI unit's move becomes an
                // attack move (MAA_Action_To_AttackMove).
                if self.nest == Nest::None
                    && matches!(self.ai.attitude, AI_ALERT | AI_AGGRESSIVE)
                    && self.world.mood_adjusts(self.id)
                {
                    // The state's own m_goalPosition, kept from onEnter: a later
                    // command's internalClear does not move it (a temporary move
                    // outlives the machine's goal).
                    self.effects.attack_move = Some(self.ai.move_to.goal);
                    // The main state's update ends here (the command replaces it). A
                    // temporary move keeps moving and ends on arrival, as its update
                    // goes on after aiAttackMoveToPosition.
                    if self.ai.temporary.is_none_or(|(s, _)| s != AI_MOVE_TO) {
                        return sm::CONTINUE;
                    }
                }
                // AIMoveToState::update: follow a goal object that may have moved.
                if let Some((_, p)) = self.move_goal_object() {
                    self.ai.move_to.goal = p;
                }
                match (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
                    (Some(m), Some(c)) => m.update_move_to(&mut self.ai.move_to, c),
                    _ => sm::CONTINUE,
                }
            }
            AI_ATTACK_MOVE_TO => self.update_attack_move(),
            // AIDeadState::update: no locomotor goal, stays effectively dead.
            AI_DEAD => {
                if let Some(m) = self.motion.as_deref_mut() {
                    m.set_goal_none();
                }
                sm::CONTINUE
            }
            AI_DOCK => dock::update(self),
            AI_ENTER => self.update_enter(),
            AI_EXIT => self.update_exit(),
            s @ (jet::TAXI_FROM_HANGAR | jet::TAXI_TO_TAKEOFF | jet::TAXI_FROM_LANDING) => {
                self.jet_taxi_update(s != jet::TAXI_TO_TAKEOFF)
            }
            jet::RETURNING_FOR_LANDING | jet::RETURN_TO_DEAD_AIRFIELD => self.jet_return_update(),
            jet::CIRCLING_DEAD_AIRFIELD => self.jet_circling_update(),
            jet::LANDING_AWAIT_CLEARANCE => self.jet_await_landing_update(),
            jet::LANDING | jet::TAKING_OFF if self.heli_machine() => {
                self.heli_takeoff_or_landing_update()
            }
            jet::LANDING => self.jet_landing_update(),
            jet::TAKING_OFF_AWAIT_CLEARANCE => self.jet_await_runway_update(),
            jet::PAUSE_BEFORE_TAKEOFF => self.jet_pause_update(),
            jet::TAKING_OFF => self.jet_takeoff_update(),
            jet::ORIENT_FOR_PARKING_PLACE => self.jet_orient_update(),
            jet::RELOAD_AMMO => self.jet_reload_update(),
            AI_ATTACK_OBJECT | AI_FORCE_ATTACK_OBJECT | AI_ATTACK_POSITION => {
                self.attack_update(None)
            }
            AI_FOLLOW_WAYPOINT_PATH_AS_TEAM => self.waypoint_update(waypoint::FOLLOW),
            AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS => self.waypoint_update(waypoint::FOLLOW_ALONE),
            AI_FOLLOW_WAYPOINT_PATH_AS_TEAM_EXACT => self.exact_update(true),
            AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS_EXACT => self.exact_update(false),
            AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_TEAM => self.attack_follow_update(waypoint::ATTACK),
            AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS => {
                self.attack_follow_update(waypoint::ATTACK_ALONE)
            }
            AI_HUNT => self.hunt_update(),
            AI_ATTACK_SQUAD => self.attack_squad_update(),
            AI_ATTACK_AREA => self.attack_area_update(),
            AI_GUARD | AI_GUARD_RETALIATE | AI_GUARD_TUNNEL_NETWORK => self.guard_update(),
            guard::INNER..=guard::AGGRESSOR => self.guard_state_update(state),
            _ => sm::CONTINUE,
        }
    }
    fn exit(&mut self, state: u32) {
        // MOVE_TO_AND_LAND and the evacuation moves are AIMoveToStates.
        let state = if self.ai.chinook.is_some() && chinook::is_move_state(state) {
            AI_MOVE_TO
        } else {
            state
        };
        if self.ai.chinook.is_some() && chinook::is_flight_state(state) {
            self.chinook_flight_exit(state);
            return;
        }
        if self.ai.chinook.is_some() && chinook::is_instant_state(state) {
            return;
        }
        if self.ai.chinook.is_some() && chinook::is_drop_state(state) {
            self.chinook_drop_exit(state);
            return;
        }
        if matches!(
            state,
            AI_MOVE_AND_EVACUATE | AI_MOVE_AND_EVACUATE_AND_EXIT | AI_MOVE_AND_DELETE
        ) {
            // onExit: unlock, and (before a following AIMoveAndDeleteState) the goal
            // becomes the evacuation's starting point.
            self.ai.state_lock = false;
            if state != AI_MOVE_AND_DELETE {
                self.ai.goal_position = self.ai.evacuate_move.origin;
            }
        }
        if state == AI_RAPPEL_INTO {
            self.effects.rappelling = Some(false);
            if let Some(m) = self.motion.as_deref_mut() {
                m.set_desired_speed(motion::FAST_AS_POSSIBLE);
            }
        }
        if state == AI_MOVE_OUT_OF_THE_WAY {
            if let Some(m) = self.motion.as_deref_mut() {
                m.exit_out_of_the_way(&mut self.ai.out_of_way);
            }
            self.ai.move_out_of_way = [0; 2]; // clearMoveOutOfWay
        }
        match state {
            jet::TAXI_FROM_HANGAR | jet::TAXI_TO_TAKEOFF | jet::TAXI_FROM_LANDING => {
                self.jet_taxi_exit()
            }
            jet::LANDING_AWAIT_CLEARANCE | jet::TAKING_OFF_AWAIT_CLEARANCE
                if self.heli_machine() => {}
            jet::LANDING if self.heli_machine() => self.heli_takeoff_or_landing_exit(true),
            jet::TAKING_OFF if self.heli_machine() => self.heli_takeoff_or_landing_exit(false),
            jet::LANDING_AWAIT_CLEARANCE => self.jet_await_runway_exit(),
            jet::LANDING => self.jet_landing_exit(),
            jet::TAKING_OFF_AWAIT_CLEARANCE => self.jet_await_runway_exit(),
            jet::PAUSE_BEFORE_TAKEOFF => self.jet_pause_exit(),
            jet::TAKING_OFF => self.jet_takeoff_exit(),
            jet::ORIENT_FOR_PARKING_PLACE => self.jet_orient_exit(),
            jet::RELOAD_AMMO => self.jet_reload_exit(),
            _ => {}
        }
        if state == AI_ATTACK_MOVE_TO {
            let now = self.world.now();
            self.nested_run(|m, b| m.set(AI_IDLE, now, b).unwrap());
            let mut st = std::mem::take(&mut self.ai.attack_move.st);
            if let Some(m) = self.motion.as_deref_mut() {
                st.on_exit(m);
            }
            self.ai.attack_move.st = st;
        }
        if state == AI_DOCK {
            dock::exit(self);
        }
        if state == AI_WANDER || state == AI_PANIC {
            self.wander_exit(state == AI_PANIC);
        }
        if state == AI_MOVE_AWAY_FROM_REPULSORS || state == AI_PANIC {
            self.effects.panicking = Some(false);
        }
        if state == AI_ENTER
            && let Some(m) = self.motion.as_deref_mut()
        {
            // AIEnterState::onExit: AIInternalMoveToState::onExit, ignoreObstacle(NULL),
            // setAllowInvalidPosition(false).
            self.ai.enter.on_exit(m);
            m.mover.ignored_obstacle = 0;
            m.set_allow_invalid_position(false);
        }
        if state == AI_MOVE_TO
            && let Some(m) = self.motion.as_deref_mut()
        {
            self.ai.move_to.on_exit(m);
        }
        if let Some(m) = self.motion.as_deref_mut() {
            if state == AI_FOLLOW_PATH || state == AI_FOLLOW_EXITPRODUCTION_PATH {
                self.ai.follow.exit(m);
            }
            if state == AI_MOVE_AND_TIGHTEN {
                self.ai.tighten.exit(m);
            }
            if matches!(
                state,
                AI_MOVE_AND_EVACUATE | AI_MOVE_AND_EVACUATE_AND_EXIT | AI_MOVE_AND_DELETE
            ) {
                self.ai.evacuate_move.st.on_exit(m);
            }
            if state == AI_MOVE_AWAY_FROM_REPULSORS {
                self.ai.move_away.exit(m);
            }
            if state == AI_WANDER_IN_PLACE {
                self.ai.wander_in_place.st.on_exit(m);
            }
        }
        if matches!(
            state,
            AI_ATTACK_OBJECT | AI_FORCE_ATTACK_OBJECT | AI_ATTACK_POSITION
        ) {
            self.attack_exit();
        }
        if matches!(
            state,
            AI_GUARD | AI_GUARD_RETALIATE | AI_GUARD_TUNNEL_NETWORK
        ) {
            self.guard_exit();
        }
        match state {
            AI_FOLLOW_WAYPOINT_PATH_AS_TEAM => self.waypoint_exit(waypoint::FOLLOW),
            AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS => self.waypoint_exit(waypoint::FOLLOW_ALONE),
            AI_FOLLOW_WAYPOINT_PATH_AS_TEAM_EXACT => self.exact_exit(true),
            AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS_EXACT => self.exact_exit(false),
            AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_TEAM => self.attack_follow_exit(waypoint::ATTACK),
            AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS => {
                self.attack_follow_exit(waypoint::ATTACK_ALONE)
            }
            AI_HUNT => {
                self.hunt_exit();
                // AIHuntState::onExit: "release any temporary locks."
                self.effects.release_temporary_lock = true;
            }
            AI_ATTACK_AREA | AI_ATTACK_SQUAD => self.hunt_exit(),
            _ => {}
        }
        if (guard::INNER..=guard::AGGRESSOR).contains(&state) {
            self.guard_state_exit(state);
        }
    }
    fn condition(&mut self, _: u32, condition: u32) -> bool {
        self.nest == Nest::Guard && self.guard_condition(condition)
    }
}

impl Ai {
    /// `AIGuardMachine::getStdGuardRange`: getAdjustedVisionRangeForObject with
    /// OWNERTYPE | MOOD | GUARDINNER (InGameUI's GUARD_AREA radius cursor).
    pub fn std_guard_range(&self, ai_controlled: bool, sight_scalar: f32) -> f32 {
        let Some(m) = self.s.mood else { return 0.0 };
        if !ai_controlled {
            return sight_scalar * m.guard.inner_range;
        }
        let range = sight_scalar * m.guard.ai_inner_range;
        match self.s.attitude {
            AI_SLEEP => 0.0,
            AI_ALERT => range * m.alert,
            AI_AGGRESSIVE => range * m.aggressive,
            _ => range,
        }
    }
    pub fn new(force_idle_frames: u32) -> Self {
        // Every state transitions to AI_IDLE on success or failure.
        let state = |id| Definition {
            id,
            success: AI_IDLE,
            failure: AI_IDLE,
            transitions: vec![],
        };
        Self {
            machine: Machine::new(vec![
                state(AI_IDLE),
                state(AI_MOVE_TO),
                state(AI_FOLLOW_PATH),
                state(AI_FOLLOW_EXITPRODUCTION_PATH),
                state(AI_MOVE_AND_TIGHTEN),
                state(AI_ATTACK_MOVE_TO),
                state(AI_GUARD),
                state(AI_FOLLOW_WAYPOINT_PATH_AS_TEAM),
                state(AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_TEAM),
                state(AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS),
                state(AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS),
                state(AI_FOLLOW_WAYPOINT_PATH_AS_TEAM_EXACT),
                state(AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS_EXACT),
                state(AI_HUNT),
                state(AI_ATTACK_SQUAD),
                state(AI_ATTACK_AREA),
                state(AI_ATTACK_OBJECT),
                state(AI_FORCE_ATTACK_OBJECT),
                state(AI_ATTACK_POSITION),
                state(AI_DEAD),
                state(AI_DOCK),
                state(AI_ENTER),
                state(AI_EXIT),
                state(AI_RAPPEL_INTO),
                state(AI_FACE_OBJECT),
                state(AI_FACE_POSITION),
                state(AI_BUSY),
                state(AI_GUARD_RETALIATE),
                state(AI_GUARD_TUNNEL_NETWORK),
                state(AI_MOVE_AND_EVACUATE),
                Definition {
                    id: AI_MOVE_AND_EVACUATE_AND_EXIT,
                    success: AI_MOVE_AND_DELETE,
                    failure: AI_MOVE_AND_DELETE,
                    transitions: vec![],
                },
                state(AI_MOVE_AND_DELETE),
                Definition {
                    id: AI_WANDER,
                    success: AI_IDLE,
                    failure: AI_MOVE_AWAY_FROM_REPULSORS,
                    transitions: vec![],
                },
                Definition {
                    id: AI_PANIC,
                    success: AI_IDLE,
                    failure: AI_MOVE_AWAY_FROM_REPULSORS,
                    transitions: vec![],
                },
                Definition {
                    id: AI_MOVE_AWAY_FROM_REPULSORS,
                    success: AI_WANDER_IN_PLACE,
                    failure: AI_WANDER_IN_PLACE,
                    transitions: vec![],
                },
                Definition {
                    id: AI_WANDER_IN_PLACE,
                    success: AI_MOVE_AWAY_FROM_REPULSORS,
                    failure: AI_MOVE_AWAY_FROM_REPULSORS,
                    transitions: vec![],
                },
            ])
            .unwrap(),
            s: AiState {
                goal_object: None,
                face_turns_in_place: false,
                move_to_object: false,
                goal_position: [0.0; 3],
                current_victim: None,
                idle_inited: false,
                idle_sleep_offset: 0,
                next_mood_check: 0,
                attitude: AI_NORMAL,
                randomly_offset_mood: false,
                mood: None,
                allowed_to_chase: false,
                attacking: false,
                position_attack: false,
                victim_player: None,
                original_victim_pos: None,
                locked_on_enter: None,
                initial_approach: false,
                initial_pursuit: false,
                temporary_target: None,
                force_idle_frames,
                move_to: motion::MoveState::default(),
                goal_path: vec![],
                goal_ignore: 0,
                follow: motion::Follow::default(),
                tighten: motion::Tighten::default(),
                group_used: false,
                dock: None,
                truck: None,
                guard: guard::Guard::new(),
                enter: motion::MoveState::default(),
                jet: None,
                chinook: None,
                rappel: Default::default(),
                goal_waypoint: None,
                waypoints: Default::default(),
                alone: Default::default(),
                exact: Default::default(),
                exact_last: [None; 2],
                completed_waypoint: None,
                squad: vec![],
                hunt: Default::default(),
                temporary: None,
                out_of_way: motion::MoveState::default(),
                move_away: Default::default(),
                evacuate_move: Default::default(),
                state_lock: false,
                wander_in_place: Default::default(),
                wander: Default::default(),
                panic: Default::default(),
                move_out_of_way: [0; 2],
                attack_move: AttackMove {
                    machine: Some(
                        Machine::new(vec![state(AI_IDLE), state(AI_ATTACK_OBJECT)]).unwrap(),
                    ),
                    goal: None,
                    st: motion::MoveState::default(),
                    frame_to_sleep: 0,
                    retry: 0,
                    command_src: None,
                    used: false,
                },
            },
            attack: Attack::default(),
            last_source: None,
            dead: false,
            locked: false,
            motion: None,
            supply: None,
            turrets: vec![],
            railed: false,
            deck: false,
            hack_machine: false,
        }
    }
    pub fn set_chinook(&mut self, data: chinook::Data) {
        let mut definitions = self.machine.definitions().to_vec();
        definitions.extend(chinook::definitions());
        self.machine = Machine::new(definitions).unwrap();
        self.s.chinook = Some(chinook::Chinook::new(data));
    }
    pub fn chinook_dropping(&self) -> bool {
        self.s
            .chinook
            .as_ref()
            .is_some_and(|c| c.flight == chinook::Flight::Dropping)
    }
    pub fn is_chinook(&self) -> bool {
        self.s.chinook.is_some()
    }
    /// The combat drop's ropes (ChinookCombatDropState's `m_ropes`) with the module
    /// data that styles them.
    pub fn chinook_ropes(&self) -> Option<(&chinook::Data, Vec<chinook::RopeView>)> {
        let c = self.s.chinook.as_ref()?;
        Some((&c.data, c.rope_views()))
    }
    /// CHINOOK_LANDING, CHINOOK_TAKING_OFF or CHINOOK_LANDED: when the client blows
    /// RotorWashParticleSystem under it.
    pub fn chinook_near_ground(&self) -> bool {
        self.s.chinook.as_ref().is_some_and(|c| {
            matches!(
                c.flight,
                chinook::Flight::Landing | chinook::Flight::TakingOff | chinook::Flight::Landed
            )
        })
    }
    pub fn chinook_landed(&self) -> bool {
        self.s
            .chinook
            .as_ref()
            .is_some_and(|c| c.flight == chinook::Flight::Landed)
    }
    /// A JetAIUpdate: JetAIStateMachine or HeliAIStateMachine states.
    pub fn set_jet(&mut self, data: &crate::objects::JetData, helipad: bool) {
        let mut definitions = self.machine.definitions().to_vec();
        definitions.extend(jet::definitions(data.needs_runway));
        self.machine = Machine::new(definitions).unwrap();
        self.s.jet = Some(jet::Jet {
            needs_runway: data.needs_runway,
            helipad,
            parking_offset: data.parking_offset,
            takeoff_pause: data.takeoff_pause,
            keeps_parking_space: data.keeps_parking_space,
            ..Default::default()
        });
    }
    /// JetAIUpdate::aiDoCommand for a parked jet: clear, then await takeoff clearance.
    pub fn jet_take_off<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
    ) -> bool {
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            CommandSource::Ai,
            jet::TAKING_OFF_AWAIT_CLEARANCE,
            |_| {},
        );
        true
    }
    /// `getStateMachine()->setState(RETURNING_FOR_LANDING)`.
    pub fn jet_return_for_landing<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
    ) -> bool {
        self.jet_return_for_landing_from(world, id, rng, effects, ctx, CommandSource::Ai)
    }
    /// doLandingCommand's `setLastCommandSource(cmdSource)` and RETURNING_FOR_LANDING.
    pub fn jet_return_for_landing_from<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        source: CommandSource,
    ) -> bool {
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            source,
            jet::RETURNING_FOR_LANDING,
            |_| {},
        );
        true
    }
    /// doLandingCommand's `m_landingPosForHelipadStuff`.
    pub fn set_jet_landing_pos(&mut self, position: [f32; 3]) {
        if let Some(j) = &mut self.s.jet {
            j.landing_pos = position;
        }
    }
    /// `AIUpdateInterface::transferAttack`: the victim, the machine's goal object and
    /// each turret's target move from `from` to `to` (`target` is `to` if it exists).
    pub fn transfer_attack(
        &mut self,
        from: u32,
        to: u32,
        target: Option<u32>,
        now: u32,
        rng: &mut Random,
    ) -> Vec<crate::turret::Fire> {
        if self.s.current_victim == Some(from) {
            self.s.current_victim = Some(to);
        }
        if self.s.goal_object == Some(from) {
            self.s.goal_object = target;
        }
        let mut calls = vec![];
        for turret in &mut self.turrets {
            if turret.snapshot().target == Some(from) {
                calls.push(turret.set_target(target, now, self.s.next_mood_check, rng));
            }
        }
        calls
    }
    /// AIAttackState's `getOriginalVictimPos`.
    pub fn original_victim_pos(&self) -> Option<[f32; 3]> {
        self.s.original_victim_pos
    }
    /// `getCurrentVictim`.
    pub fn current_victim(&self) -> Option<u32> {
        self.s.current_victim
    }
    /// TAKEOFF_IN_PROGRESS or LANDING_IN_PROGRESS.
    pub fn jet_takeoff_or_landing(&self) -> bool {
        self.s.jet.as_ref().is_some_and(|j| j.takeoff || j.landing)
    }
    /// JetAIUpdate::privateFollowPath(exitProduction) at a hangar: taxi to the space.
    #[allow(clippy::too_many_arguments)]
    pub fn jet_taxi_from_hangar<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        producer: u32,
        _goal: [f32; 3],
    ) -> bool {
        if !self.allowed(world, id, false, CommandSource::Ai) {
            return false;
        }
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            CommandSource::Ai,
            jet::TAXI_FROM_HANGAR,
            |s| {
                s.goal_ignore = producer;
            },
        );
        true
    }
    pub fn set_mood(&mut self, mood: Option<Mood>) {
        self.s.mood = mood;
    }
    pub fn mood_mut(&mut self) -> Option<&mut Mood> {
        self.s.mood.as_mut()
    }
    /// AIGroup::groupIdle for a player-stopped CAN_STEALTH unit that is neither
    /// stealthed nor detected: one that may not acquire while stealthed delays its
    /// next mood check until it can stealth again (`stealth_delay`), skewed by up to
    /// a second.
    pub fn delay_mood_for_stealth(&mut self, now: u32, stealth_delay: u32, rng: &mut Random) {
        if self.s.mood.is_some_and(|m| m.auto_acquire && !m.stealthed) {
            let skew = rng.int(0, 30) as u32;
            self.s.next_mood_check = now.wrapping_add(stealth_delay).wrapping_add(skew);
        }
    }
    /// setAttitude (a team's initial attitude when the object joins it).
    pub fn set_attitude(&mut self, attitude: i8) {
        self.s.attitude = attitude;
    }
    pub fn attitude(&self) -> i8 {
        self.s.attitude
    }
    /// `setAllowedToChase`.
    pub fn set_allowed_to_chase(&mut self, allowed: bool) {
        self.s.allowed_to_chase = allowed;
    }
    /// `getGoalObject`.
    pub fn goal_object(&self) -> Option<u32> {
        self.s.goal_object
    }
    /// `getLastCommandSource`.
    pub fn last_source(&self) -> Option<CommandSource> {
        self.last_source
    }
    /// AIUpdateInterface::isIdle for the plain AIUpdate; a stateless machine is idle.
    pub fn is_idle(&self) -> bool {
        !self.hack_machine && self.in_idle_state()
    }
    /// The machine itself idles (the hack machine's "parent" isIdle).
    pub fn in_idle_state(&self) -> bool {
        self.state().is_none_or(|s| s == AI_IDLE)
            && self.s.chinook.as_ref().is_none_or(|c| c.pending.is_none())
    }
    /// The world's HackInternet machine runs (or stopped).
    pub fn set_hack_machine(&mut self, running: bool) {
        self.hack_machine = running;
    }
    /// `wakeUpAndAttemptToTarget`: an idle AI checks its mood now, at a random offset.
    pub fn wake_up_and_attempt_to_target(&mut self, now: u32) {
        if self.is_idle() {
            self.s.next_mood_check = now;
            self.s.randomly_offset_mood = true;
        }
    }
    /// AIUpdateInterface::isBusy: the current state (not a temporary one) is AI_BUSY.
    pub fn is_busy(&self) -> bool {
        self.state() == Some(AI_BUSY)
    }
    /// AIUpdateInterface::isMoving: not idle, with a locomotor goal or moving.
    pub fn is_moving(&self) -> bool {
        !self.is_idle()
            && self
                .motion
                .as_ref()
                .is_some_and(|m| m.goal_type() != motion::GoalType::None || m.is_moving())
    }
    /// `isMoving() || isWaitingForPath()`, the "effectively moving" test of waypoint
    /// orders and their voice.
    pub fn effectively_moving(&self) -> bool {
        self.is_moving()
            || self
                .motion
                .as_ref()
                .is_some_and(motion::Motion::waiting_for_path)
    }
    /// StateMachine::isInAttackState (a stateless machine counts) for the ported
    /// states: attacking, or a nested attack-move, hunt or guard machine attacking.
    pub fn in_attack_state(&self) -> bool {
        let nested = |m: &Option<Machine>| {
            m.as_ref()
                .is_some_and(|m| m.snapshot().current.is_none_or(|s| s == AI_ATTACK_OBJECT))
        };
        match self.state() {
            None | Some(AI_ATTACK_OBJECT | AI_FORCE_ATTACK_OBJECT | AI_ATTACK_POSITION) => true,
            Some(
                AI_ATTACK_MOVE_TO
                | AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_TEAM
                | AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS,
            ) => nested(&self.s.attack_move.machine),
            Some(AI_HUNT | AI_ATTACK_AREA) => nested(&self.s.hunt.machine),
            Some(AI_GUARD | AI_GUARD_RETALIATE | AI_GUARD_TUNNEL_NETWORK) => self
                .s
                .guard
                .machine
                .as_ref()
                .is_some_and(|m| match m.snapshot().current {
                    None => true,
                    Some(guard::INNER | guard::OUTER | guard::AGGRESSOR) => {
                        self.s.guard.attack_live
                    }
                    Some(_) => false,
                }),
            Some(_) => false,
        }
    }
    pub fn hash_mood(&self, crc: &mut rgenerals_compat::checksum::Crc) {
        if self.s.mood.is_some() {
            crc.update(b"mood-v1");
            crc.update(&u32::from(self.s.randomly_offset_mood).to_le_bytes());
            if self.s.attitude != AI_NORMAL {
                crc.update(&[self.s.attitude as u8]);
            }
        }
    }
    /// Give this AI a ground locomotor set (chooseLocomotorSet(SET_NORMAL)).
    pub fn set_motion(&mut self, motion: Motion) {
        self.motion = Some(motion);
        self.attack = Attack::mobile();
        for t in self.turrets.iter().filter(|t| t.turns()) {
            self.attack.set_turreted(t.controlled_slots());
        }
    }
    /// AIAttackAimAtTargetState leaves aiming to a turret that can turn; a zero-rate
    /// turret (the Comanche's) falls through to the body's own aim.
    /// A KINDOF_PORTABLE_STRUCTURE, KINDOF_CAN_ATTACK object that is not
    /// KINDOF_IMMOBILE: its attack machine's chase waits for the victim to return.
    pub fn set_portable(&mut self) {
        self.attack = Attack::portable();
    }
    pub fn set_turret(&mut self, data: turret::Data, now: u32, rng: &mut Random) {
        let turret = Turret::new(data, now, rng);
        if turret.turns() {
            self.attack.set_turreted(turret.controlled_slots());
        }
        self.turrets.push(turret);
    }
    /// Whether the turret's TurretMoveLoop plays.
    pub fn turret_sound(&self) -> bool {
        self.turrets.iter().any(Turret::sound)
    }
    /// MODELCONDITION_TURRET_ROTATE, set by any turret.
    pub fn turret_rotating(&self) -> bool {
        self.turrets.iter().any(Turret::rotating)
    }
    /// LANDING_IN_PROGRESS, for a JetAIUpdate.
    pub fn jet_landing(&self) -> Option<bool> {
        self.s.jet.as_ref().map(|j| j.landing)
    }
    /// `TurretAI::getTurretAngle` of TURRET_MAIN, when present.
    pub fn turret_angle(&self) -> Option<f32> {
        self.turrets.first().map(|t| t.snapshot().angle)
    }
    /// `getTurretRotAndPitch` of TURRET_MAIN and TURRET_ALT (zero without that turret).
    pub fn turret_aims(&self) -> [(f32, f32); 2] {
        std::array::from_fn(|i| {
            self.turrets.get(i).map_or((0.0, 0.0), |t| {
                let s = t.snapshot();
                (s.angle, s.pitch)
            })
        })
    }
    /// `TurretAI::getTurretPitch` of TURRET_MAIN, when present.
    pub fn turret_pitch(&self) -> Option<f32> {
        self.turrets.first().map(|t| t.snapshot().pitch)
    }
    pub fn hash_jet(&self, crc: &mut rgenerals_compat::checksum::Crc) {
        if let Some(j) = &self.s.jet {
            j.hash_state(crc);
        }
    }
    pub fn hash_turret(&self, crc: &mut rgenerals_compat::checksum::Crc) {
        for turret in &self.turrets {
            let s = turret.snapshot();
            crc.update(b"turret-v1");
            for value in [
                s.machine.current.unwrap_or(u32::MAX),
                s.machine.sleep_till,
                u32::from(s.machine.initialized),
                s.angle.to_bits(),
                s.pitch.to_bits(),
                s.target.unwrap_or(u32::MAX),
                u32::from(s.idle_mood_target),
                s.idle_target_team.unwrap_or(u32::MAX),
                s.next_idle_scan,
                s.hold_until,
                s.scan_angle.to_bits(),
            ] {
                crc.update(&value.to_le_bytes());
            }
        }
    }
    /// Supply state words for the world checksum (trucks only).
    pub fn hash_supply(&self, crc: &mut rgenerals_compat::checksum::Crc) {
        self.s.rappel.hash_state(crc);
        if let Some(chinook) = &self.s.chinook {
            chinook.hash_state(crc);
        }
        let Some(truck) = &self.s.truck else { return };
        crc.update(b"supply-truck-v1");
        truck.hash_state(crc);
        let s = self.supply.as_ref().map(Machine::snapshot);
        for v in [
            s.and_then(|s| s.current).unwrap_or(u32::MAX),
            s.map_or(0, |s| s.sleep_till),
            u32::from(self.s.dock.is_some()),
        ] {
            crc.update(&v.to_le_bytes());
        }
        if let Some(run) = &self.s.dock {
            run.hash_state(crc);
        }
    }
    /// Movement state words for the world checksum.
    pub fn hash_motion(&self, crc: &mut rgenerals_compat::checksum::Crc) {
        if let Some(m) = &self.motion {
            m.hash_state(crc);
            self.s.move_to.hash_state(crc);
            if self.state() == Some(AI_ENTER) {
                self.s.enter.hash_state(crc);
            }
            if self.state() == Some(AI_MOVE_AWAY_FROM_REPULSORS) {
                self.s.move_away.hash_state(crc);
            }
            if self.state() == Some(AI_WANDER_IN_PLACE) {
                self.s.wander_in_place.st.hash_state(crc);
            }
            if self.s.wander.follow.used {
                crc.update(b"wander");
                self.s.wander.follow.hash_state(crc);
            }
            if self.s.panic.follow.used {
                crc.update(b"panic");
                self.s.panic.follow.hash_state(crc);
            }
            if self.s.guard.used {
                self.s.guard.hash_state(crc);
            }
            if self.s.attack_move.used {
                crc.update(b"attack-move-v1");
                self.s.attack_move.st.hash_state(crc);
                let nested = self.s.attack_move.machine.as_ref().map(Machine::snapshot);
                for v in [
                    nested.and_then(|n| n.current).unwrap_or(u32::MAX),
                    nested.map_or(0, |n| n.sleep_till),
                    self.s.attack_move.goal.unwrap_or(u32::MAX),
                    self.s.attack_move.frame_to_sleep,
                    self.s.attack_move.retry as u32,
                ] {
                    crc.update(&v.to_le_bytes());
                }
            }
            for (i, f) in self.s.waypoints.iter().chain(&self.s.alone).enumerate() {
                if f.used {
                    crc.update(&[b'w', i as u8]);
                    f.hash_state(crc);
                }
            }
            if self.s.hunt.used {
                crc.update(b"hunt-v1");
                self.s.hunt.hash_state(crc);
            }
            if let Some((state, end)) = self.s.temporary {
                crc.update(b"temporary-v1");
                for v in [
                    state,
                    end,
                    self.s.move_out_of_way[0],
                    self.s.move_out_of_way[1],
                ] {
                    crc.update(&v.to_le_bytes());
                }
                self.s.out_of_way.hash_state(crc);
            }
            self.attack.hash_state(crc);
            if self.s.group_used {
                crc.update(b"group-v1");
                self.s.follow.hash_state(crc);
                self.s.tighten.hash_state(crc);
                crc.update(&(self.s.goal_path.len() as u32).to_le_bytes());
                for p in &self.s.goal_path {
                    for v in p {
                        crc.update(&v.to_bits().to_le_bytes());
                    }
                }
            }
        }
    }
    pub fn ignore_obstacle(&mut self, id: u32) {
        if let Some(m) = &mut self.motion {
            m.mover.ignored_obstacle = id;
        }
    }
    pub fn motion_mut(&mut self) -> Option<&mut Motion> {
        self.motion.as_mut()
    }
    pub fn motion(&self) -> Option<&Motion> {
        self.motion.as_ref()
    }
    /// AIUpdateInterface::doPathfind, from the pathfind queue.
    pub fn do_pathfind(&mut self, ctx: &mut motion::Ctx, target: Option<&motion::AttackTarget>) {
        if let Some(m) = &mut self.motion {
            m.do_pathfind(ctx, target);
        }
    }
    /// `AIUpdateInterface::recenterTurret`.
    pub fn recenter_turret(&mut self, now: u32, rng: &mut Random) {
        let next_mood_check = self.s.next_mood_check;
        for turret in self.turrets.iter_mut() {
            turret.recenter(now, next_mood_check, rng);
        }
    }
    /// `AIUpdateInterface::isTurretInNaturalPosition`: false without a turret.
    pub fn turret_natural(&self) -> bool {
        self.turrets.first().is_some_and(Turret::natural)
    }
    pub fn snapshot(&self) -> Snapshot {
        let m = self.machine.snapshot();
        Snapshot {
            state: m.current,
            sleep_till: m.sleep_till,
            initialized: m.initialized,
            dead: self.dead,
            locked: self.locked,
            idle_inited: self.s.idle_inited,
            goal_object: self.s.goal_object,
            goal_position: self.s.goal_position,
            current_victim: self.s.current_victim,
            next_mood_check: self.s.next_mood_check,
            idle_sleep_offset: self.s.idle_sleep_offset,
            randomly_offset_mood: self.s.randomly_offset_mood,
            attacking: self.s.attacking,
            last_source: self.last_source,
            attack: self.attack.snapshot(),
            motion: self.motion.as_ref().map(Motion::snapshot),
            turret: self.turrets.first().map(Turret::snapshot),
        }
    }
    /// OBJECT_STATUS_IS_FIRING_WEAPON includes the turret FIRE state.
    pub fn firing(&self) -> bool {
        self.attack.snapshot().firing
            || self
                .turrets
                .iter()
                .any(|t| t.snapshot().machine.current == Some(turret::FIRE))
    }
    pub fn attack_snapshot(&self) -> attack::Snapshot {
        self.attack.snapshot()
    }
    pub fn state(&self) -> Option<u32> {
        self.machine.snapshot().current
    }
    /// `getCompletedWaypoint`: the path's last waypoint, the update it ended.
    pub fn completed_waypoint(&self) -> Option<usize> {
        self.s.completed_waypoint
    }
    pub fn victim(&self) -> Option<u32> {
        self.s.goal_object.filter(|_| {
            matches!(
                self.state(),
                Some(AI_ATTACK_OBJECT | AI_FORCE_ATTACK_OBJECT)
            )
        })
    }
    pub fn goal_position(&self) -> [f32; 3] {
        self.s.goal_position
    }
    /// `friend_getGoalPathPosition` from `friend_getCurrentGoalPathIndex`: the goal path
    /// points still ahead while AIFollowPathState runs (its index is -1 otherwise).
    pub fn waypoint_path(&self) -> &[[f32; 3]] {
        if !matches!(
            self.state(),
            Some(AI_FOLLOW_PATH | AI_FOLLOW_EXITPRODUCTION_PATH)
        ) {
            return &[];
        }
        self.s.goal_path.get(self.s.follow.index()..).unwrap_or(&[])
    }
    pub fn position_target(&self) -> Option<[f32; 3]> {
        self.s.position_attack.then_some(self.s.goal_position)
    }
    pub fn attacking(&self) -> bool {
        self.s.attacking
    }
    fn with<W: World, R>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        f: impl FnOnce(&mut Machine, &mut Bound<W>) -> R,
    ) -> R {
        let mut b = Bound {
            ai: &mut self.s,
            attack: &mut self.attack,
            turrets: &mut self.turrets,
            world,
            id,
            rng,
            effects,
            motion: self.motion.as_mut(),
            ctx,
            last_source: self.last_source,
            nest: Nest::None,
            outer: self.machine.snapshot().current,
        };
        let result = f(&mut self.machine, &mut b);
        // friend_setLastCommandSource calls made by state callbacks persist.
        let last_source = b.last_source;
        self.last_source = last_source;
        result
    }
    /// AIUpdateInterface::markAsDead (called by SlowDeathBehavior::onDie).
    pub fn mark_as_dead(&mut self) {
        self.dead = true;
    }
    pub fn is_dead(&self) -> bool {
        self.dead
    }
    /// AIUpdateInterface::onObjectCreated: makeStateMachine + initDefaultState.
    pub fn on_object_created<W: World>(&mut self, world: &W, id: u32, rng: &mut Random) {
        // AIStateMachine's constructor builds the AI_ATTACK_MOVE_TO and the two
        // AI_ATTACKFOLLOW_WAYPOINT_PATH states; each owns an AIAttackMoveStateMachine
        // whose initDefaultState enters its idle state (one draw apiece).
        let mut effects = Effects::default();
        self.with(world, id, rng, &mut effects, None, |_, b| {
            let now = b.world.now();
            b.nested_run(|m, b| m.initialize(now, b));
        });
        for _ in 1..NESTED_IDLE_MACHINES {
            rng.int(0, IDLE_COUNTDOWN_DELAY as i32);
        }
        self.with(world, id, rng, &mut effects, None, |m, b| {
            m.initialize(world.now(), b)
        });
    }
    /// AIUpdateInterface::update for the ported parts; returns the update sleep.
    /// `loco_sleep` is doLocomotor's result for a unit holding position.
    pub fn update<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        loco_sleep: u32,
        effects: &mut Effects,
        mut ctx: Option<&mut motion::Ctx>,
    ) -> u32 {
        self.update_chinook(world, id, rng, effects, ctx.as_deref_mut());
        // SupplyTruckAIUpdate::update runs its own machine, then extends the base update.
        let supply = (self.supply.is_some() && self.truck_brain_active())
            .then(|| self.update_truck(world, id, rng, effects, ctx.as_deref_mut()));
        let base = self.update_base(world, id, rng, loco_sleep, effects, ctx);
        supply.map_or(base, |mine| mine.min(base))
    }
    fn update_base<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        loco_sleep: u32,
        effects: &mut Effects,
        mut ctx: Option<&mut motion::Ctx>,
    ) -> u32 {
        // m_completedWaypoint: reset so this update's machine can set it if the path
        // just ended.
        self.s.completed_waypoint = None;
        // The state machine runs first: a unit marked dead can still complete an
        // attack step in this update before it enters AI_DEAD. AIStateMachine's
        // temporary state runs alone until it ends or its time runs out.
        let status = self.with(world, id, rng, effects, ctx.as_deref_mut(), |m, b| {
            if let Some((state, end)) = b.ai.temporary {
                let mut status = b.update(state);
                if end < world.now() && status == sm::CONTINUE {
                    status = sm::SUCCESS;
                }
                if status == sm::CONTINUE {
                    return status;
                }
                b.exit(state);
                b.ai.temporary = None;
            }
            m.update(world.now(), b)
        });
        if std::mem::take(&mut effects.repulsed) {
            self.with(world, id, rng, effects, ctx.as_deref_mut(), |m, b| {
                m.set(AI_MOVE_AWAY_FROM_REPULSORS, world.now(), b).unwrap();
            });
        }
        let mut turret_sleep: Option<u32> = None;
        for i in 0..self.turrets.len() {
            let lost_opportunity = {
                let s = self.turrets[i].snapshot();
                s.idle_mood_target
                    && s.target.is_none_or(|v| {
                        !world.able_to_attack_new(id, v)
                            || world.team_identity(v) != s.idle_target_team
                    })
            };
            if lost_opportunity {
                let fire =
                    self.turrets[i].set_target(None, world.now(), self.s.next_mood_check, rng);
                effects.weapon_calls.push(fire);
            }
            // TurretAIIdleState checks its own mood even while the body is moving.
            // A disabled turret's machine runs only while recentering.
            let turret_runs = world.turret_enabled(id)
                || self.turrets[i].snapshot().machine.current == Some(crate::turret::RECENTER);
            let turret_idle = turret_runs && {
                let s = self.turrets[i].snapshot();
                s.machine.current == Some(crate::turret::IDLE)
                    && s.machine.sleep_till <= world.now()
            };
            if !self.dead && turret_idle {
                let victim = self.with(world, id, rng, effects, ctx.as_deref_mut(), |_, b| {
                    b.next_mood_target(true, true)
                });
                if let Some(victim) = victim
                    && world
                        .choose_weapon(id, victim, CommandSource::Ai)
                        .is_some_and(|slot| self.turrets[i].controls(slot))
                {
                    let fire = self.turrets[i].set_idle_target(
                        victim,
                        world.team_identity(victim),
                        world.now(),
                        self.s.next_mood_check,
                        rng,
                    );
                    effects.weapon_calls.push(fire);
                }
            }
            // TurretAIIdleScanState and TurretAIRecenterTurretState hold still on an
            // object under construction.
            let held = matches!(
                self.turrets[i].snapshot().machine.current,
                Some(crate::turret::IDLE_SCAN | crate::turret::RECENTER)
            ) && world.facts(id).is_some_and(|f| f.constructing);
            if self.dead || !turret_runs || held {
                continue;
            }
            let turret = &mut self.turrets[i];
            let input = turret.snapshot().target.and_then(|target| {
                if self.s.position_attack && target == 0 {
                    world.position_turret_inputs(id, self.s.goal_position)
                } else {
                    world.turret_inputs(id, target)
                }
            });
            let (sleep, shot, fire) =
                turret.update(world.now(), rng, input, self.s.next_mood_check);
            effects.weapon_calls.push(fire);
            if fire.pre_fire
                && !self.s.position_attack
                && let Some(victim) = turret.snapshot().target
            {
                claim_team_target(world, effects, id, victim);
            }
            if let Some(target) = shot {
                if self.s.position_attack {
                    effects.fired_position = Some(self.s.goal_position);
                } else {
                    effects.fired = Some(target);
                }
            }
            turret_sleep = Some(turret_sleep.map_or(sleep, |s| s.min(sleep)));
        }
        if let Some(goal) = effects.attack_move.take() {
            self.attack_move_to_position(
                world,
                id,
                rng,
                effects,
                ctx.as_deref_mut(),
                goal,
                !world.held(id),
                false,
                CommandSource::Ai,
            );
        }
        if let Some((waypoint, group)) = effects.attack_follow.take() {
            self.follow_waypoint_path(
                world,
                id,
                rng,
                effects,
                ctx.as_deref_mut(),
                waypoint,
                true,
                group,
                false,
                !world.held(id),
                CommandSource::Ai,
            );
        }
        if let Some((victim, source)) = effects.enter_attack.take() {
            self.attack_object(
                world,
                id,
                rng,
                effects,
                ctx.as_deref_mut(),
                victim,
                false,
                false,
                source,
            );
        }
        if let Some(victim) = effects.mood_target.take() {
            self.attack_object(
                world,
                id,
                rng,
                effects,
                ctx.as_deref_mut(),
                victim,
                false,
                false,
                CommandSource::Ai,
            );
        }
        let mut sleep = if status > 0 {
            (status as u32).min(SLEEP_FOREVER)
        } else {
            SLEEP_NONE
        };
        if let Some(turret_sleep) = turret_sleep {
            sleep = sleep.min(turret_sleep);
        }
        if let (Some(m), Some(c)) = (self.motion.as_mut(), ctx.as_deref_mut()) {
            m.after_state_machine(c);
            if let Some(delta) = m.queue_timing(c) {
                sleep = sleep.min(delta);
            }
        }
        // A completed waypoint sleeps none so the next update resets it.
        if self.s.completed_waypoint.is_some() {
            sleep = SLEEP_NONE;
        }
        if self.dead && self.state() != Some(AI_DEAD) {
            self.with(world, id, rng, effects, ctx.as_deref_mut(), |m, b| {
                m.clear(b);
                m.set(AI_DEAD, world.now(), b).unwrap();
            });
            effects.count_changed = true;
            self.locked = true;
            sleep = SLEEP_NONE;
        }
        if self.state() == Some(AI_RAPPEL_INTO) || self.chinook_dropping() {
            effects.loco = Some((motion::LocoCommand::Nothing, SLEEP_NONE));
            return SLEEP_NONE;
        }
        if let (Some(m), Some(c)) = (self.motion.as_mut(), ctx) {
            let (command, loco) = m.locomotor(c, self.dead);
            effects.loco = Some((command, loco));
            return sleep.min(loco);
        }
        // doLocomotor: a dead AI's locomotor (not WorksWhenDead) keeps constant calling.
        let loco_sleep = if self.dead && loco_sleep != SLEEP_FOREVER {
            SLEEP_NONE
        } else {
            loco_sleep
        };
        sleep = sleep.min(loco_sleep);
        sleep
    }
    /// AIStateMachine::setTemporaryState (at most a minute).
    #[allow(clippy::too_many_arguments)]
    fn set_temporary<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        state: u32,
        frames: u32,
    ) -> i32 {
        self.with(world, id, rng, effects, ctx, |_, b| {
            if let Some((old, _)) = b.ai.temporary.take() {
                b.exit(old);
            }
            let ret = b.enter(state);
            if ret != sm::CONTINUE {
                b.exit(state);
                return ret;
            }
            b.ai.temporary = Some((state, world.now() + frames.min(60 * 30)));
            ret
        })
    }
    /// `setTemporaryState(AI_BUSY, UPDATE_SLEEP_NONE)`: DeployStyleAIUpdate holds the
    /// machine busy for this frame and the next while it (un)packs or aligns its turret.
    pub fn busy_for_a_frame<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
    ) {
        self.set_temporary(world, id, rng, effects, ctx, AI_BUSY, 1);
    }
    /// `doQuickExit`: the exit path as the goal path and a ten-second temporary
    /// AI_FOLLOW_EXITPRODUCTION_PATH, so the current state (a tunnel guard) stays.
    pub fn quick_exit<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        path: Vec<[f32; 3]>,
    ) {
        // exitObjectInAHurry's ignoreObstacle(NULL).
        self.s.goal_ignore = 0;
        self.s.goal_path = path;
        self.set_temporary(
            world,
            id,
            rng,
            effects,
            ctx,
            AI_FOLLOW_EXITPRODUCTION_PATH,
            10 * 30,
        );
    }
    /// `StateMachine::isInGuardIdleState`: AIGuardState's machine is in AIGuardIdleState.
    pub fn in_guard_idle(&self) -> bool {
        self.state() == Some(AI_GUARD)
            && self
                .s
                .guard
                .machine
                .as_ref()
                .is_some_and(|m| m.snapshot().current == Some(guard::IDLE))
    }
    /// `areTurretsLinked`.
    pub fn turrets_linked(&self) -> bool {
        self.turrets.iter().any(Turret::linked)
    }
    /// `getWhichTurretForCurWeapon` is valid: the turret controls weapon `slot`.
    pub fn turret_controls(&self, slot: usize) -> bool {
        self.turrets.iter().any(|t| t.controls(slot))
    }
    /// The temporary state, if any (getTemporaryState).
    pub fn temporary_state(&self) -> Option<u32> {
        self.s.temporary.map(|t| t.0)
    }
    /// aiMoveAwayFromUnit(CMD_FROM_AI) -> privateMoveAwayFromUnit: step off `unit`'s
    /// path (and the previous unit's) for up to ten seconds as a temporary state, then
    /// tell this unit's own allies to move. `allowed` is isMobile and
    /// isAllowedToMoveAwayFromUnit. Returns whether the AI must wake.
    #[allow(clippy::too_many_arguments)]
    pub fn move_away_from_unit<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: &mut motion::Ctx,
        unit: u32,
        allowed: bool,
    ) -> bool {
        if !self.allowed(world, id, false, CommandSource::Ai) || self.dead || !allowed {
            return false;
        }
        if self.is_moving_away_from(unit) {
            if let Some(m) = self.motion.as_mut()
                && m.blocked()
            {
                m.set_ignore_collision_time(ctx.now, 2 * 30); // cheat for 2 seconds.
            }
            return false;
        }
        self.s.move_out_of_way = [unit, self.s.move_out_of_way[0]];
        let Some(m) = self.motion.as_mut() else {
            return false;
        };
        let (Some(unit_path), Some(other)) = (world.ai_path(unit), world.path_radius(unit)) else {
            return false;
        };
        let path2 = world.ai_path(self.s.move_out_of_way[1]);
        let find = |m: &mut Motion, ctx: &mut motion::Ctx| {
            ctx.finder.get_move_away_from_path(
                &m.mover,
                ctx.units,
                ctx.position,
                other,
                unit_path,
                path2,
            )
        };
        let mut path = find(m, ctx);
        if path.is_none() && !m.mover.can_path_through_units {
            m.mover.can_path_through_units = true;
            path = find(m, ctx);
        }
        let Some(path) = path else {
            return false;
        };
        m.replace_path(path);
        ctx.wake_now = true;
        self.set_temporary(
            world,
            id,
            rng,
            effects,
            Some(&mut *ctx),
            AI_MOVE_OUT_OF_THE_WAY,
            10 * 30,
        );
        if let Some(m) = self.motion.as_ref() {
            m.move_allies(ctx);
        }
        true
    }
    /// aiDoCommand gate (isAllowedToRespondToAiCommands for the ported fields): the
    /// dead and a computer player's sleeping units ignore every command.
    pub(crate) fn allowed<W: World>(
        &self,
        world: &W,
        id: u32,
        forbid_player: bool,
        source: CommandSource,
    ) -> bool {
        self.allowed_even_if_sleeping(world, id, forbid_player, source)
            && !(self.s.attitude == AI_SLEEP && world.ai_controlled(id))
    }
    /// The gate of AICMD_MOVE_TO_POSITION_EVEN_IF_SLEEPING.
    fn allowed_even_if_sleeping<W: World>(
        &self,
        world: &W,
        id: u32,
        forbid_player: bool,
        source: CommandSource,
    ) -> bool {
        !world.effectively_dead(id)
            && !self.dead
            && !self.locked
            && !((forbid_player || self.railed) && source == CommandSource::Player)
    }
    /// RailedTransportAIUpdate::aiDoCommand drops player commands but
    /// AICMD_EXECUTE_RAILED_TRANSPORT and AICMD_EVACUATE.
    pub fn set_railed(&mut self) {
        self.railed = true;
    }
    /// FlightDeckBehavior replaces aiDoCommand.
    pub fn set_deck(&mut self) {
        self.deck = true;
    }
    /// The base gate of a railed transport's own commands.
    pub fn railed_allowed<W: World>(&self, world: &W, id: u32) -> bool {
        self.allowed(world, id, false, CommandSource::Ai)
    }
    /// AIStateMachine::clear + setState. Returns whether the AI must wake.
    #[allow(clippy::too_many_arguments)]
    fn command<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        source: CommandSource,
        state: u32,
        setup: impl FnOnce(&mut AiState),
    ) {
        if source != CommandSource::Ai {
            effects.assault_order = Some((state, [0.0; 3]));
        }
        // FlightDeckBehavior::aiDoCommand: a non-AI attack, guard, attack-move or stop
        // designates the order for the carrier's aircraft; nothing reaches its machine.
        if self.deck {
            use crate::production::DeckOrder;
            if source == CommandSource::Ai {
                return;
            }
            let mut scratch = self.s.clone();
            scratch.guard.object = None;
            scratch.guard.area = None;
            setup(&mut scratch);
            effects.deck_order = Some(match state {
                AI_GUARD if scratch.guard.object.is_none() && scratch.guard.area.is_none() => {
                    DeckOrder::Guard(scratch.goal_position)
                }
                AI_ATTACK_POSITION => DeckOrder::AttackPosition(scratch.goal_position),
                AI_ATTACK_OBJECT | AI_FORCE_ATTACK_OBJECT => scratch
                    .goal_object
                    .map_or(DeckOrder::None, DeckOrder::Attack),
                AI_ATTACK_MOVE_TO => DeckOrder::AttackMove(scratch.goal_position),
                AI_IDLE => DeckOrder::Idle,
                _ => DeckOrder::None,
            });
            return;
        }
        if self.locked || self.s.state_lock {
            return; // StateMachine::clear/setState ignore a locked machine
        }
        if self.s.chinook.is_some() && !chinook::is_flight_state(state) {
            let saved = chinook::Goals::take(&mut self.s);
            setup(&mut self.s);
            let goals = chinook::Goals::take(&mut self.s);
            saved.restore(&mut self.s);
            self.chinook_command(
                world,
                id,
                rng,
                effects,
                ctx,
                chinook::Order {
                    state,
                    source,
                    goals,
                },
            );
            return;
        }
        self.command_raw(world, id, rng, effects, ctx, source, state, setup);
    }
    #[allow(clippy::too_many_arguments)]
    fn command_raw<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        source: CommandSource,
        state: u32,
        setup: impl FnOnce(&mut AiState),
    ) {
        if state == chinook::EVACUATE {
            effects.evacuate = Some(source);
            return;
        }
        // SupplyTruckAIUpdate::privateIdle: a player's stop turns autopilot off.
        // WorkerAIUpdate::privateIdle does not: it would break the worker's dozer brain.
        if state == AI_IDLE
            && source == CommandSource::Player
            && let Some(truck) = self.s.truck.as_mut()
            && !truck.spec.worker
        {
            truck.force_busy = true;
        }
        let mut goal = [0.0; 3];
        self.with(world, id, rng, effects, ctx, |m, b| {
            m.clear(b);
            if state == AI_ATTACK_POSITION
                && let Some(motion) = b.motion.as_deref_mut()
            {
                motion.destroy_path();
            }
            // internalClear: goals reset before the command sets its own.
            b.ai.goal_object = None;
            b.ai.move_to_object = false;
            b.ai.position_attack = false;
            b.ai.goal_position = [0.0; 3];
            b.ai.goal_path.clear();
            b.ai.goal_ignore = 0;
            b.ai.goal_waypoint = None;
            setup(b.ai);
            goal = b.ai.goal_position;
            b.last_source = Some(source);
            m.set(state, world.now(), b).unwrap();
        });
        if let Some(order) = &mut effects.assault_order {
            order.1 = goal;
        }
        self.last_source = Some(source);
    }
    /// `getNextMoodTarget(calledByAI, calledDuringIdle)` asked from outside the
    /// machine (MobMemberSlavedUpdate's self-tasking).
    #[allow(clippy::too_many_arguments)]
    pub fn mood_target<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        called_by_ai: bool,
        during_idle: bool,
    ) -> Option<u32> {
        self.with(world, id, rng, effects, ctx, |_, b| {
            b.next_mood_target(called_by_ai, during_idle)
        })
    }
    /// privateAttackObject. Returns true if the AI should be woken (notify).
    #[allow(clippy::too_many_arguments)]
    pub fn attack_object<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        victim: u32,
        forced: bool,
        forbid_player: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, forbid_player, source) {
            return false;
        }
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            source,
            if forced {
                AI_FORCE_ATTACK_OBJECT
            } else {
                AI_ATTACK_OBJECT
            },
            |s| s.goal_object = Some(victim),
        );
        true
    }
    /// privateAttackPosition: a fixed goal and no victim object.
    #[allow(clippy::too_many_arguments)]
    pub fn attack_position<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        position: [f32; 3],
        forbid_player: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, forbid_player, source) {
            return false;
        }
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            source,
            AI_ATTACK_POSITION,
            |s| {
                s.goal_position = position;
                s.position_attack = true;
            },
        );
        true
    }
    /// `isMovingAwayFrom`: in the move-out-of-the-way temporary state for `unit`.
    pub fn is_moving_away_from(&self, unit: u32) -> bool {
        self.temporary_state() == Some(AI_MOVE_OUT_OF_THE_WAY)
            && self.s.move_out_of_way.contains(&unit)
    }
    /// aiMoveToPosition: the command gate, then privateMoveToPosition.
    #[allow(clippy::too_many_arguments)]
    pub fn move_to_position<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        position: [f32; 3],
        mobile: bool,
        forbid_player: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, forbid_player, source) {
            return false;
        }
        self.private_move_to_position(world, id, rng, effects, ctx, position, mobile, source)
    }
    /// aiMoveToPositionEvenIfSleeping (BuildAssistant moving units off a site).
    #[allow(clippy::too_many_arguments)]
    pub fn move_to_position_even_if_sleeping<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        position: [f32; 3],
        mobile: bool,
    ) -> bool {
        if !self.allowed_even_if_sleeping(world, id, false, CommandSource::Ai) {
            return false;
        }
        let source = CommandSource::Ai;
        self.private_move_to_position(world, id, rng, effects, ctx, position, mobile, source)
    }
    /// privateMoveToPosition.
    #[allow(clippy::too_many_arguments)]
    fn private_move_to_position<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        position: [f32; 3],
        mobile: bool,
        source: CommandSource,
    ) -> bool {
        if !mobile && !self.defers_chinook_command() {
            return false;
        }
        let position = match source {
            CommandSource::Player => world.clip_goal(id, position),
            _ => position,
        };
        if let Some(m) = self.motion.as_mut() {
            m.clear_blocked();
        }
        if source == CommandSource::Ai && !self.is_idle() && !self.is_chinook() {
            self.s.goal_position = position;
            self.set_temporary(world, id, rng, effects, ctx, AI_MOVE_TO, 20 * 30);
            return true;
        }
        self.command(world, id, rng, effects, ctx, source, AI_MOVE_TO, |s| {
            s.goal_position = position
        });
        true
    }
    /// aiMoveToAndEvacuate / aiMoveToAndEvacuateAndExit for an AI without a
    /// DeliverPayloadAIUpdate: privateMoveToAndEvacuate(AndExit) (a Chinook's
    /// aiDoCommand runs its own landing sequence instead).
    #[allow(clippy::too_many_arguments)]
    pub fn move_to_and_evacuate<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        position: [f32; 3],
        exit: bool,
        mobile: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, false, source) {
            return false;
        }
        if !mobile && !self.defers_chinook_command() && !self.is_chinook() {
            return false;
        }
        let position = match source {
            CommandSource::Player => world.clip_goal(id, position),
            _ => position,
        };
        if let Some(m) = self.motion.as_mut() {
            m.clear_blocked();
        }
        let state = if exit {
            AI_MOVE_AND_EVACUATE_AND_EXIT
        } else {
            AI_MOVE_AND_EVACUATE
        };
        self.command(world, id, rng, effects, ctx, source, state, |s| {
            s.goal_position = position
        });
        true
    }
    /// scatterToNearbyPosition: `ignoreObstacle(container)` then `aiMoveToPosition`.
    #[allow(clippy::too_many_arguments)]
    pub fn scatter_move<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        container: u32,
        position: [f32; 3],
    ) -> bool {
        if let Some(m) = self.motion.as_mut() {
            m.mover.ignored_obstacle = container;
        }
        let mobile = !world.held(id);
        self.move_to_position(
            world,
            id,
            rng,
            effects,
            ctx,
            position,
            mobile,
            false,
            CommandSource::Ai,
        )
    }
    /// privateGuardPosition (player/script branch).
    #[allow(clippy::too_many_arguments)]
    pub fn guard_position<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        position: [f32; 3],
        mode: u8,
        mobile: bool,
        forbid_player: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, forbid_player, source) || (!mobile && !self.deck) {
            return false;
        }
        let early = self.guard_target_before_clear(guard::TARGET_LOCATION);
        // Clip to the playable area.
        let location = match source {
            CommandSource::Player => world.guard_point_on_map(position),
            _ => position,
        };
        self.command(world, id, rng, effects, ctx, source, AI_GUARD, |s| {
            if !early {
                s.guard.set_target(guard::TARGET_LOCATION);
            }
            s.guard.location = location;
            s.guard.mode = mode;
            s.goal_position = position;
        });
        true
    }
    /// privateGuard*: the guard target type is recorded before the machine is
    /// cleared (so leaving a current guard shifts it into the read slot), except
    /// that a retaliation is cleared first (aiDoCommand's Aug 18, 2003 fix).
    /// Returns whether it was recorded already.
    fn guard_target_before_clear(&mut self, kind: u8) -> bool {
        if self.state() == Some(AI_GUARD_RETALIATE) || self.locked || self.s.state_lock {
            return false;
        }
        self.s.guard.set_target(kind);
        true
    }
    /// privateGuardRetaliate (ActiveBody::attemptDamage's retaliation, CMD_FROM_AI).
    #[allow(clippy::too_many_arguments)]
    pub fn guard_retaliate<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        victim: u32,
        position: [f32; 3],
    ) -> bool {
        if !self.allowed(world, id, false, CommandSource::Ai) {
            return false;
        }
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            CommandSource::Ai,
            AI_GUARD_RETALIATE,
            |s| {
                s.goal_object = Some(victim);
                s.goal_position = position;
            },
        );
        true
    }
    /// privateGuardObject (MSG_DO_GUARD_OBJECT).
    #[allow(clippy::too_many_arguments)]
    pub fn guard_object<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        target: u32,
        mode: u8,
        mobile: bool,
        forbid_player: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, forbid_player, source) || !mobile {
            return false;
        }
        let early = self.guard_target_before_clear(guard::TARGET_OBJECT);
        self.command(world, id, rng, effects, ctx, source, AI_GUARD, |s| {
            if !early {
                s.guard.set_target(guard::TARGET_OBJECT);
            }
            s.guard.mode = mode;
            s.guard.object = Some(target);
        });
        true
    }
    /// privateGuardArea from a script; `center` is the area's getCenterPoint.
    #[allow(clippy::too_many_arguments)]
    pub fn guard_area<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        area: usize,
        center: [f32; 3],
        mode: u8,
        mobile: bool,
    ) -> bool {
        if !self.allowed(world, id, false, CommandSource::Script) || !mobile {
            return false;
        }
        let early = self.guard_target_before_clear(guard::TARGET_AREA);
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            CommandSource::Script,
            AI_GUARD,
            |s| {
                if !early {
                    s.guard.set_target(guard::TARGET_AREA);
                }
                s.guard.area = Some(area);
                s.guard.mode = mode;
                s.guard.location = center;
            },
        );
        true
    }
    /// privateAttackMoveToPosition (player/script branch; no shot limit).
    #[allow(clippy::too_many_arguments)]
    pub fn attack_move_to_position<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        position: [f32; 3],
        mobile: bool,
        forbid_player: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, forbid_player, source) || (!mobile && !self.deck) {
            return false;
        }
        let position = match source {
            CommandSource::Player => world.clip_goal(id, position),
            _ => position,
        };
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            source,
            AI_ATTACK_MOVE_TO,
            |s| s.goal_position = position,
        );
        // Weapon::setMaxShotCount(NO_MAX_SHOTS_LIMIT) after entering the state (every
        // ported attack move has no shot limit).
        effects.reset_max_shots.push(world.current_slot(id));
        true
    }
    /// privateFollowWaypointPath(AsTeam)(Exact), or
    /// privateAttackFollowWaypointPath(AsTeam) with no shot limit.
    #[allow(clippy::too_many_arguments)]
    pub fn follow_waypoint_path<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        waypoint: usize,
        attack: bool,
        group: bool,
        exact: bool,
        mobile: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, false, source) || !mobile {
            return false;
        }
        let state = match (attack, group) {
            _ if exact && group => AI_FOLLOW_WAYPOINT_PATH_AS_TEAM_EXACT,
            _ if exact => AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS_EXACT,
            (true, true) => AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_TEAM,
            (true, false) => AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS,
            (false, true) => AI_FOLLOW_WAYPOINT_PATH_AS_TEAM,
            (false, false) => AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS,
        };
        self.command(world, id, rng, effects, ctx, source, state, |s| {
            s.goal_waypoint = Some(waypoint);
        });
        true
    }
    /// privateWander: AI_WANDER along the path from `waypoint`.
    #[allow(clippy::too_many_arguments)]
    pub fn wander<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        waypoint: usize,
        mobile: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, false, source) || !mobile {
            return false;
        }
        self.command(world, id, rng, effects, ctx, source, AI_WANDER, |s| {
            s.goal_waypoint = Some(waypoint);
        });
        true
    }
    /// privatePanic: AI_PANIC along the path from `waypoint`.
    #[allow(clippy::too_many_arguments)]
    pub fn panic<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        waypoint: usize,
        mobile: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, false, source) || !mobile {
            return false;
        }
        self.command(world, id, rng, effects, ctx, source, AI_PANIC, |s| {
            s.goal_waypoint = Some(waypoint);
        });
        true
    }
    /// privateWanderInPlace: AI_WANDER_IN_PLACE about where the unit stands.
    #[allow(clippy::too_many_arguments)]
    pub fn wander_in_place<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        mobile: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, false, source) || !mobile {
            return false;
        }
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            source,
            AI_WANDER_IN_PLACE,
            |_| {},
        );
        true
    }
    /// privateHunt.
    #[allow(clippy::too_many_arguments)]
    pub fn hunt<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        mobile: bool,
        projectile: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, false, source) || !mobile || projectile {
            return false;
        }
        self.command(world, id, rng, effects, ctx, source, AI_HUNT, |_| {});
        true
    }
    /// privateAttackTeam: AI_ATTACK_SQUAD against the team's members (setGoalTeam).
    #[allow(clippy::too_many_arguments)]
    pub fn attack_team<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        squad: Vec<u32>,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, false, source) {
            return false;
        }
        self.command(world, id, rng, effects, ctx, source, AI_ATTACK_SQUAD, |s| {
            s.squad = squad;
        });
        true
    }
    /// privateGuardTunnelNetwork: mobile non-projectiles enter AI_GUARD_TUNNEL_NETWORK
    /// with GUARDMODE_NORMAL.
    #[allow(clippy::too_many_arguments)]
    pub fn guard_tunnel_network<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        mobile: bool,
        projectile: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, false, source) || !mobile || projectile {
            return false;
        }
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            source,
            AI_GUARD_TUNNEL_NETWORK,
            |s| {
                s.guard.mode = 0;
            },
        );
        true
    }
    /// privateAttackArea: mobile non-projectiles keep the area (m_areaToGuard) and
    /// enter AI_ATTACK_AREA.
    #[allow(clippy::too_many_arguments)]
    pub fn attack_area<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        area: usize,
        mobile: bool,
        projectile: bool,
    ) -> bool {
        if !self.allowed(world, id, false, CommandSource::Script) || !mobile || projectile {
            return false;
        }
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            CommandSource::Script,
            AI_ATTACK_AREA,
            |s| s.guard.area = Some(area),
        );
        true
    }
    /// privateFollowPath / privateTightenToPosition for supported player infantry.
    #[allow(clippy::too_many_arguments)]
    pub fn group_move<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        path: Vec<[f32; 3]>,
        tighten: bool,
        forbid_player: bool,
    ) -> bool {
        if !self.allowed(world, id, forbid_player, CommandSource::Player) || path.is_empty() {
            return false;
        }
        let goal = *path.last().unwrap();
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            CommandSource::Player,
            if tighten {
                AI_MOVE_AND_TIGHTEN
            } else {
                AI_FOLLOW_PATH
            },
            |s| {
                s.goal_position = goal;
                s.group_used = true;
                if !tighten {
                    s.goal_path = path;
                }
            },
        );
        true
    }
    /// privateFollowPathAppend (MSG_ADD_WAYPOINT): a moving follower's path gains
    /// the point; another moving unit follows its current goal and then the point;
    /// otherwise it follows a one-point path (privateFollowPath, ignoring nothing).
    #[allow(clippy::too_many_arguments)]
    pub fn follow_path_append<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        position: [f32; 3],
        mobile: bool,
        forbid_player: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, forbid_player, source) {
            return false;
        }
        let moving = self.effectively_moving();
        if self.state() == Some(AI_FOLLOW_PATH) && !self.s.goal_path.is_empty() && moving {
            // AIStateMachine::addToGoalPath skips a repeat of the final point.
            if self.s.goal_path.last() != Some(&position) {
                self.s.goal_path.push(position);
            }
            return true;
        }
        if !mobile {
            return false;
        }
        let path = if moving {
            vec![self.s.goal_position, position]
        } else {
            vec![position]
        };
        self.command(world, id, rng, effects, ctx, source, AI_FOLLOW_PATH, |s| {
            s.goal_position = position;
            s.group_used = true;
            s.goal_ignore = 0;
            s.goal_path = path;
        });
        true
    }
    /// privateFollowPath from the AI: `production` is aiFollowExitProductionPath,
    /// else aiFollowPath (a transport's exit path).
    #[allow(clippy::too_many_arguments)]
    pub fn follow_exit_path<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        path: Vec<[f32; 3]>,
        ignore: u32,
        mobile: bool,
        production: bool,
    ) -> bool {
        if !self.allowed(world, id, false, CommandSource::Ai) || !mobile {
            return false;
        }
        // JetAIUpdate::privateFollowPath ignores an exit-production path: the jet
        // (re)starts its taxi from the hangar, a helipad jet awaits takeoff clearance.
        if production && let Some(helipad) = self.s.jet.as_ref().map(|j| j.helipad) {
            let state = if helipad {
                jet::TAKING_OFF_AWAIT_CLEARANCE
            } else {
                jet::TAXI_FROM_HANGAR
            };
            self.command(
                world,
                id,
                rng,
                effects,
                ctx,
                CommandSource::Ai,
                state,
                |s| {
                    if ignore != 0 {
                        s.goal_ignore = ignore;
                    }
                },
            );
            return true;
        }
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            CommandSource::Ai,
            if production {
                AI_FOLLOW_EXITPRODUCTION_PATH
            } else {
                AI_FOLLOW_PATH
            },
            |s| {
                if let Some(&goal) = path.last() {
                    s.goal_position = goal;
                }
                s.group_used = true;
                s.goal_ignore = ignore;
                s.goal_path = path;
            },
        );
        true
    }
    /// privateEnter (DONT_CHECK_CAPACITY at command time).
    #[allow(clippy::too_many_arguments)]
    pub fn enter_object<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        target: u32,
        mobile: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, false, source)
            || !mobile
            || !world.can_enter(id, target, false, source)
        {
            return false;
        }
        self.command(world, id, rng, effects, ctx, source, AI_ENTER, |s| {
            s.goal_object = Some(target);
            s.goal_position = world.facts(target).map_or([0.0; 3], |f| f.position);
        });
        true
    }
    /// privateExit from `container`.
    #[allow(clippy::too_many_arguments)]
    pub fn exit_object<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        container: u32,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, false, source) {
            return false;
        }
        self.command(world, id, rng, effects, ctx, source, AI_EXIT, |s| {
            s.goal_object = Some(container);
            s.goal_position = world.facts(container).map_or([0.0; 3], |f| f.position);
        });
        true
    }
    pub fn enter_exit_target(&self) -> Option<u32> {
        matches!(self.state(), Some(AI_ENTER | AI_EXIT))
            .then_some(self.s.goal_object)
            .flatten()
    }
    /// The AI_ENTER or AI_GUARD_TUNNEL_NETWORK target (`getEnterTarget`).
    pub fn enter_target(&self) -> Option<u32> {
        matches!(self.state(), Some(AI_ENTER | AI_GUARD_TUNNEL_NETWORK))
            .then_some(self.s.goal_object)
            .flatten()
    }
    /// AIBusyState: hold until another command, without idle target acquisition.
    pub fn busy<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
    ) -> bool {
        if !self.allowed(world, id, false, CommandSource::Ai) {
            return false;
        }
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            CommandSource::Ai,
            AI_BUSY,
            |_| {},
        );
        true
    }
    /// aiMoveToObject -> privateMoveToObject: AI_MOVE_TO following `target`.
    #[allow(clippy::too_many_arguments)]
    pub fn move_to_object<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        target: u32,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, false, source) || !world.mobile(id) {
            return false;
        }
        if let Some(m) = self.motion.as_mut() {
            m.clear_blocked();
        }
        self.command(world, id, rng, effects, ctx, source, AI_MOVE_TO, |s| {
            s.goal_object = Some(target);
            s.move_to_object = true;
        });
        true
    }
    /// aiFaceObject / aiFacePosition -> privateFaceObject / privateFacePosition: an
    /// immobile object ignores it. Returns whether the AI must wake.
    #[allow(clippy::too_many_arguments)]
    pub fn face<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        target: Result<u32, [f32; 3]>,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, false, source) || !world.mobile(id) {
            return false;
        }
        if let Some(m) = self.motion.as_mut() {
            m.clear_blocked();
        }
        let state = if target.is_ok() {
            AI_FACE_OBJECT
        } else {
            AI_FACE_POSITION
        };
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            source,
            state,
            |s| match target {
                Ok(t) => s.goal_object = Some(t),
                Err(p) => s.goal_position = p,
            },
        );
        true
    }
    /// privateIdle (projectiles ignore it; no contained passengers exist yet).
    #[allow(clippy::too_many_arguments)]
    pub fn idle<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        projectile: bool,
        forbid_player: bool,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, forbid_player, source) || projectile {
            return false;
        }
        self.command(world, id, rng, effects, ctx, source, AI_IDLE, |_| {});
        true
    }
}

impl<W: World> Bound<'_, '_, W> {
    /// AIMoveAndEvacuateState::onEnter (lock, remember the origin, adjust the
    /// destination) and AIMoveAndDeleteState::onEnter (lock, no adjustment, append
    /// the goal to the path once it comes back: it may lie off the map).
    fn evacuate_move_enter(&mut self, state: u32) -> i32 {
        let goal = self
            .ai
            .goal_object
            .and_then(|g| self.world.facts(g))
            .map_or(self.ai.goal_position, |f| f.position);
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        self.ai.state_lock = true;
        let e = &mut self.ai.evacuate_move;
        let delete = state == AI_MOVE_AND_DELETE;
        if delete {
            e.append = true;
        } else {
            e.origin = c.position;
        }
        m.enter_move_with(&mut e.st, c, goal, !delete)
    }
    /// AIMoveAndEvacuateState::update: once the move ends, aiEvacuate(FALSE,
    /// CMD_FROM_AI) and the team becomes active. AIMoveAndDeleteState::update: the
    /// locomotor may leave the map, and the object is destroyed when the move ends.
    fn evacuate_move_update(&mut self, state: u32) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        let e = &mut self.ai.evacuate_move;
        let delete = state == AI_MOVE_AND_DELETE;
        if delete {
            m.set_allow_invalid_position(true);
            if e.append {
                let mut goal = e.st.goal;
                goal[2] = c.finder.ground_height(goal[0], goal[1]);
                if m.append_goal(goal) {
                    e.append = false;
                }
            }
        }
        let status = m.update_move_to(&mut e.st, c);
        if status != sm::CONTINUE {
            if delete {
                self.effects.destroy.push(self.id);
            } else {
                self.effects.evacuate = Some(CommandSource::Ai);
                self.effects.team_active = true;
            }
        }
        status
    }
}
