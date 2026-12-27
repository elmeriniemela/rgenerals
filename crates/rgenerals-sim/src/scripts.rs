//! Script lists as the ScriptEngine runs them (ScriptEngine::update/executeScript):
//! one qualified list per player, its counters, flags, timers and object-type lists.
//! The host translates decoded scripts into these calls; a condition or action the
//! sim does not port keeps its internal name and becomes a boundary when reached.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}
/// Parameter::LESS_THAN .. NOT_EQUAL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Less,
    LessEqual,
    Equal,
    GreaterEqual,
    Greater,
    NotEqual,
}
impl Comparison {
    pub fn from_index(i: i32) -> Option<Self> {
        use Comparison::*;
        [Less, LessEqual, Equal, GreaterEqual, Greater, NotEqual]
            .get(usize::try_from(i).ok()?)
            .copied()
    }
    pub fn test<T: PartialOrd>(self, a: T, b: T) -> bool {
        match self {
            Comparison::Less => a < b,
            Comparison::LessEqual => a <= b,
            Comparison::Equal => a == b,
            Comparison::GreaterEqual => a >= b,
            Comparison::Greater => a > b,
            Comparison::NotEqual => a != b,
        }
    }
}

/// A SIDE parameter: `<This Player>`, `<This Player's Enemy>` or a player name key.
pub type Side = String;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Condition {
    /// CAMERA_MOVEMENT_FINISHED (`W3DView::isCameraMovementFinished`).
    CameraMovementFinished,
    TeamHasUnits {
        team: String,
    },
    TeamDestroyed {
        team: String,
    },
    ScienceAcquired {
        player: String,
        science: String,
    },
    /// isSpecialPowerTriggered / isSpecialPowerComplete: the note is taken once read.
    /// The _FROM_NAMED forms take only the named source's note (false once it died).
    SpecialPowerUsed {
        player: String,
        power: String,
        completed: bool,
        source: Option<String>,
    },
    /// PLAYER_CAN_PURCHASE_SCIENCE (isCapableOfPurchasingScience).
    CanPurchaseScience {
        player: Side,
        science: String,
    },
    /// PLAYER_HAS_SCIENCEPURCHASEPOINTS: at least that many purchase points.
    SciencePurchasePoints {
        player: Side,
        points: i32,
    },
    /// SKIRMISH_COMMAND_BUTTON_READY_ALL / _PARTIAL (CommandButton::isReady over the
    /// team members with the button's power, or every member for an upgrade button).
    CommandButtonReady {
        team: String,
        button: String,
        all: bool,
    },
    /// SKIRMISH_NAMED_AREA_EXIST.
    NamedAreaExists {
        area: String,
    },
    /// SKIRMISH_PLAYER_HAS_COMPARISON_CAPTURED_UNITS over the player's team members.
    CapturedUnits {
        player: Side,
        comparison: Comparison,
        count: i32,
    },
    /// SKIRMISH_PLAYER_HAS_DISCOVERED_PLAYER: a team member of the player is (partly)
    /// clear to the other player.
    DiscoveredPlayer {
        player: Side,
        by: Side,
    },
    /// SKIRMISH_PLAYER_HAS_PREREQUISITE_TO_BUILD (ObjectTypes::canBuildAny).
    PrerequisiteToBuild {
        player: Side,
        types: String,
    },
    /// SKIRMISH_SUPPLIES_VALUE_WITHIN_DISTANCE: the richest neutral warehouse within
    /// the area's radius plus the distance holds more than the value.
    SuppliesWithinDistance {
        player: Side,
        distance: f32,
        area: String,
        value: f32,
    },
    /// SUPPLY_SOURCE_ATTACKED (AIPlayer::isSupplySourceAttacked).
    SupplySourceAttacked {
        player: Side,
    },
    True,
    False,
    Flag {
        flag: String,
        value: bool,
    },
    Counter {
        counter: String,
        comparison: Comparison,
        value: i32,
    },
    TimerExpired {
        counter: String,
    },
    /// PLAYER_HAS_OBJECT_COMPARISON: finished objects of a type or object-type list.
    PlayerHasObjects {
        player: Side,
        comparison: Comparison,
        count: i32,
        types: String,
    },
    /// BUILT_BY_PLAYER: the type must name a template.
    BuiltByPlayer {
        types: String,
        player: Side,
    },
    /// PLAYER_HAS_CREDITS, with the original's reversed operands (credits OP money).
    Credits {
        credits: i32,
        comparison: Comparison,
        player: Side,
    },
    StartPosition {
        player: Side,
        start: i32,
    },
    Faction {
        player: Side,
        side: String,
    },
    /// PLAYER_HAS_POWER (true) / PLAYER_HAS_NO_POWER (false).
    Power {
        player: Side,
        sufficient: bool,
    },
    PowerPercent {
        player: Side,
        comparison: Comparison,
        percent: i32,
    },
    /// The TEAM_*_AREA_* conditions over the team's considered members (alive, not
    /// inert, with a locomotor surface in `surfaces`: 1 ground, 2 air).
    TeamArea {
        team: String,
        area: String,
        surfaces: i32,
        test: TeamAreaTest,
    },
    /// NAMED_INSIDE_AREA, NAMED_OUTSIDE_AREA, NAMED_ENTERED_AREA, NAMED_EXITED_AREA.
    NamedArea {
        unit: String,
        area: String,
        test: NamedAreaTest,
    },
    /// TEAM_ATTACKED_BY_PLAYER: a member's last damage came from the player's object.
    TeamAttackedBy {
        team: String,
        player: Side,
    },
    /// NAMED_ATTACKED_BY_PLAYER: the unit's last damage came from the player.
    NamedAttackedBy {
        unit: String,
        player: Side,
    },
    /// TEAM_ATTACKED_BY_OBJECTTYPE (evaluateTeamAttackedByType): a member's last
    /// damage came from a source of the types.
    TeamAttackedByType {
        team: String,
        types: String,
    },
    /// NAMED_ATTACKED_BY_OBJECTTYPE (evaluateNamedAttackedByType).
    NamedAttackedByType {
        unit: String,
        types: String,
    },
    /// TEAM_REACHED_WAYPOINTS_END: a member's AI completed a waypoint of the path
    /// this update.
    TeamReachedWaypointsEnd {
        team: String,
        path: String,
    },
    /// NAMED_REACHED_WAYPOINTS_END (evaluateNamedReachedWaypointsEnd).
    NamedReachedWaypointsEnd {
        unit: String,
        path: String,
    },
    /// TEAM_CREATED: Team::isCreated (until its onCreate update).
    TeamCreated {
        team: String,
    },
    /// HAS_FINISHED_SPEECH / HAS_FINISHED_AUDIO (isSpeechComplete / isAudioComplete):
    /// the first test starts the event's play length; once passed it holds once.
    AudioCompleted {
        event: String,
        speech: bool,
    },
    /// NAMED_DISCOVERED (evaluateNamedDiscovered): seen by the player.
    NamedDiscovered {
        unit: String,
        player: Side,
    },
    /// TEAM_DISCOVERED (evaluateTeamDiscovered): a member seen by the player.
    TeamDiscovered {
        team: String,
        player: Side,
    },
    /// NAMED_BUILDING_IS_EMPTY (evaluateIsBuildingEmpty): a container holding none.
    NamedBuildingIsEmpty {
        unit: String,
    },
    /// NAMED_OWNED_BY_PLAYER: the unit's controlling player is the player.
    NamedOwnedBy {
        unit: String,
        player: Side,
    },
    /// TEAM_OWNED_BY_PLAYER: the team's controlling player is the player.
    TeamOwnedBy {
        team: String,
        player: Side,
    },
    /// UNIT_HAS_OBJECT_STATUS (evaluateUnitHasObjectStatus).
    NamedHasStatus {
        unit: String,
        status: ObjectStatus,
    },
    /// TEAM_SOME_HAVE_OBJECT_STATUS / TEAM_ALL_HAS_OBJECT_STATUS
    /// (evaluateTeamHasObjectStatus): some (or every) member has the status.
    TeamHasStatus {
        team: String,
        status: ObjectStatus,
        all: bool,
    },
    /// PLAYER_HAS_N_OR_FEWER_BUILDINGS (STRUCTURE) and
    /// PLAYER_HAS_N_OR_FEWER_FACTION_BUILDINGS (STRUCTURE and MP_COUNT_FOR_VICTORY):
    /// the player's team members of the kind number at most `count`.
    PlayerFewBuildings {
        player: Side,
        count: i32,
        faction: bool,
    },
    /// SKIRMISH_PLAYER_HAS_BEEN_ATTACKED_BY_PLAYER (Player::getAttackedBy).
    PlayerAttackedByPlayer {
        player: Side,
        attacker: Side,
    },
    /// BUILDING_ENTERED_BY_PLAYER: the container's last rider (getPlayerWhoEntered,
    /// reset by the container's next update) belongs to the player.
    BuildingEnteredBy {
        unit: String,
        player: Side,
    },
    /// ENEMY_SIGHTED / TYPE_SIGHTED: within the unit's vision range (2-D from its
    /// centre), a live, visible object on the same map status that the player
    /// controls and that has the unit's relationship `relation` (a Relationship
    /// value) or is one of `types`.
    Sighted {
        unit: String,
        player: Side,
        relation: Option<i32>,
        types: Option<String>,
    },
    /// PLAYER_ALL_BUILDFACILITIES_DESTROYED (!Player::hasAnyBuildFacility; a missing
    /// player counts as destroyed).
    AllBuildFacilitiesDestroyed {
        player: Side,
    },
    /// PLAYER_BUILT_UPGRADE: consumes the player's completed-upgrade notification.
    PlayerBuiltUpgrade {
        player: Side,
        upgrade: String,
        source: Option<String>,
    },
    /// UNIT_HEALTH: the named unit's rounded health percentage.
    UnitHealth {
        unit: String,
        comparison: Comparison,
        percent: i32,
    },
    /// NAMED_NOT_DESTROYED: the named unit exists and is not effectively dead.
    NamedNotDestroyed {
        unit: String,
    },
    /// NAMED_DESTROYED: the named unit is effectively dead, or it existed once.
    NamedDestroyed {
        unit: String,
    },
    /// SKIRMISH_PLAYER_HAS_UNITS_IN_AREA: a living, non-inert, non-projectile member
    /// of the player's teams is inside the area. SKIRMISH_PLAYER_IS_OUTSIDE_AREA
    /// (`outside`) is its negation once the player and area exist.
    PlayerHasUnitsInArea {
        player: Side,
        area: String,
        outside: bool,
    },
    /// NAMED_DYING: the named unit exists and is effectively dead.
    NamedDying {
        unit: String,
    },
    /// NAMED_TOTALLY_DEAD: the name once existed and no object holds it now.
    NamedTotallyDead {
        unit: String,
    },
    /// NAMED_CREATED (evaluateNamedCreated, really "exists").
    NamedCreated {
        unit: String,
    },
    /// NAMED_SELECTED: the local player's selection holds the named unit.
    NamedSelected {
        unit: String,
    },
    /// TEAM_STATE_IS and TEAM_STATE_IS_NOT (`not`): an existing team's Team::m_state.
    TeamStateIs {
        team: String,
        state: String,
        not: bool,
    },
    /// PLAYER_LOST_OBJECT_TYPE: the living count fell since the last evaluation.
    PlayerLostObjectType {
        player: Side,
        types: String,
    },
    /// SUPPLY_SOURCE_SAFE: no enemy near the AI's supply center (held two seconds).
    SupplySourceSafe {
        player: Side,
        minimum: i32,
    },
    /// SKIRMISH_VALUE_IN_AREA: the build cost of the player's objects in the area.
    ValueInArea {
        player: Side,
        comparison: Comparison,
        money: i32,
        area: String,
    },
    /// PLAYER_HAS_COMPARISON_UNIT_TYPE_IN_TRIGGER_AREA.
    UnitTypeInArea {
        player: Side,
        comparison: Comparison,
        count: i32,
        types: String,
        area: String,
    },
    /// PLAYER_HAS_COMPARISON_UNIT_KIND_IN_TRIGGER_AREA: the player's living, not inert
    /// team members of the KindOf in the area (recounted every evaluation).
    UnitKindInArea {
        player: Side,
        comparison: Comparison,
        count: i32,
        kind: String,
        area: String,
    },
    /// PLAYER_ALL_DESTROYED: the player has no living objects but projectiles, inert
    /// things and mines (a missing player counts as destroyed).
    PlayerAllDestroyed {
        player: String,
    },
    /// SKIRMISH_UNOWNED_FACTION_UNIT_EXISTS: the neutral player's DISABLED_UNMANNED
    /// objects compared with `count`.
    UnownedFactionUnits {
        comparison: Comparison,
        count: i32,
    },
    /// BRIDGE_BROKEN and BRIDGE_REPAIRED: the bridge's damage state changed this
    /// frame, to rubble or away from it.
    BridgeChanged {
        bridge: String,
        broken: bool,
    },
    /// UNIT_EMPTIED (evaluateUnitHasEmptied): the unit held riders on the previous
    /// frame's check and holds none now.
    UnitEmptied {
        unit: String,
    },
    /// NAMED_HAS_FREE_CONTAINER_SLOTS: getContainCount below getContainMax.
    NamedHasFreeContainerSlots {
        unit: String,
    },
    /// PLAYER_EXCESS_POWER_COMPARE_VALUE: production minus consumption.
    ExcessPower {
        player: Side,
        comparison: Comparison,
        value: i32,
    },
    /// SKIRMISH_PLAYER_HAS_COMPARISON_GARRISONED: the player's garrisonable objects
    /// holding someone.
    Garrisoned {
        player: Side,
        comparison: Comparison,
        count: i32,
    },
    /// SKIRMISH_TECH_BUILDING_WITHIN_DISTANCE: a non-allied tech building within the
    /// area's radius plus `distance` (answered once, then cached).
    TechBuildingNear {
        player: Side,
        distance: f32,
        area: String,
    },
    /// SKIRMISH_SPECIAL_POWER_READY: a usable module of the power is ready.
    SpecialPowerReady {
        player: Side,
        power: String,
    },
    /// MUSIC_TRACK_HAS_COMPLETED: the playing track has finished `times` loops.
    MusicCompleted {
        track: String,
        times: i32,
    },
    /// MULTIPLAYER_ALLIED_VICTORY (`VictoryConditions::isLocalAlliedVictory`).
    LocalAlliedVictory,
    /// MULTIPLAYER_ALLIED_DEFEAT (`isLocalAlliedDefeat`).
    LocalAlliedDefeat,
    /// MULTIPLAYER_PLAYER_DEFEAT (`isLocalDefeat`).
    LocalDefeat,
    /// Any other condition: its internal name.
    Unported {
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    NoOp,
    /// MUSIC_SET_TRACK (doMusicTrackChange): stop the music, fading it out or not,
    /// and start the track.
    MusicSetTrack {
        track: String,
        fade_out: bool,
        fade_in: bool,
    },
    /// SET_TREE_SWAY (ScriptEngine::setSway): direction, sway and lean angles, frames
    /// per sway and randomness.
    SetTreeSway {
        direction: f32,
        intensity: f32,
        lean: f32,
        period: i32,
        randomness: f32,
    },
    SetRandomTimer {
        counter: String,
        low: f32,
        high: f32,
    },
    /// SET_RANDOM_TIMER: GameLogicRandomValue frames.
    SetRandomFrameTimer {
        counter: String,
        low: i32,
        high: i32,
    },
    /// NAMED_DAMAGE: UNRESISTABLE damage from no source.
    NamedDamage {
        unit: String,
        amount: i32,
    },
    /// NAMED_DELETE: GameLogic::destroyObject.
    NamedDelete {
        unit: String,
    },
    /// NAMED_KILL: Object::kill.
    NamedKill {
        unit: String,
    },
    /// CAMERA_FADE_ADD/SUBTRACT/SATURATE/MULTIPLY (ScriptEngine::setFade).
    CameraFade {
        kind: FadeKind,
        min: f32,
        max: f32,
        /// Frames to increase, hold and decrease.
        frames: [i32; 3],
    },
    /// TEAM_WANDER (doTeamWander): SET_WANDER, then aiWander from each member's
    /// closest waypoint on the path.
    TeamWander {
        team: String,
        path: String,
    },
    /// A client setting from the scripts (see `Presentation`).
    SetPresentation {
        setting: Setting,
    },
    /// NAMED_USE_COMMANDBUTTON_ABILITY_AT_WAYPOINT
    /// (doNamedUseCommandButtonAbilityAtWaypoint): the unit's command set button of
    /// the name, at the waypoint.
    NamedUseCommandButtonAtWaypoint {
        unit: String,
        ability: String,
        waypoint: String,
    },
    /// PLAYER_SET_RANKLEVELLIMIT (doMapSetRankLevelLimit): GameLogic's rank level
    /// limit, at least 1.
    SetRankLevelLimit {
        level: i32,
    },
    /// TEAM_PANIC (doTeamPanic): SET_PANIC, then aiPanic from each member's closest
    /// waypoint on the path.
    TeamPanic {
        team: String,
        path: String,
    },
    /// SET_CAVE_INDEX (doSetCaveIndex): no stock template has a CaveContain, so
    /// `findCave` finds nothing and the action does nothing.
    SetCaveIndex {
        cave: String,
        index: i32,
    },
    /// PLAY_SOUND_EFFECT (doPlaySoundEffect).
    PlaySound {
        sound: String,
    },
    /// AUDIO_OVERRIDE_VOLUME_TYPE / AUDIO_RESTORE_VOLUME_TYPE /
    /// AUDIO_RESTORE_VOLUME_ALL_TYPE (doSoundOverrideVolume), volume in percent.
    AudioVolume {
        event: String,
        percent: f32,
    },
    /// NAMED_SET_REPULSOR / TEAM_SET_REPULSOR: the REPULSOR status flag.
    NamedSetRepulsor {
        unit: String,
        on: bool,
    },
    TeamSetRepulsor {
        team: String,
        on: bool,
    },
    /// TEAM_SET_OVERRIDE_RELATION_TO_TEAM: Team::setOverrideTeamRelationship.
    TeamSetOverrideRelationToTeam {
        team: String,
        other: String,
        relation: crate::players::Relationship,
    },
    /// TEAM_SET_ATTITUDE: AIGroup::setAttitude for every member.
    TeamSetAttitude {
        team: String,
        attitude: i32,
    },
    /// TEAM_STOP_SEQUENTIAL_SCRIPT: removeAllSequentialScripts.
    TeamStopSequential {
        team: String,
    },
    /// RECRUIT_TEAM: AIPlayer::recruitSpecificAITeam.
    RecruitTeam {
        team: String,
        radius: f32,
    },
    /// SKIRMISH_WAIT_FOR_COMMANDBUTTON_AVAILABLE_ALL and _PARTIAL: a sequential step
    /// that holds until every (`all`) or any team member the button applies to has
    /// it ready.
    WaitForCommandButtonAll {
        team: String,
        button: String,
        all: bool,
    },
    /// AI_PLAYER_BUILD_TYPE_NEAREST_TEAM: AIPlayer::buildSpecificBuildingNearestTeam.
    BuildNearestTeam {
        player: Side,
        object: String,
        team: String,
    },

    TeamStop {
        team: String,
        disband: bool,
    },
    /// TEAM_ATTACK_AREA: groupAttackArea.
    TeamAttackArea {
        team: String,
        area: String,
    },
    /// TEAM_AVAILABLE_FOR_RECRUITMENT: Team::setRecruitable.
    TeamRecruitable {
        team: String,
        recruitable: bool,
    },
    /// TEAM_PARTIAL_USE_COMMANDBUTTON: the first `percentage` of the members the
    /// button is valid for press it.
    TeamPartialUseCommandButton {
        percentage: f32,
        team: String,
        ability: String,
    },
    /// TEAM_CAPTURE_NEAREST_UNOWNED_FACTION_UNIT: groupEnter the closest unmanned
    /// non-own object.
    TeamCaptureNearestUnmanned {
        team: String,
    },
    /// TEAM_INCREASE_PRIORITY / TEAM_DECREASE_PRIORITY.
    TeamPriority {
        team: String,
        success: bool,
    },
    TeamMerge {
        source: String,
        target: String,
    },
    TeamGarrisonNearest {
        team: String,
    },
    TeamMoveTowardsNearest {
        team: String,
        types: String,
        area: String,
    },
    SellEverything {
        player: String,
    },
    SetFlag {
        flag: String,
        value: bool,
    },
    SetCounter {
        counter: String,
        value: i32,
    },
    /// INCREMENT_COUNTER (positive) / DECREMENT_COUNTER (negative).
    AddCounter {
        counter: String,
        value: i32,
    },
    /// SET_TIMER: frames.
    SetTimer {
        counter: String,
        frames: i32,
    },
    /// SET_MILLISECOND_TIMER: seconds, rounded up to frames.
    SetSecondsTimer {
        counter: String,
        seconds: f32,
    },
    StopTimer {
        counter: String,
    },
    RestartTimer {
        counter: String,
    },
    Enable {
        name: String,
    },
    Disable {
        name: String,
    },
    Call {
        name: String,
    },
    /// OBJECTLIST_ADDOBJECTTYPE / OBJECTLIST_REMOVEOBJECTTYPE
    /// (doObjectTypeListMaintenance: a list left empty is dropped).
    AddObjectType {
        list: String,
        object: String,
        #[serde(default)]
        remove: bool,
    },
    /// NAMED_ADD_SPECIAL_POWER_COUNTDOWN: the module's ready frame moves by the seconds.
    NamedAddSpecialPowerCountdown {
        unit: String,
        power: String,
        seconds: i32,
    },
    /// PLAYER_ADD_SKILLPOINTS (Player::addSkillPoints).
    AddSkillPoints {
        player: Side,
        points: i32,
    },
    /// TEAM_REMOVE_OVERRIDE_RELATION_TO_TEAM.
    TeamRemoveOverrideRelationToTeam {
        team: String,
        other: String,
    },
    /// NAMED_RECEIVE_UPGRADE (Object::giveUpgrade).
    NamedReceiveUpgrade {
        unit: String,
        upgrade: String,
    },
    /// PLAYER_ENABLE_FACTORIES / PLAYER_DISABLE_FACTORIES (Player::setObjectsEnabled:
    /// the team members of the template get OBJECT_STATUS_SCRIPT_DISABLED).
    PlayerObjectsEnabled {
        player: Side,
        object: String,
        enabled: bool,
    },
    /// QUICKVICTORY: the game ends victorious on the next frame, with no window.
    QuickVictory,
    /// TEAM_SPIN_FOR_FRAMECOUNT: the team's sequential script waits the frames.
    TeamSpinForFrames {
        team: String,
        frames: i32,
    },
    /// UNIT_GUARD_FOR_FRAMECOUNT: the unit guards its position and its sequential
    /// script waits the frames.
    UnitGuardForFrames {
        unit: String,
        frames: i32,
    },
    /// PLAYER_GARRISON_ALL_BUILDINGS (Player::garrisonAllUnits).
    PlayerGarrisonAll {
        player: Side,
    },
    /// TEAM_ALL_USE_COMMANDBUTTON_ON_NAMED.
    TeamAllUseCommandButtonOnNamed {
        team: String,
        ability: String,
        unit: String,
    },
    /// TEAM_ALL_USE_COMMANDBUTTON_ON_NEAREST_ENEMY_UNIT, _GARRISONED_BUILDING,
    /// _KINDOF, _ENEMY_BUILDING and _ENEMY_BUILDING_CLASS.
    TeamUseCommandButtonOnNearestEnemy {
        team: String,
        ability: String,
        filter: EnemyFilter,
    },
    /// NAMED_FIRE_WEAPON_FOLLOWING_WAYPOINT_PATH.
    NamedFireWeaponFollowingPath {
        unit: String,
        path: String,
    },
    /// SKIRMISH_ATTACK_NEAREST_GROUP_WITH_VALUE with a GREATER(_EQUAL) comparison.
    AttackNearestValue {
        team: String,
        value: i32,
    },
    /// SKIRMISH_PERFORM_COMMANDBUTTON_ON_MOST_VALUABLE_OBJECT.
    CommandButtonOnMostValuable {
        team: String,
        ability: String,
        range: f32,
    },
    BuildTeam {
        team: String,
    },
    /// TEAM_GUARD_AREA: the team guards a (skirmish-qualified) trigger area.
    TeamGuardArea {
        team: String,
        area: String,
    },
    /// TEAM_EXECUTE_SEQUENTIAL_SCRIPT (loops 0) / _LOOPING (count - 1; -1 forever).
    TeamSequentialScript {
        team: String,
        script: String,
        loops: i32,
    },
    /// TEAM_LOAD_TRANSPORTS: only a team without passengers or transports is ported.
    TeamLoadTransports {
        team: String,
    },
    /// SKIRMISH_MOVE_TO_APPROACH_PATH: the closest waypoint labeled `path` plus the
    /// enemy's start (1-based).
    MoveToApproachPath {
        team: String,
        path: String,
    },
    /// SKIRMISH_FOLLOW_APPROACH_PATH from the same waypoint, as a team or not.
    FollowApproachPath {
        team: String,
        path: String,
        as_team: bool,
    },
    /// TEAM_HUNT.
    TeamHunt {
        team: String,
    },
    /// TEAM_FOLLOW_WAYPOINTS(_EXACT) (doTeamFollowWaypoints(Exact)): from the
    /// waypoint of the path closest to the team's center, as a team or as individuals.
    TeamFollowWaypoints {
        team: String,
        path: String,
        as_team: bool,
        #[serde(default)]
        exact: bool,
    },
    /// NAMED_FOLLOW_WAYPOINTS(_EXACT) (doNamedFollowWaypoints(Exact)).
    NamedFollowWaypoints {
        unit: String,
        path: String,
        #[serde(default)]
        exact: bool,
    },
    /// TEAM_TRANSFER_TO_PLAYER (doTransferTeamToPlayer): the team's prototype changes
    /// controlling player.
    TransferTeam {
        team: String,
        player: Side,
    },
    /// CREATE_OBJECT (doCreateObject, unnamed) and UNIT_SPAWN_NAMED_LOCATION_ORIENTATION
    /// (named): a new object on the team.
    CreateObject {
        #[serde(default)]
        unit: String,
        template: String,
        team: String,
        position: [f32; 3],
        angle: f32,
    },
    /// PLAYER_SET_OVERRIDE_RELATION_TO_TEAM / PLAYER_REMOVE_OVERRIDE_RELATION_TO_TEAM
    /// (`None`): Player::setTeamRelationship / removeTeamRelationship.
    PlayerTeamRelation {
        player: String,
        team: String,
        relation: Option<crate::players::Relationship>,
    },
    /// TEAM_SET_OVERRIDE_RELATION_TO_PLAYER / TEAM_REMOVE_OVERRIDE_RELATION_TO_PLAYER
    /// (`None`): Team::setOverridePlayerRelationship / removeOverridePlayerRelationship.
    TeamPlayerRelation {
        team: String,
        player: String,
        relation: Option<crate::players::Relationship>,
    },
    /// PLAYER_SET_MONEY (doSetMoney).
    SetMoney {
        player: Side,
        amount: i32,
    },
    /// TEAM_ATTACK_NAMED (doTeamAttackNamed): groupAttackObject without a shot limit.
    TeamAttackNamed {
        team: String,
        unit: String,
    },
    /// TEAM_GARRISON_SPECIFIC_BUILDING (doTeamGarrisonSpecificBuilding): the team's
    /// group enters the named structure.
    TeamGarrisonBuilding {
        team: String,
        building: String,
    },
    /// TEAM_GUARD_FOR_FRAMECOUNT (doTeamIdleForFramecount): the team idles and its
    /// sequence waits the frames.
    TeamIdleForFrames {
        team: String,
        frames: i32,
    },
    /// TEAM_WAIT_FOR_NOT_CONTAINED_ALL / _PARTIAL: a sequence step held while all
    /// (some) members are contained; nothing elsewhere.
    WaitForNotContained {
        team: String,
        all: bool,
    },
    /// NAMED_USE_COMMANDBUTTON_ABILITY (doNamedUseCommandButtonAbility).
    NamedUseCommandButton {
        unit: String,
        ability: String,
    },
    /// NAMED_USE_COMMANDBUTTON_ABILITY_ON_NAMED
    /// (doNamedUseCommandButtonAbilityOnNamed): each button of the unit's command set
    /// with the name, pressed at the target.
    NamedUseCommandButtonOnNamed {
        unit: String,
        ability: String,
        target: String,
    },
    /// NAMED_CUSTOM_COLOR (Object::setCustomIndicatorColor; 0 removes it).
    NamedCustomColor {
        unit: String,
        color: i32,
    },
    /// OBJECT/TEAM/RADAR_CREATE_EVENT (`Radar::createEvent` of the RadarEventType) at
    /// the unit, the team's first member or the coordinate.
    RadarEvent {
        at: RadarAt,
        kind: i32,
    },
    /// SCREEN_SHAKE (doScreenShake): `View::shake` of the CameraShakeType at the view.
    ScreenShake {
        intensity: i32,
    },
    /// DISABLE_INPUT / ENABLE_INPUT (`InGameUI::setInputEnabled`).
    Input {
        enabled: bool,
    },
    /// COMMANDBAR_REMOVE_BUTTON_OBJECTTYPE (`None` slot) and
    /// COMMANDBAR_ADD_BUTTON_OBJECTTYPE_SLOT: `GameLogic::setControlBarOverride` of
    /// the template's command set.
    CommandBarButton {
        button: String,
        template: String,
        slot: Option<i32>,
    },
    /// PLAY_SOUND_EFFECT_AT (doPlaySoundEffectAt): a logical sound for the local player
    /// at the waypoint.
    PlaySoundAt {
        sound: String,
        waypoint: String,
    },
    /// NAMED_FLASH(_WHITE) and TEAM_FLASH(_WHITE) (doNamedFlash, doTeamFlash).
    Flash {
        target: String,
        team: bool,
        seconds: i32,
        white: bool,
    },
    /// NAMED_HUNT (doNamedHunt): the normal locomotor set, then aiHunt.
    NamedHunt {
        unit: String,
    },
    /// TEAM_KILL (Team::killTeam).
    TeamKill {
        team: String,
    },
    /// IDLE_ALL_UNITS (doIdleAllPlayerUnits for every human player).
    IdleAllUnits,
    /// NAMED_SET_SPECIAL_POWER_COUNTDOWN (doNamedSetSpecialPowerCountdown).
    NamedSetSpecialPowerCountdown {
        unit: String,
        power: String,
        seconds: i32,
    },
    /// NAMED_FIRE_SPECIAL_POWER_AT_WAYPOINT (doNamedFireSpecialPowerAtWaypoint).
    NamedFireSpecialPowerAtWaypoint {
        unit: String,
        power: String,
        waypoint: String,
    },
    /// PLAYER_RELATES_PLAYER (updatePlayerRelationTowardPlayer).
    PlayerRelatesPlayer {
        player: Side,
        other: Side,
        relation: crate::players::Relationship,
    },
    /// PLAYER_GRANT_SCIENCE (doPlayerGrantScience).
    GrantScience {
        player: Side,
        science: String,
    },
    /// PLAYER_SCIENCE_AVAILABILITY (doPlayerSetScienceAvailability).
    ScienceAvailability {
        player: Side,
        science: String,
        availability: String,
    },
    /// MOVE_TEAM_TO (doMoveToWaypoint): groupMoveToPosition to the waypoint.
    TeamMoveTo {
        team: String,
        waypoint: String,
    },
    /// MOVE_NAMED_UNIT_TO (doNamedMoveToWaypoint).
    NamedMoveTo {
        unit: String,
        waypoint: String,
    },
    /// NAMED_ATTACK_NAMED (doNamedAttack): a forced attack without a shot limit.
    NamedAttackNamed {
        unit: String,
        victim: String,
    },
    /// NAMED_SET_HELD (doNamedSetHeld): DISABLED_HELD forever, or cleared.
    NamedSetHeld {
        unit: String,
        held: bool,
    },
    /// TEAM_GUARD (doTeamGuard): each AI member guards where it stands.
    TeamGuard {
        team: String,
    },
    /// TEAM_GUARD_POSITION (doTeamGuardPosition).
    TeamGuardPosition {
        team: String,
        waypoint: String,
    },
    /// TEAM_DELETE and TEAM_DELETE_LIVING (`living`: Team::deleteTeam ignoring
    /// the effectively dead).
    TeamDelete {
        team: String,
        living: bool,
    },
    /// TEAM_SET_STATE (doSetTeamState).
    TeamSetState {
        team: String,
        state: String,
    },
    /// NAMED_FACE_NAMED, NAMED_FACE_WAYPOINT, TEAM_FACE_NAMED and TEAM_FACE_WAYPOINT
    /// (doNamedFace*, doTeamFace*): the unit or each team member with an AI turns
    /// to the named object or the waypoint (`waypoint`).
    Face {
        who: String,
        team: bool,
        at: String,
        waypoint: bool,
    },
    /// NAMED_STOP/START_SPECIAL_POWER_COUNTDOWN (SpecialPowerModule::pauseCountdown).
    NamedPauseSpecialPower {
        unit: String,
        power: String,
        pause: bool,
    },
    /// ADD_TO_MSEC_TIMER and SUB_FROM_MSEC_TIMER (ScriptEngine::adjustTimer):
    /// seconds as frames, rounded up, added to or (`add` false) taken from the
    /// counter.
    AdjustSecondsTimer {
        counter: String,
        seconds: f32,
        add: bool,
    },
    /// UNIT_IDLE_FOR_FRAMECOUNT (doUnitIdleForFramecount): the unit idles and its
    /// sequential script waits.
    UnitIdleForFrames {
        unit: String,
        frames: i32,
    },
    /// TEAM_GUARD_OBJECT (groupGuardObject, GUARDMODE_NORMAL).
    TeamGuardObject {
        team: String,
        unit: String,
    },
    /// SET_BASE_CONSTRUCTION_SPEED (AIPlayer::setTeamDelaySeconds).
    TeamDelaySeconds {
        player: Side,
        seconds: i32,
    },
    /// NAMED_USE_COMMANDBUTTON_ABILITY_USING_WAYPOINT_PATH
    /// (Object::doCommandButtonUsingWaypoints from the path's closest waypoint).
    NamedUseCommandButtonOnPath {
        unit: String,
        ability: String,
        path: String,
    },
    /// NAMED_EXIT_BUILDING and TEAM_EXIT_ALL_BUILDINGS (aiExit of what holds the
    /// unit or each team member).
    ExitBuilding {
        who: String,
        team: bool,
    },
    /// PLAYER_EXIT_ALL_BUILDINGS (Player::ungarrisonAllUnits).
    PlayerExitAllBuildings {
        player: Side,
    },
    /// NAMED_GUARD (doNamedGuard): guard where the unit stands.
    NamedGuard {
        unit: String,
    },
    /// SET_DEFAULT_ATTACK_PRIORITY (ScriptEngine::setPriorityDefault).
    SetDefaultAttackPriority {
        set: String,
        priority: i32,
    },
    /// NAMED_FIRE_SPECIAL_POWER_AT_NAMED (doSpecialPowerAtObject, fired by script).
    NamedFireSpecialPowerAtNamed {
        unit: String,
        power: String,
        target: String,
    },
    /// PLAYER_PURCHASE_SCIENCE (Player::attemptToPurchaseScience).
    PlayerPurchaseScience {
        player: Side,
        science: String,
    },
    /// WATER_CHANGE_HEIGHT (`setWaterHeight` with 999999.9 damage) and
    /// WATER_CHANGE_HEIGHT_OVER_TIME (`changeWaterHeightOverTime`; `seconds` None).
    WaterChangeHeight {
        water: String,
        height: f32,
        seconds: Option<f32>,
        damage: f32,
    },
    /// PLAYER_REPAIR_NAMED_STRUCTURE (Player::repairStructure): the AI player's
    /// repair queue.
    PlayerRepairStructure {
        player: Side,
        structure: String,
    },
    /// RADAR_DISABLE and RADAR_ENABLE (`Radar::hide`).
    RadarHidden {
        hidden: bool,
    },
    /// REFRESH_RADAR (`Radar::refreshTerrain`).
    RefreshRadar,
    /// SOUND_PLAY_NAMED (doSoundPlayFromNamed): the event on the unit.
    SoundPlayNamed {
        sound: String,
        unit: String,
    },
    /// SUSPEND_BACKGROUND_SOUNDS and RESUME_BACKGROUND_SOUNDS (`pauseAudio` and
    /// `resumeAudio` of AudioAffect_Sound).
    SuspendSounds {
        suspend: bool,
    },
    /// CAMEO_FLASH (doCameoFlash): the command button flashes for the seconds.
    CameoFlash {
        button: String,
        seconds: i32,
    },
    /// RESUME_SUPPLY_TRUCKING (doResumeSupplyTruckingForIdleUnits): human players'
    /// idle supply trucks want to gather again.
    ResumeSupplyTrucking,
    /// Calls without effect in a release build: DEBUG_MESSAGE_BOX and DEBUG_STRING
    /// (no script debugger DLL), SOUND_AMBIENT_PAUSE and SOUND_AMBIENT_RESUME
    /// (MilesAudioManager::pauseAmbient is empty).
    NoEffect,
    /// MAP_SWITCH_BORDER (doBorderSwitch, TerrainLogic::setActiveBoundary).
    MapSwitchBorder {
        index: i32,
    },
    /// PLAYER_TRANSFER_OWNERSHIP_PLAYER (Player::transferAssetsFromThat): every
    /// object and all the money of `from` go to `to`.
    PlayerTransferOwnership {
        from: Side,
        to: Side,
    },
    /// SET_TRAIN_HELD (RailroadBehavior::setHeld).
    SetTrainHeld {
        unit: String,
        held: bool,
    },
    /// NAMED_SET_UNMANNED_STATUS and TEAM_SET_UNMANNED_STATUS: DISABLED_UNMANNED,
    /// deselected, on the neutral player's team.
    SetUnmanned {
        target: String,
        team: bool,
    },
    /// DELETE_ALL_UNMANNED: every DISABLED_UNMANNED object is destroyed.
    DeleteAllUnmanned,
    /// PLAYER_ADD_RANKLEVEL (doPlayerAddRankLevels).
    AddRankLevel {
        player: Side,
        delta: i32,
    },
    /// NAMED_SET_EVAC_LEFT_OR_RIGHT (ContainModuleInterface::setEvacDisposition).
    NamedSetEvacDisposition {
        unit: String,
        disposition: i32,
    },
    /// NAMED_SET_STOPPING_DISTANCE and SET_STOPPING_DISTANCE (the team's):
    /// Locomotor::setCloseEnoughDist of at least 0.5.
    SetStoppingDistance {
        target: String,
        team: bool,
        distance: f32,
    },
    /// UNIT_DESTROY_ALL_CONTAINED (doDestroyAllContained): every rider is killed.
    DestroyAllContained {
        unit: String,
    },
    /// DAMAGE_MEMBERS_OF_TEAM (Team::damageTeamMembers): UNRESISTABLE damage, or a
    /// kill when negative.
    DamageTeamMembers {
        team: String,
        amount: f32,
    },
    /// NAMED_SET_BOOBYTRAPPED (doNamedSetBoobytrapped).
    NamedSetBoobyTrapped {
        template: String,
        unit: String,
    },
    /// TEAM_REMOVE_ALL_OVERRIDE_RELATIONS.
    TeamRemoveAllOverrideRelations {
        team: String,
    },
    /// NAMED_GARRISON_NEAREST_BUILDING (doUnitGarrisonNearestBuilding).
    NamedGarrisonNearest {
        unit: String,
    },
    /// UNIT_MOVE_TOWARDS_NEAREST_OBJECT_TYPE (doMoveUnitTowardsNearest).
    UnitMoveTowardsNearest {
        unit: String,
        types: String,
        area: String,
    },
    /// TEAM_GUARD_SUPPLY_CENTER (AIPlayer::guardSupplyCenter).
    TeamGuardSupplyCenter {
        team: String,
        supplies: i32,
    },
    /// NAMED_GARRISON_SPECIFIC_BUILDING (doUnitGarrisonSpecificBuilding).
    NamedGarrisonBuilding {
        unit: String,
        building: String,
    },
    /// NAMED_ATTACK_AREA (doNamedAttackArea).
    NamedAttackArea {
        unit: String,
        area: String,
    },
    /// NAMED_STOP (doNamedStop: aiIdle).
    NamedStop {
        unit: String,
    },
    /// EXIT_SPECIFIC_BUILDING (doExitSpecificBuilding).
    ExitSpecificBuilding {
        building: String,
    },
    /// SCRIPTING_OVERRIDE_HULK_LIFETIME (doOverrideHulkLifetime): below zero turns
    /// the override off.
    HulkLifetime {
        seconds: f32,
    },
    /// NAMED_SET_TOPPLE_DIRECTION (ScriptEngine::setToppleDirection).
    NamedToppleDirection {
        unit: String,
        direction: [f32; 3],
    },
    /// ENABLE_SCORING and DISABLE_SCORING (GameLogic::enableScoring).
    Scoring {
        enabled: bool,
    },
    /// TEAM_SET_BOOBYTRAPPED (doTeamSetBoobytrapped).
    TeamSetBoobyTrapped {
        template: String,
        team: String,
    },
    /// TEAM_USE_COMMANDBUTTON_ABILITY_ON_NAMED (groupDoCommandButtonAtObject).
    TeamUseCommandButtonOnNamed {
        team: String,
        ability: String,
        target: String,
    },
    /// TEAM_WANDER_IN_PLACE (doTeamWanderInPlace).
    TeamWanderInPlace {
        team: String,
    },
    /// PLAYER_SELECT_SKILLSET (doAffectPlayerSkillset, one-based).
    PlayerSelectSkillset {
        player: Side,
        skillset: i32,
    },
    /// CREATE_NAMED_ON_TEAM_AT_WAYPOINT (createUnitOnTeamAt): a new object of the
    /// template on the team (created and activated when missing), at the waypoint,
    /// taking the name unless a living object holds it.
    CreateNamedOnTeam {
        unit: String,
        template: String,
        team: String,
        waypoint: String,
    },
    /// CREATE_REINFORCEMENT_TEAM (doCreateReinforcements).
    CreateReinforcementTeam {
        team: String,
        waypoint: String,
    },
    /// MOVE_CAMERA_TO (doMoveCameraTo): seconds, stutter, ease in and ease out.
    MoveCameraTo {
        waypoint: String,
        seconds: f32,
        stutter: f32,
        ease_in: f32,
        ease_out: f32,
    },
    /// CAMERA_ADD_SHAKER_AT (doC3CameraShake): amplitude in degrees, duration in
    /// seconds and radius, at the waypoint.
    CameraShakerAt {
        waypoint: String,
        amplitude: f32,
        seconds: f32,
        radius: f32,
    },
    /// CAMERA_MOTION_BLUR_JUMP (doCameraMotionBlurJump).
    CameraMotionBlurJump {
        waypoint: String,
        saturate: bool,
    },
    /// CAMERA_MOD_LOOK_TOWARD (doModCameraLookToward).
    CameraLookToward {
        waypoint: String,
    },
    /// MOVE_CAMERA_ALONG_WAYPOINT_PATH, following link zero.
    MoveCameraAlongPath {
        waypoint: String,
        seconds: f32,
        stutter: f32,
        ease_in: f32,
        ease_out: f32,
    },
    /// SETUP_CAMERA, resolving both waypoints before changing the view.
    SetupCamera {
        waypoint: String,
        look_toward: String,
        zoom: f32,
        pitch: f32,
    },
    /// RESET_CAMERA.
    ResetCamera {
        waypoint: String,
        seconds: f32,
        ease_in: f32,
        ease_out: f32,
    },
    /// CAMERA_MOD_FINAL_LOOK_TOWARD.
    CameraFinalLookToward {
        waypoint: String,
    },
    /// CAMERA_LOOK_TOWARD_WAYPOINT.
    CameraRotateToward {
        waypoint: String,
        seconds: f32,
        ease_in: f32,
        ease_out: f32,
        reverse: bool,
    },
    /// CAMERA_LOOK_TOWARD_OBJECT.
    CameraLookTowardObject {
        unit: String,
        seconds: f32,
        hold: f32,
        ease_in: f32,
        ease_out: f32,
    },
    /// CAMERA_FOLLOW_NAMED / CAMERA_TETHER_NAMED. None selects follow; Some is
    /// tether's play value (slow centering speed inside one partition cell).
    CameraLock {
        unit: String,
        snap: bool,
        tether: Option<f32>,
    },
    /// Camera calls without named map/object arguments; durations are milliseconds.
    Camera {
        request: CameraRequest,
    },
    /// CAMERA_ENABLE_SLAVE_MODE: the named object's bone drives the camera.
    CameraSlave {
        unit: String,
        bone: String,
    },
    /// MAP_REVEAL_ALL_PERM (doRevealMapEntirePermanently): for the named player, or
    /// with none for every human player.
    MapRevealAllPermanently {
        player: String,
    },
    /// MAP_REVEAL_ALL / MAP_REVEAL_ALL_UNDO_PERM / MAP_SHROUD_ALL
    /// (`doRevealMapEntire`, `doRevealMapEntirePermanently(FALSE)`,
    /// `doShroudMapEntire`), for the named or every human player.
    MapEntire {
        player: String,
        change: MapChange,
    },
    /// MAP_REVEAL_AT_WAYPOINT / MAP_SHROUD_AT_WAYPOINT (`doRevealMapAtWaypoint`,
    /// `doShroudMapAtWaypoint`): a quick look or a dollop of shroud.
    MapAtWaypoint {
        waypoint: String,
        radius: f32,
        player: String,
        shroud: bool,
    },
    /// MAP_REVEAL_PERMANENTLY_AT_WAYPOINT (`createNamedMapReveal`, `doNamedMapReveal`).
    MapRevealNamed {
        waypoint: String,
        radius: f32,
        player: String,
        name: String,
    },
    /// MAP_UNDO_REVEAL_PERMANENTLY_AT_WAYPOINT (`undoNamedMapReveal`,
    /// `removeNamedMapReveal`).
    MapUndoRevealNamed {
        name: String,
    },
    /// NAMED_EXIT_ALL (doNamedExitAll): aiEvacuate.
    NamedExitAll {
        unit: String,
    },
    /// TEAM_GUARD_IN_TUNNEL_NETWORK.
    TeamGuardInTunnelNetwork {
        team: String,
    },
    /// TEAM_ENTER_NAMED: groupEnter into the named unit.
    TeamEnterNamed {
        team: String,
        unit: String,
    },
    /// TEAM_EXIT_ALL: groupEvacuate.
    TeamExitAll {
        team: String,
    },
    /// TEAM_USE_COMMANDBUTTON_ABILITY: groupDoCommandButton.
    TeamUseCommandButton {
        team: String,
        ability: String,
    },
    /// TEAM_ALL_USE_COMMANDBUTTON_ON_NEAREST_OBJECTTYPE:
    /// doTeamUseCommandButtonOnNearestObjectType.
    TeamUseCommandButtonOnNearestType {
        team: String,
        ability: String,
        object_type: String,
    },
    /// TEAM_HUNT_WITH_COMMAND_BUTTON: CommandButtonHuntUpdate's hunt with the button.
    TeamHuntWithButton {
        team: String,
        ability: String,
    },
    /// WAREHOUSE_SET_VALUE on the named warehouse.
    WarehouseSetValue {
        warehouse: String,
        cash: i32,
    },
    /// SKIRMISH_BUILD_BUILDING on the current player.
    BuildBuilding {
        template: String,
    },
    /// SKIRMISH_BUILD_BASE_DEFENSE_FRONT / _FLANK on the current player.
    BuildBaseDefense {
        flank: bool,
    },
    /// SKIRMISH_BUILD_STRUCTURE_FRONT / _FLANK on the current player.
    BuildBaseStructure {
        template: String,
        flank: bool,
    },
    /// SET_ATTACK_PRIORITY_THING: a template or object-type list's priority in a set.
    SetAttackPriorityThing {
        set: String,
        types: String,
        priority: i32,
    },
    /// TEAM_APPLY_ATTACK_PRIORITY_SET.
    TeamApplyAttackPrioritySet {
        team: String,
        set: String,
    },
    /// AI_PLAYER_BUILD_UPGRADE.
    BuildUpgrade {
        player: Side,
        upgrade: String,
    },
    /// PLAYER_SET_RANKLEVEL (`Player::setRankLevel`).
    SetRankLevel {
        player: Side,
        level: i32,
    },
    /// PLAYER_GIVE_MONEY: a deposit, or a withdrawal of at most the player's money.
    GiveMoney {
        player: Side,
        amount: i32,
    },
    /// SKIRMISH_FIRE_SPECIAL_POWER_AT_MOST_COST.
    FireSpecialPowerAtMostCost {
        player: Side,
        power: String,
    },
    /// AI_PLAYER_BUILD_SUPPLY_CENTER.
    BuildSupplyCenter {
        player: Side,
        template: String,
        cash: i32,
    },
    /// PLAYER_ENABLE_BASE_CONSTRUCTION / PLAYER_DISABLE_BASE_CONSTRUCTION.
    BaseConstruction {
        player: Side,
        enabled: bool,
    },
    /// PLAYER_ENABLE_UNIT_CONSTRUCTION / PLAYER_DISABLE_UNIT_CONSTRUCTION.
    UnitConstruction {
        player: Side,
        enabled: bool,
    },
    /// DRAW_SKYBOX_BEGIN / DRAW_SKYBOX_END: doSkyBoxSet.
    /// FREEZE_TIME / UNFREEZE_TIME (`ScriptEngine::doFreezeTime`, `doUnfreezeTime`).
    FreezeTime {
        frozen: bool,
    },
    /// CAMERA_MOD_FREEZE_TIME (`W3DView::cameraModFreezeTime`).
    CameraFreezeTime,
    DrawSkyBox {
        draw: bool,
    },
    /// RADAR_FORCE_ENABLE / RADAR_REVERT_TO_NORMAL: doRadarForceEnable,
    /// doRadarRevertNormal (`Radar::forceOn`).
    RadarForce {
        on: bool,
    },
    /// ENABLE_OBJECT_SOUND / DISABLE_OBJECT_SOUND (doEnableObjectSound): the named
    /// object's drawable `enableAmbientSoundFromScript`.
    ObjectSound {
        unit: String,
        enable: bool,
    },
    /// SPEECH_PLAY (doPlayDialog): a dialog event the client plays.
    SpeechPlay {
        dialog: String,
        overlap: bool,
    },
    /// VICTORY, DEFEAT and LOCALDEFEAT (doVictory, doDefeat, doLocalDefeat).
    EndGame {
        outcome: Outcome,
    },
    /// SHOW_MILITARY_CAPTION, DISPLAY_TEXT and INGAME_POPUP_MESSAGE: an InGameUI
    /// request for the client.
    Ui {
        request: UiRequest,
    },
    /// NAMED_SET_EMOTICON and TEAM_SET_EMOTICON: `(Int)(seconds * 30)` frames.
    NamedEmoticon {
        unit: String,
        emoticon: String,
        seconds: f32,
    },
    TeamEmoticon {
        team: String,
        emoticon: String,
        seconds: f32,
    },
    /// OBJECT_FORCE_SELECT: the team's member of the template with the lowest ID.
    ForceSelect {
        team: String,
        template: String,
        center: bool,
        sound: String,
    },
    /// DISPLAY_COUNTDOWN_TIMER / DISPLAY_COUNTER (`addNamedTimer`): the counter's
    /// value under the text label, as minutes and seconds or a count.
    ShowNamedTimer {
        counter: String,
        text: String,
        countdown: bool,
    },
    /// HIDE_COUNTDOWN_TIMER / HIDE_COUNTER (`removeNamedTimer`).
    HideNamedTimer {
        counter: String,
    },
    /// ENABLE/DISABLE_COUNTDOWN_TIMER_DISPLAY (`showNamedTimerDisplay`).
    NamedTimerDisplay {
        on: bool,
    },
    /// PLAYER_EXCLUDE_FROM_SCORE_SCREEN (Player::setListInScoreScreen(FALSE)).
    ExcludeFromScoreScreen {
        player: Side,
    },
    /// UNIT_/TEAM_AFFECT_OBJECT_PANEL_FLAGS (changeObjectPanelFlagForSingleObject):
    /// one of TheObjectFlagsNames on the unit or every team member.
    ObjectPanelFlag {
        target: String,
        team: bool,
        flag: String,
        on: bool,
    },
    /// OBJECT_ALLOW_BONUSES (doEnableOrDisableObjectDifficultyBonuses).
    AllowBonuses {
        on: bool,
    },
    /// PLAYER_AFFECT_RECEIVING_EXPERIENCE (Player::setSkillPointsModifier).
    SkillPointsModifier {
        player: Side,
        modifier: f32,
    },
    /// NAMED_SET_ATTITUDE (updateNamedSetAttitude).
    NamedSetAttitude {
        unit: String,
        attitude: i32,
    },
    /// PLAYER_HUNT (Player::setUnitsShouldHunt(TRUE, CMD_FROM_SCRIPT)).
    PlayerHunt {
        player: Side,
    },
    /// PLAYER_KILL (Player::killPlayer).
    PlayerKill {
        player: Side,
    },
    /// NAMED_HIDE/SHOW_SPECIAL_POWER_DISPLAY (InGameUI's
    /// hide/showObjectSuperweaponDisplayByScript).
    NamedSpecialPowerDisplay {
        unit: String,
        show: bool,
    },
    /// SOUND_REMOVE_TYPE (removeAudioEvent) and SOUND_REMOVE_ALL_DISABLED
    /// (removeDisabledEvents, None).
    AudioRemove {
        event: Option<String>,
    },
    /// TEAM_USE_COMMANDBUTTON_ABILITY_AT_WAYPOINT (groupDoCommandButtonAtPosition).
    TeamUseCommandButtonAtWaypoint {
        team: String,
        ability: String,
        waypoint: String,
    },
    /// UNIT_EXECUTE_SEQUENTIAL_SCRIPT(_LOOPING) (doUnitStartSequentialScript).
    UnitSequentialScript {
        unit: String,
        script: String,
        loops: i32,
    },
    /// UNIT_STOP_SEQUENTIAL_SCRIPT.
    UnitStopSequential {
        unit: String,
    },
    /// SET_ATTACK_PRIORITY_KIND_OF (ScriptEngine::setPriorityKind): every template
    /// of the KindOf gets the priority in the named set.
    SetAttackPriorityKindOf {
        set: String,
        kind: String,
        priority: i32,
    },
    /// NAMED_APPLY_ATTACK_PRIORITY_SET (updateNamedAttackPrioritySet).
    NamedApplyAttackPrioritySet {
        unit: String,
        set: String,
    },
    /// TEAM_ATTACK_TEAM (doAttack, groupAttackTeam) and NAMED_ATTACK_TEAM
    /// (doNamedAttackTeam): aiAttackTeam(CMD_FROM_SCRIPT).
    AttackTeam {
        attacker: String,
        named: bool,
        victim: String,
    },
    /// NAMED_TRANSFER_OWNERSHIP_PLAYER (doNamedTransferAssetsToPlayer).
    NamedTransferOwnership {
        unit: String,
        player: Side,
    },
    /// NAMED_ENTER_NAMED (doNamedEnterNamed).
    NamedEnterNamed {
        unit: String,
        target: String,
    },
    /// TECHTREE_MODIFY_BUILDABILITY_OBJECT (setBuildableStatusOverride).
    ModifyBuildability {
        template: String,
        status: i32,
    },
    /// NAMED_/TEAM_SET_STEALTH_ENABLED: OBJECT_STATUS_SCRIPT_UNSTEALTHED.
    SetStealthEnabled {
        target: String,
        team: bool,
        enabled: bool,
    },
    /// CHOOSE_VICTIM_ALWAYS_USES_NORMAL.
    ChooseVictimAlwaysNormal {
        on: bool,
    },
    Unported {
        name: String,
    },
}
/// The ObjectStatusMaskType bits scripts can test here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectStatus {
    /// IS_FIRING_WEAPON (includes the turret FIRE state).
    Firing,
    /// IS_ATTACKING (an attack state is running).
    Attacking,
    /// IS_CARBOMB.
    CarBomb,
    /// DESTROYED: the destroy list is processed before scripts run, so a script
    /// never sees it.
    Destroyed,
    /// SOLD: the structure is being sold.
    Sold,
    /// UNDER_CONSTRUCTION.
    UnderConstruction,
    /// AFLAME.
    Aflame,
    /// BURNED.
    Burned,
    /// WET.
    Wet,
    /// STEALTHED.
    Stealthed,
    /// DETECTED.
    Detected,
    /// PARACHUTING.
    Parachuting,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Script {
    pub name: String,
    pub active: bool,
    pub one_shot: bool,
    pub easy: bool,
    pub normal: bool,
    pub hard: bool,
    pub subroutine: bool,
    pub delay_seconds: i32,
    /// OR of AND terms.
    pub conditions: Vec<Vec<Condition>>,
    pub actions: Vec<Action>,
    pub false_actions: Vec<Action>,
    /// Script::m_frameToEvaluate.
    #[serde(default)]
    pub frame_to_evaluate: u32,
}
impl Script {
    /// ScriptEngine::executeScript / TeamPrototype::evaluateProductionCondition.
    pub fn allows_difficulty(&self, difficulty: Difficulty) -> bool {
        match difficulty {
            Difficulty::Easy => self.easy,
            Difficulty::Normal => self.normal,
            Difficulty::Hard => self.hard,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    pub active: bool,
    pub subroutine: bool,
    pub scripts: Vec<Script>,
}
/// One side's (qualified) ScriptList, in SidesList order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub player: u32,
    pub difficulty: Difficulty,
    pub scripts: Vec<Script>,
    pub groups: Vec<Group>,
}

/// TCounter: a counter or (with `timer`) a countdown timer.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Counter {
    pub name: String,
    pub value: i32,
    pub timer: bool,
}
/// One SequentialScript on a team or a named unit (m_objectID; its `team` is then
/// unused). Frame waits belong to wait actions no stock skirmish script uses, so a
/// step waits for an idle team or unit or a command-button wait.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Sequential {
    pub team: u32,
    #[serde(default)]
    pub object: Option<u32>,
    pub script: (usize, Option<usize>, usize),
    pub loops: i32,
    /// m_currentInstruction, starting at -1.
    pub current: i32,
    /// m_dontAdvanceInstruction: a wait step that was not satisfied repeats.
    pub hold: bool,
    /// m_framesToWait: -1 waits for idle, otherwise counts down to the next step.
    #[serde(default = "no_wait")]
    pub frames_to_wait: i32,
}
fn no_wait() -> i32 {
    -1
}
/// A condition by its script, OR term and position in the term.
pub type ConditionKey = (String, usize, usize);
/// `ScriptEngine::m_breezeInfo`: the wind trees sway in. SET_TREE_SWAY replaces it
/// and bumps the version, which tells the client to roll its sway again.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Breeze {
    pub direction: f32,
    pub intensity: f32,
    pub lean: f32,
    /// Frames for one sway, at least 1.
    pub period: u32,
    pub randomness: f32,
    pub version: u32,
}
impl Default for Breeze {
    /// ScriptEngine::reset's breeze.
    fn default() -> Self {
        use std::f32::consts::PI;
        Breeze {
            direction: PI / 3.0,
            intensity: 0.07 * PI / 4.0,
            lean: 0.07 * PI / 4.0,
            period: 30 * 5, // LOGICFRAMES_PER_SECOND * 5
            randomness: 0.2,
            version: 0,
        }
    }
}
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
pub struct Engine {
    pub lists: Vec<List>,
    pub calling_team: Option<u32>,
    /// m_conditionTeam: the team a sequential step runs on.
    pub condition_team: Option<u32>,
    /// m_sequentialScripts: each entry heads a chain (m_nextScriptInSequence).
    pub sequential: Vec<Vec<Sequential>>,
    pub counters: Vec<Counter>,
    pub flags: Vec<(String, bool)>,
    pub object_lists: Vec<(String, Vec<String>)>,
    /// (frame, player, script) of every script whose actions ran.
    pub fired: Vec<(u32, u32, String)>,
    /// Each unported condition/action reached, with the first frame it was reached.
    pub unported: Vec<(String, u32)>,
    /// m_completedUpgrades: (player, upgrade, producer) notifications.
    pub completed_upgrades: Vec<(u32, String, u32)>,
    /// m_objectCounts: PLAYER_LOST_OBJECT_TYPE's last count per (player, type).
    pub object_counts: Vec<((u32, String), i32)>,
    /// Condition custom frame/data: (frame, value) per condition.
    pub condition_cache: Vec<(ConditionKey, (u32, bool))>,
    /// The music the scripts last started (the client's playing music stream).
    pub music: Option<Music>,
    #[serde(default)]
    pub breeze: Breeze,
    /// Each music track's play length in milliseconds (its file's MP3 frames).
    pub music_lengths: Vec<(String, u32)>,
    /// GlobalData m_drawSkyBox, which W3DDisplay::reset clears for every game.
    pub draw_sky_box: bool,
    /// SPEECH_PLAY requests: (frame, dialog event), for the client to play.
    pub speech: Vec<(u32, String)>,
    pub ending: Ending,
    /// PLAY_SOUND_EFFECT requests: (frame, event), a logical sound for the local
    /// player the client plays.
    #[serde(default)]
    pub sounds: Vec<(u32, String)>,
    /// `setAudioEventVolumeOverride` calls in order: (event, volume 0-1; -1 restores
    /// it; an empty event restores them all).
    #[serde(default)]
    pub volume_overrides: Vec<(String, f32)>,
    /// The CAMERA_FADE_* screen fade (`m_fade`), while it lasts.
    #[serde(default)]
    pub fade: Option<Fade>,
    /// `m_namedReveals`, in creation order.
    #[serde(default)]
    pub named_reveals: Vec<NamedReveal>,
    /// `m_freezeByScript` (FREEZE_TIME).
    #[serde(default)]
    pub freeze_by_script: bool,
    /// The tactical view's movement as the scripts see it.
    #[serde(default)]
    pub motion: CameraMotion,
    /// TheTacticalView requests in order, for the client's camera: (frame, request).
    #[serde(default)]
    pub camera: Vec<(u32, CameraRequest)>,
    /// The scripts' client settings (None: never set this game).
    #[serde(default)]
    pub presentation: Presentation,
    /// InGameUI requests in order, for the client: (frame, request).
    #[serde(default)]
    pub ui: Vec<(u32, UiRequest)>,
    /// `m_namedTimers`, by counter name (a std::map).
    #[serde(default)]
    pub named_timers: Vec<NamedTimer>,
    /// `!m_showNamedTimers`.
    #[serde(default)]
    pub named_timers_hidden: bool,
    /// `Radar::createEvent` requests: (frame, position, RadarEventType).
    #[serde(default)]
    pub radar_events: Vec<(u32, [f32; 3], i32)>,
    /// PLAY_SOUND_EFFECT_AT requests: (frame, event, position).
    #[serde(default)]
    pub sounds_at: Vec<(u32, String, [f32; 3])>,
    /// SOUND_PLAY_NAMED requests: (frame, event, object).
    #[serde(default)]
    pub sounds_named: Vec<(u32, String, u32)>,
    /// SUSPEND/RESUME_BACKGROUND_SOUNDS requests: (frame, suspend).
    #[serde(default)]
    pub sound_suspends: Vec<(u32, bool)>,
    /// CAMEO_FLASH requests: (frame, command button, flash count).
    #[serde(default)]
    pub cameo_flashes: Vec<(u32, String, i32)>,
    /// Drawable flash requests: (frame, object, flash count, color; None is the
    /// object's indicator color).
    #[serde(default)]
    pub flashes: Vec<(u32, u32, i32, Option<u32>)>,
    /// m_testingSpeech and m_testingAudio: (event, frame it completes).
    #[serde(default)]
    pub testing_audio: [Vec<(String, u32)>; 2],
    /// `getAudioLengthMS` of each speech and sound event the scripts wait on.
    #[serde(default)]
    pub audio_lengths: Vec<(String, u32)>,
    /// m_chooseVictimAlwaysUsesNormal (CHOOSE_VICTIM_ALWAYS_USES_NORMAL).
    #[serde(default)]
    pub choose_victim_always_normal: bool,
    /// SOUND_REMOVE_TYPE (the event) and SOUND_REMOVE_ALL_DISABLED (None) requests
    /// for the client's audio, in order.
    #[serde(default)]
    pub audio_removals: Vec<Option<String>>,
}
/// Where a RadarEvent action places its event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RadarAt {
    Unit { unit: String },
    Team { team: String },
    Position { position: [f32; 3] },
}
/// The client settings scripts change: TheAudio's script volumes, TheEva,
/// TheInGameUI, TheDisplay and GameLogic's display options.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Presentation {
    /// SOUND_SET_VOLUME, SPEECH_SET_VOLUME and MUSIC_SET_VOLUME: the script sound
    /// (2-D and 3-D), speech and music volumes, 0-1 (`AudioManager::setVolume`).
    pub volumes: [Option<f32>; 3],
    /// EVA_SET_ENABLED_DISABLED (`Eva::setEvaEnabled`).
    pub eva: Option<bool>,
    /// ENABLE/DISABLE_SPECIAL_POWER_DISPLAY (`setSuperweaponDisplayEnabledByScript`).
    pub superweapon_display: Option<bool>,
    /// ENABLE/DISABLE_BORDER_SHROUD: the border at ShroudAlpha, or ClearAlpha.
    pub border_shroud: Option<bool>,
    /// OPTIONS_SET_OCCLUSION_MODE (`setShowBehindBuildingMarkers`).
    pub behind_building_markers: Option<bool>,
    /// OPTIONS_SET_DRAWICON_UI_MODE (`setDrawIconUI`).
    pub draw_icon_ui: Option<bool>,
    /// OPTIONS_SET_PARTICLE_CAP_MODE (`setShowDynamicLOD`).
    pub dynamic_lod: Option<bool>,
    /// SET_FPS_LIMIT: the logic frame rate (GameEngine runs one logic frame per
    /// limited frame); 0 restores the lobby's.
    #[serde(default)]
    pub fps_limit: Option<u32>,
    /// GlobalData's infantry lighting override; None is the original -1 sentinel.
    #[serde(default)]
    pub infantry_light: Option<f32>,
    /// SHOW_WEATHER (`SnowManager::setVisible`).
    #[serde(default)]
    pub weather: Option<bool>,
}
/// A script's InGameUI request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UiRequest {
    /// SHOW_MILITARY_CAPTION (`militarySubtitle`): the label typed out for the
    /// milliseconds.
    Caption { label: String, milliseconds: i32 },
    /// DISPLAY_TEXT (`InGameUI::message`).
    Message { label: String },
    /// INGAME_POPUP_MESSAGE (`popupMessage`): at percent of the screen, the width in
    /// pixels; `pause` pauses the game until it closes.
    Popup {
        label: String,
        x: i32,
        y: i32,
        width: i32,
        pause: bool,
    },
    /// NAMED_HIDE/SHOW_SPECIAL_POWER_DISPLAY: the object's superweapon timers'
    /// m_hiddenByScript.
    SuperweaponHidden { object: u32, hidden: bool },
    /// DISPLAY_CINEMATIC_TEXT (`setCinematicText`, `setCinematicFont`,
    /// `setCinematicTextFrames`): the label in the "Name - Size: n [Bold]" font for
    /// 30 drawn frames a second.
    CinematicText {
        label: String,
        font: String,
        seconds: i32,
    },
    /// MOVIE_PLAY_FULLSCREEN (`Display::playMovie`) and MOVIE_PLAY_RADAR
    /// (`InGameUI::playMovie`, drawn in the radar's window).
    Movie { name: String, radar: bool },
    /// NAMED/TEAM_SET_EMOTICON (`Drawable::setEmoticon`): the Anim2D over the
    /// object's health box for the frames (negative: forever).
    Emoticon {
        object: u32,
        name: String,
        frames: i32,
    },
    /// OBJECT_FORCE_SELECT (`doForceObjectSelection`): the client selects the object
    /// alone, plays the sound and, if `center`, moves the camera to it at once.
    ForceSelect {
        object: u32,
        center: bool,
        sound: String,
    },
}
/// One InGameUI named timer (`NamedTimerInfo`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamedTimer {
    pub counter: String,
    pub text: String,
    pub countdown: bool,
}
/// One `Presentation` change.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Setting {
    InfantryLighting {
        scale: Option<f32>,
    },
    /// Volume slot (sound, speech, music) and the action's percent.
    Volume {
        slot: usize,
        percent: f32,
    },
    Eva {
        on: bool,
    },
    SuperweaponDisplay {
        on: bool,
    },
    BorderShroud {
        on: bool,
    },
    BehindBuildingMarkers {
        on: bool,
    },
    DrawIconUi {
        on: bool,
    },
    DynamicLod {
        on: bool,
    },
    /// SET_FPS_LIMIT (`setFramesPerSecondLimit`; 0 is GlobalData's, the lobby's).
    FpsLimit {
        fps: u32,
    },
    Weather {
        on: bool,
    },
}
impl Presentation {
    pub fn apply(&mut self, setting: Setting) {
        match setting {
            Setting::InfantryLighting { scale } => self.infantry_light = scale,
            // doAudioSetVolume: percent / 100, clamped to [0, 1].
            Setting::Volume { slot, percent } => {
                self.volumes[slot] = Some((percent / 100.0).clamp(0.0, 1.0));
            }
            Setting::Eva { on } => self.eva = Some(on),
            Setting::SuperweaponDisplay { on } => self.superweapon_display = Some(on),
            Setting::BorderShroud { on } => self.border_shroud = Some(on),
            Setting::BehindBuildingMarkers { on } => self.behind_building_markers = Some(on),
            Setting::DrawIconUi { on } => self.draw_icon_ui = Some(on),
            Setting::DynamicLod { on } => self.dynamic_lod = Some(on),
            Setting::FpsLimit { fps } => self.fps_limit = Some(fps),
            Setting::Weather { on } => self.weather = Some(on),
        }
    }
}
impl Engine {
    /// A camera request for the client at a world step, also applied to the scripts'
    /// view of the camera's movement.
    pub fn push_camera(&mut self, (step, request): (u32, CameraRequest)) {
        self.motion.request(&request);
        self.camera.push((step, request));
    }
}

/// `W3DView`'s 33 ms a frame of scripted camera movement.
const CAMERA_FRAME_MS: f32 = 33.0;
/// Whole frames of a millisecond duration (at least one), as the client's tweens.
fn camera_frames(ms: f32) -> i32 {
    (ms.trunc().max(1.0) / CAMERA_FRAME_MS).floor().max(1.0) as i32
}

/// W3DView's movement flags (`m_doingMoveCameraOnWaypointPath`, `m_doingRotateCamera`,
/// `m_doingPitchCamera`, `m_doingZoomCamera`) and `m_freezeTimeForCameraMovement`,
/// kept by the simulation from the script requests with the client's timing: a
/// path ends once its elapsed 33 ms frames pass its time, the frame tweens once
/// their frame counts (plus a rotation's hold) are reached.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CameraMotion {
    /// Elapsed and total milliseconds.
    path: Option<[f32; 2]>,
    /// Frame and last frame (frames plus hold).
    rotation: Option<[i32; 2]>,
    zoom: Option<[i32; 2]>,
    pitch: Option<[i32; 2]>,
    /// The locked object, which cancels paths each update.
    lock: Option<u32>,
    pub freeze: bool,
    /// Steps left of a motion blur zoom (FM_VIEW_MB_IN/OUT modes), during which
    /// the camera counts as finished.
    blur: u32,
}
impl CameraMotion {
    fn start_path(&mut self, ms: f32) {
        self.path = Some([0.0, ms.trunc().max(1.0)]);
        self.rotation = None;
    }
    /// `cameraModFinalZoom`/`cameraModFinalPitch`: the movement's remaining time.
    fn final_scalar(&mut self, zoom: bool) {
        let ms = match (self.rotation, self.path) {
            (Some([frame, last]), _) => (last - frame) as f32 * CAMERA_FRAME_MS,
            (None, Some([elapsed, total])) => total - elapsed,
            (None, None) => return,
        };
        let tween = Some([0, camera_frames(ms)]);
        if zoom {
            self.zoom = tween;
        } else {
            self.pitch = tween;
        }
    }
    pub fn request(&mut self, request: &CameraRequest) {
        match *request {
            CameraRequest::Lock { object, .. } => self.lock = Some(object),
            CameraRequest::Unlock => self.lock = None,
            CameraRequest::MoveTo { milliseconds, .. }
            | CameraRequest::MoveAlongPath { milliseconds, .. } => self.start_path(milliseconds),
            CameraRequest::Setup { .. } => {
                self.start_path(0.0);
                self.final_scalar(false);
                self.final_scalar(true);
            }
            CameraRequest::Reset { milliseconds, .. } => {
                self.start_path(milliseconds);
                self.zoom = Some([0, camera_frames(milliseconds)]);
                self.pitch = Some([0, camera_frames(milliseconds)]);
            }
            CameraRequest::Rotate { milliseconds, .. }
            | CameraRequest::RotateToward { milliseconds, .. } => {
                self.rotation = Some([0, camera_frames(milliseconds)]);
                self.path = None;
            }
            CameraRequest::RotateTowardObject {
                milliseconds, hold, ..
            } => {
                let hold = (hold.trunc().max(0.0) / CAMERA_FRAME_MS).floor() as i32;
                self.rotation = Some([0, camera_frames(milliseconds) + hold]);
                self.path = None;
            }
            CameraRequest::Zoom { milliseconds, .. } => {
                self.zoom = Some([0, camera_frames(milliseconds)]);
            }
            CameraRequest::Pitch { milliseconds, .. } => {
                self.pitch = Some([0, camera_frames(milliseconds)]);
            }
            CameraRequest::FinalZoom { .. } => self.final_scalar(true),
            CameraRequest::FinalPitch { .. } => self.final_scalar(false),
            // ScreenMotionBlurFilter steps 5 of 60 a frame: in or out takes 12 frames,
            // a jump in and out 24.
            CameraRequest::MotionBlur { jump, .. } => {
                self.blur = if jump.is_some() { 24 } else { 12 };
            }
            CameraRequest::MotionBlurEndFollow => self.blur = 0,
            CameraRequest::LookToward { .. }
            | CameraRequest::FinalLookToward { .. }
            | CameraRequest::FreezeAngle
            | CameraRequest::RollingAverage { .. }
            | CameraRequest::LetterBox { .. }
            | CameraRequest::BlackWhite { .. }
            | CameraRequest::Shaker { .. }
            | CameraRequest::ScreenShake { .. }
            | CameraRequest::MotionBlurFollow { .. }
            | CameraRequest::Default { .. }
            | CameraRequest::TimeMultiplier { .. }
            | CameraRequest::FinalTimeMultiplier { .. }
            | CameraRequest::FinalMoveToSelection
            | CameraRequest::Slave { .. }
            | CameraRequest::Unslave => {}
        }
    }
    /// One update of the view (`W3DView::update`): a lock (while its object exists)
    /// cancels the path, then zoom, pitch, and rotation or path advance; a finished
    /// rotation or path clears the freeze.
    pub fn step(&mut self, object_exists: impl Fn(u32) -> bool) {
        if let Some(object) = self.lock {
            self.path = None;
            if !object_exists(object) {
                self.lock = None;
            }
        }
        for tween in [&mut self.zoom, &mut self.pitch] {
            if let Some([frame, last]) = tween {
                *frame += 1;
                if *frame >= *last {
                    *tween = None;
                }
            }
        }
        if let Some([frame, last]) = &mut self.rotation {
            *frame += 1;
            if *frame >= *last {
                self.rotation = None;
                self.freeze = false;
            }
        } else if let Some([elapsed, total]) = &mut self.path {
            *elapsed += CAMERA_FRAME_MS;
            if *elapsed > *total {
                self.path = None;
                self.freeze = false;
            }
        }
        self.blur = self.blur.saturating_sub(1);
    }
    /// `isCameraMovementFinished`.
    pub fn finished(&self) -> bool {
        self.blur > 0
            || (self.path.is_none()
                && self.rotation.is_none()
                && self.zoom.is_none()
                && self.pitch.is_none())
    }
}

/// The whole-map vision script calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapChange {
    /// `revealMapForPlayer`.
    Reveal,
    /// `undoRevealMapForPlayerPermanently`.
    UndoPermanentReveal,
    /// `shroudMapForPlayer`.
    Shroud,
}
/// Which TEAM_*_AREA_* test a `Condition::TeamArea` makes (Team.cpp).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TeamAreaTest {
    /// TEAM_INSIDE_AREA_PARTIALLY: someInsideSomeOutside || allInside.
    InsidePartially,
    /// TEAM_INSIDE_AREA_ENTIRELY: allInside.
    InsideEntirely,
    /// TEAM_OUTSIDE_AREA_ENTIRELY: neither (a missing team or area is outside).
    OutsideEntirely,
    /// TEAM_ENTERED_AREA_PARTIALLY: didPartialEnter.
    EnteredPartially,
    /// TEAM_ENTERED_AREA_ENTIRELY: didAllEnter.
    EnteredEntirely,
    /// TEAM_EXITED_AREA_PARTIALLY: didPartialExit.
    ExitedPartially,
    /// TEAM_EXITED_AREA_ENTIRELY: didAllExit.
    ExitedEntirely,
}
/// Which NAMED_*_AREA test a `Condition::NamedArea` makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NamedAreaTest {
    Inside,
    Outside,
    Entered,
    Exited,
}
impl Condition {
    /// The TEAM parameters checkConditionsForTeamNames reads.
    pub fn team(&self) -> Option<&str> {
        match self {
            Condition::TeamArea { team, .. }
            | Condition::TeamOwnedBy { team, .. }
            | Condition::TeamAttackedBy { team, .. }
            | Condition::TeamAttackedByType { team, .. }
            | Condition::TeamReachedWaypointsEnd { team, .. }
            | Condition::TeamCreated { team }
            | Condition::TeamDiscovered { team, .. }
            | Condition::TeamHasStatus { team, .. }
            | Condition::TeamHasUnits { team }
            | Condition::TeamDestroyed { team } => Some(team),
            _ => None,
        }
    }
}
/// One `NamedReveal` (`m_namedReveals`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamedReveal {
    pub name: String,
    pub waypoint: String,
    pub radius: f32,
    pub player: String,
}

/// A script's camera request (ScriptActions to TheTacticalView).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CameraRequest {
    Lock {
        object: u32,
        snap: bool,
        tether: Option<f32>,
    },
    /// Both CAMERA_STOP_FOLLOW and CAMERA_STOP_TETHER_NAMED clear the same lock.
    Unlock,
    /// MOVE_CAMERA_TO: `moveCameraTo(destination, ms, shutter ms, orient, ease in ms,
    /// ease out ms)`.
    MoveTo {
        destination: [f32; 3],
        milliseconds: f32,
        shutter: f32,
        ease_in: f32,
        ease_out: f32,
    },
    /// CAMERA_MOD_LOOK_TOWARD: `cameraModLookToward(at)`.
    LookToward {
        at: [f32; 3],
    },
    /// MOVE_CAMERA_ALONG_WAYPOINT_PATH; first is in the world's map waypoint list.
    MoveAlongPath {
        first: usize,
        milliseconds: f32,
        shutter: f32,
        ease_in: f32,
        ease_out: f32,
    },
    Setup {
        destination: [f32; 3],
        look_toward: [f32; 3],
        zoom: f32,
        pitch: f32,
    },
    Reset {
        destination: [f32; 3],
        milliseconds: f32,
        ease_in: f32,
        ease_out: f32,
    },
    FinalLookToward {
        at: [f32; 3],
    },
    RotateToward {
        at: [f32; 3],
        milliseconds: f32,
        ease_in: f32,
        ease_out: f32,
        reverse: bool,
    },
    RotateTowardObject {
        object: u32,
        milliseconds: f32,
        hold: f32,
        ease_in: f32,
        ease_out: f32,
    },
    Rotate {
        rotations: f32,
        milliseconds: f32,
        ease_in: f32,
        ease_out: f32,
    },
    Zoom {
        value: f32,
        milliseconds: f32,
        ease_in: f32,
        ease_out: f32,
    },
    Pitch {
        value: f32,
        milliseconds: f32,
        ease_in: f32,
        ease_out: f32,
    },
    /// Final modifiers take ease ratios of the movement's remaining time.
    FinalZoom {
        value: f32,
        ease_in: f32,
        ease_out: f32,
    },
    FinalPitch {
        value: f32,
        ease_in: f32,
        ease_out: f32,
    },
    FreezeAngle,
    RollingAverage {
        frames: i32,
    },
    /// CAMERA_LETTERBOX_BEGIN / CAMERA_LETTERBOX_END (`doLetterBoxMode`).
    LetterBox {
        on: bool,
    },
    /// CAMERA_BW_MODE_BEGIN / CAMERA_BW_MODE_END (`doBlackWhiteMode`): the fade's
    /// drawn frames (0 for END, which has no parameter).
    BlackWhite {
        begin: bool,
        frames: i32,
    },
    /// SCREEN_SHAKE: `View::shake` at the view's position with the CameraShakeType.
    ScreenShake {
        intensity: i32,
    },
    /// CAMERA_ADD_SHAKER_AT: `Add_Camera_Shake(position, radius, duration, power)`.
    Shaker {
        at: [f32; 3],
        radius: f32,
        seconds: f32,
        degrees: f32,
    },
    /// CAMERA_MOTION_BLUR (`doCameraMotionBlur`) and CAMERA_MOTION_BLUR_JUMP
    /// (`doCameraMotionBlurJump`, which zooms in, jumps to `jump` and zooms out).
    MotionBlur {
        zoom_in: bool,
        saturate: bool,
        jump: Option<[f32; 3]>,
    },
    /// CAMERA_MOTION_BLUR_END_FOLLOW: FM_VIEW_MB_END_PAN_ALPHA.
    MotionBlurEndFollow,
    /// CAMERA_MOTION_BLUR_FOLLOW: FM_VIEW_MB_PAN_ALPHA plus the pan factor (under 1
    /// is DEFAULT_PAN_FACTOR).
    MotionBlurFollow {
        factor: i32,
    },
    /// CAMERA_SET_DEFAULT (`setDefaultView`): the maximum height above the ground
    /// becomes MaxCameraHeight times `max_height` (at least the minimum). Its pitch
    /// (`m_defaultPitchAngle`) is never read and its angle is commented out.
    Default {
        max_height: f32,
    },
    /// SET_VISUAL_SPEED_MULTIPLIER (`setTimeMultiplier`): the client draws one frame
    /// in this many and stops limiting the frame rate.
    TimeMultiplier {
        value: i32,
    },
    /// CAMERA_MOD_SET_FINAL_SPEED_MULTIPLIER (`cameraModFinalTimeMultiplier`).
    FinalTimeMultiplier {
        value: i32,
    },
    /// MOVE_CAMERA_TO_SELECTION (`doModCameraMoveToSelection`): the client's
    /// selected drawables' mean position becomes the path's end.
    FinalMoveToSelection,
    /// CAMERA_ENABLE_SLAVE_MODE (`cameraEnableSlaveMode`): each view update the
    /// camera takes the named object's bone transform from its first draw module,
    /// until the object is gone (None: no such object now).
    Slave {
        object: Option<u32>,
        bone: String,
    },
    /// CAMERA_DISABLE_SLAVE_MODE.
    Unslave,
}
/// `ScriptEngine::TFade`: how the fade blends with the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FadeKind {
    /// Toward white.
    Add,
    /// Toward black.
    Subtract,
    /// Four times the screen times the fade.
    Saturate,
    /// The screen times the fade.
    Multiply,
}
/// ScriptEngine's fade state (`setFade`, `updateFades`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fade {
    pub kind: FadeKind,
    /// m_curFadeValue.
    pub value: f32,
    frame: i32,
    min: f32,
    max: f32,
    increase: i32,
    hold: i32,
    decrease: i32,
}
impl Fade {
    /// `setFade`: a fade with no increase frames updates at once.
    pub fn new(kind: FadeKind, min: f32, max: f32, frames: [i32; 3]) -> Option<Self> {
        let [increase, hold, decrease] = frames;
        let mut fade = Self {
            kind,
            value: min,
            frame: 0,
            min,
            max,
            increase,
            hold,
            decrease,
        };
        if increase == 0 && !fade.update() {
            return None;
        }
        Some(fade)
    }
    /// `updateFades`: false once the time is up (FADE_NONE).
    pub fn update(&mut self) -> bool {
        self.frame += 1;
        let mut fade = self.frame;
        if fade <= self.increase {
            let factor = self.frame as f32 / self.increase as f32;
            self.value = self.min + factor * (self.max - self.min);
            return true;
        }
        fade -= self.increase;
        if fade <= self.hold {
            self.value = self.max;
            return true;
        }
        fade -= self.hold;
        if fade <= self.decrease {
            let divisor = (self.decrease + 1).max(1);
            let factor = fade as f32 / divisor as f32;
            self.value = self.max + factor * (self.min - self.max);
            return true;
        }
        false
    }
}
/// The message window the end-of-game scripts open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Menus/Victorious.wnd.
    Victory,
    /// Menus/Defeat.wnd.
    Defeat,
    /// Menus/LocalDefeat.wnd: the local player lost while the game goes on.
    LocalDefeat,
    /// Menus/ObserverQuit.wnd: the game ended after the local defeat window.
    Observer,
}
/// The end-of-game windows and timers (`ScriptActions::m_messageWindow`,
/// `ScriptEngine::m_endGameTimer`, `m_closeWindowTimer`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, serde::Deserialize)]
pub struct Ending {
    /// The open message window and the frame it opened.
    pub window: Option<(Outcome, u32)>,
    /// startEndGameTimer: frames until MSG_CLEAR_GAME_DATA; `Some(0)` once sent.
    pub end_timer: Option<i32>,
    /// startCloseWindowTimer: frames until the window closes.
    pub close_timer: Option<i32>,
    /// m_shownMPLocalDefeatWindow.
    pub local_defeat_shown: bool,
    /// CampaignManager::SetVictorious (VICTORY and QUICKVICTORY).
    #[serde(default)]
    pub victorious: bool,
    /// `!InGameUI::getInputEnabled`: doDisableInput (the game's end or DISABLE_INPUT)
    /// until ENABLE_INPUT.
    pub input_disabled: bool,
}
/// The target filters of the TEAM_ALL_USE_COMMANDBUTTON_ON_NEAREST_* enemy actions.
#[derive(Debug, Clone, Default, PartialEq, Serialize, serde::Deserialize)]
pub struct EnemyFilter {
    pub structure: bool,
    pub garrisonable: bool,
    pub kind: Option<String>,
}
/// `FRAMES_TO_SHOW_WIN_LOSE_MESSAGE`.
pub const FRAMES_TO_SHOW_WIN_LOSE_MESSAGE: i32 = 120;
impl Ending {
    /// MSG_CLEAR_GAME_DATA has been sent: the game is over.
    pub fn game_over(&self) -> bool {
        self.end_timer == Some(0)
    }
}
/// A MUSIC_SET_TRACK request: the client stops the music (fading it out when
/// `fade_out`) and plays `track`, looping it, from frame `start`.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Music {
    pub track: String,
    pub start: u32,
    pub fade_out: bool,
    pub fade_in: bool,
    /// Counts the requests, so a restarted track is a new request.
    pub serial: u32,
}
impl Engine {
    /// MilesAudioManager::hasMusicTrackCompleted: the stream loops forever and counts
    /// each finished play; a track without a known length never finishes.
    /// ScriptEngine::isSpeechComplete / isAudioComplete with removeFromList: the first
    /// test starts the event's length (whole frames, truncated); once the frame comes
    /// it holds and forgets the event, so the next test starts again.
    pub fn audio_completed(&mut self, event: &str, speech: bool, now: u32) -> bool {
        let length = self
            .audio_lengths
            .iter()
            .find(|(e, _)| e == event)
            .map_or(0, |e| e.1);
        let list = &mut self.testing_audio[usize::from(!speech)];
        let i = match list.iter().position(|(e, _)| e == event) {
            Some(i) => i,
            None => {
                let frames = (length as f32 / (1000.0 / 30.0)) as u32;
                list.insert(0, (event.to_owned(), now + frames));
                0
            }
        };
        if now >= list[i].1 {
            list.remove(i);
            return true;
        }
        false
    }
    pub fn music_completed(&self, track: &str, times: i32, now: u32) -> bool {
        let Some(m) = self.music.as_ref().filter(|m| m.track == track) else {
            return false;
        };
        let Some(&(_, length)) = self.music_lengths.iter().find(|(t, _)| t == track) else {
            return false;
        };
        let elapsed = u64::from(now - m.start) * 1000 / 30;
        length > 0 && elapsed / u64::from(length) >= u64::try_from(times).unwrap_or(0)
    }
}
impl Engine {
    /// appendSequentialScript: behind the team's running chain, else a new chain.
    pub fn append_sequential(&mut self, mut s: Sequential) {
        s.current = -1;
        let same = |c: &Sequential| match s.object {
            Some(id) => c.object == Some(id),
            None => c.object.is_none() && c.team == s.team,
        };
        match self.sequential.iter_mut().find(|c| same(&c[0])) {
            Some(chain) => chain.push(s),
            None => self.sequential.push(vec![s]),
        }
    }
    /// `getCounter(name)->value` without creating it (a missing counter reads 0).
    pub fn counter_value(&self, name: &str) -> i32 {
        self.counters
            .iter()
            .find(|c| c.name == name)
            .map_or(0, |c| c.value)
    }
    pub fn counter(&mut self, name: &str) -> &mut Counter {
        let i = match self.counters.iter().position(|c| c.name == name) {
            Some(i) => i,
            None => {
                self.counters.push(Counter {
                    name: name.into(),
                    value: 0,
                    timer: false,
                });
                self.counters.len() - 1
            }
        };
        &mut self.counters[i]
    }
    pub fn flag(&mut self, name: &str) -> &mut bool {
        let i = match self.flags.iter().position(|f| f.0 == name) {
            Some(i) => i,
            None => {
                self.flags.push((name.into(), false));
                self.flags.len() - 1
            }
        };
        &mut self.flags[i].1
    }
    /// getObjectTypes, else the single named type (objectTypesFromParam).
    pub fn types(&self, name: &str) -> Vec<String> {
        match self.object_lists.iter().find(|l| l.0 == name) {
            Some(l) => l.1.clone(),
            None if name.is_empty() => vec![],
            None => vec![name.to_string()],
        }
    }
    /// The (list, group, script) path of a script or group name, searching every list.
    pub fn find_group(&self, name: &str) -> Option<(usize, usize)> {
        self.lists.iter().enumerate().find_map(|(l, list)| {
            list.groups
                .iter()
                .position(|g| g.name == name)
                .map(|g| (l, g))
        })
    }
    pub fn find_script(&self, name: &str) -> Option<(usize, Option<usize>, usize)> {
        for (l, list) in self.lists.iter().enumerate() {
            if let Some(s) = list.scripts.iter().position(|s| s.name == name) {
                return Some((l, None, s));
            }
            for (g, group) in list.groups.iter().enumerate() {
                if let Some(s) = group.scripts.iter().position(|s| s.name == name) {
                    return Some((l, Some(g), s));
                }
            }
        }
        None
    }
    pub fn script(&self, at: (usize, Option<usize>, usize)) -> &Script {
        match at.1 {
            None => &self.lists[at.0].scripts[at.2],
            Some(g) => &self.lists[at.0].groups[g].scripts[at.2],
        }
    }
    pub fn script_mut(&mut self, at: (usize, Option<usize>, usize)) -> &mut Script {
        match at.1 {
            None => &mut self.lists[at.0].scripts[at.2],
            Some(g) => &mut self.lists[at.0].groups[g].scripts[at.2],
        }
    }
}
