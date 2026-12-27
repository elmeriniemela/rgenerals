//! A player's decoded script list as the sim's ScriptEngine runs it:
//! ScriptList::duplicateAndQualify for a skirmish player's copy (Parameter::qualify),
//! and the conditions/actions the sim ports by their parameters; every other one
//! keeps its name and becomes a boundary when the engine reaches it.
use rgenerals_assets::map::scripts::{ACTIONS, CONDITIONS, Call, Parameter, ScriptList};
use rgenerals_sim::scripts::{
    Action, CameraRequest, Comparison, Condition, Difficulty, Group, List, MapChange,
    NamedAreaTest, ObjectStatus, Outcome, Script, Setting, TeamAreaTest, UiRequest,
};

/// Scripts.h THIS_TEAM.
const THIS_TEAM: &str = "<This Team>";

/// duplicateAndQualify's arguments: the start index, the skirmish side's name with
/// it, and the player's own name.
pub struct Qualify {
    pub qualifier: String,
    pub template: String,
    pub player: String,
}

pub fn list(
    player: u32,
    source: &ScriptList,
    qualify: Option<&Qualify>,
    difficulty: Difficulty,
) -> List {
    let name = |n: &str| match qualify {
        Some(q) => format!("{n}{}", q.qualifier),
        None => n.to_string(),
    };
    let script = |s: &rgenerals_assets::map::scripts::Script| Script {
        name: name(&s.name),
        active: s.active,
        one_shot: s.one_shot,
        easy: s.easy,
        normal: s.normal,
        hard: s.hard,
        subroutine: s.subroutine,
        delay_seconds: s.delay_seconds,
        conditions: s
            .conditions
            .iter()
            .map(|term| term.iter().map(|c| condition(c, qualify)).collect())
            .collect(),
        actions: s.actions.iter().map(|a| action(a, qualify)).collect(),
        false_actions: s.false_actions.iter().map(|a| action(a, qualify)).collect(),
        frame_to_evaluate: 0,
    };
    List {
        player,
        difficulty,
        scripts: source.scripts.iter().map(script).collect(),
        groups: source
            .groups
            .iter()
            .map(|g| Group {
                name: name(&g.name),
                active: g.active,
                subroutine: g.subroutine,
                scripts: g.scripts.iter().map(script).collect(),
            })
            .collect(),
    }
}

/// Relationship: ENEMIES 0, NEUTRAL 1, ALLIES 2.
fn relationship(value: i32) -> rgenerals_sim::players::Relationship {
    match value {
        0 => rgenerals_sim::players::Relationship::Enemies,
        2 => rgenerals_sim::players::Relationship::Allies,
        _ => rgenerals_sim::players::Relationship::Neutral,
    }
}

/// Parameter::qualify.
fn string(p: &Parameter, qualify: Option<&Qualify>) -> String {
    let Some(q) = qualify else {
        return p.string.clone();
    };
    match p.kind.name() {
        "SIDE" if format!("{}{}", p.string, q.qualifier) == q.template => q.player.clone(),
        "TEAM" if p.string == THIS_TEAM => p.string.clone(),
        "TEAM" | "SCRIPT" | "COUNTER" | "FLAG" | "SCRIPT_SUBROUTINE" => {
            format!("{}{}", p.string, q.qualifier)
        }
        _ => p.string.clone(),
    }
}

fn condition(c: &Call, qualify: Option<&Qualify>) -> Condition {
    let s = |i: usize| string(&c.parameters[i], qualify);
    let int = |i: usize| c.parameters[i].int;
    let comparison = |i: usize| Comparison::from_index(int(i));
    let name = CONDITIONS[c.kind].value;
    match name {
        "CONDITION_TRUE" => Condition::True,
        "CAMERA_MOVEMENT_FINISHED" => Condition::CameraMovementFinished,
        "CONDITION_FALSE" => Condition::False,
        "FLAG" => Condition::Flag {
            flag: s(0),
            value: int(1) != 0,
        },
        "COUNTER" => match comparison(1) {
            Some(comparison) => Condition::Counter {
                counter: s(0),
                comparison,
                value: int(2),
            },
            None => Condition::False,
        },
        "TIMER_EXPIRED" => Condition::TimerExpired { counter: s(0) },
        "MULTIPLAYER_ALLIED_VICTORY" => Condition::LocalAlliedVictory,
        "MULTIPLAYER_ALLIED_DEFEAT" => Condition::LocalAlliedDefeat,
        "MULTIPLAYER_PLAYER_DEFEAT" => Condition::LocalDefeat,
        "MUSIC_TRACK_HAS_COMPLETED" => Condition::MusicCompleted {
            track: s(0),
            times: int(1),
        },
        "TEAM_DESTROYED" => Condition::TeamDestroyed { team: s(0) },
        "TEAM_HAS_UNITS" => Condition::TeamHasUnits { team: s(0) },
        "PLAYER_ACQUIRED_SCIENCE" => Condition::ScienceAcquired {
            player: s(0),
            science: s(1),
        },
        "PLAYER_TRIGGERED_SPECIAL_POWER"
        | "PLAYER_COMPLETED_SPECIAL_POWER"
        | "PLAYER_TRIGGERED_SPECIAL_POWER_FROM_NAMED"
        | "PLAYER_COMPLETED_SPECIAL_POWER_FROM_NAMED" => Condition::SpecialPowerUsed {
            player: s(0),
            power: s(1),
            completed: name.starts_with("PLAYER_COMPLETED"),
            source: name.ends_with("_FROM_NAMED").then(|| s(2)),
        },
        // Nothing notifies a midway power, and evaluateMissionAttempts is false.
        "PLAYER_MIDWAY_SPECIAL_POWER"
        | "PLAYER_MIDWAY_SPECIAL_POWER_FROM_NAMED"
        | "MISSION_ATTEMPTS" => Condition::False,
        "PLAYER_CAN_PURCHASE_SCIENCE" => Condition::CanPurchaseScience {
            player: s(0),
            science: s(1),
        },
        "PLAYER_HAS_SCIENCEPURCHASEPOINTS" => Condition::SciencePurchasePoints {
            player: s(0),
            points: int(1),
        },
        "SKIRMISH_COMMAND_BUTTON_READY_ALL" | "SKIRMISH_COMMAND_BUTTON_READY_PARTIAL" => {
            Condition::CommandButtonReady {
                team: s(1),
                button: s(2),
                all: name == "SKIRMISH_COMMAND_BUTTON_READY_ALL",
            }
        }
        "SKIRMISH_NAMED_AREA_EXIST" => Condition::NamedAreaExists { area: s(1) },
        "SKIRMISH_PLAYER_HAS_COMPARISON_CAPTURED_UNITS" => match comparison(1) {
            Some(comparison) => Condition::CapturedUnits {
                player: s(0),
                comparison,
                count: int(2),
            },
            None => Condition::False,
        },
        "SKIRMISH_PLAYER_HAS_DISCOVERED_PLAYER" => Condition::DiscoveredPlayer {
            player: s(0),
            by: s(1),
        },
        "SKIRMISH_PLAYER_HAS_PREREQUISITE_TO_BUILD" => Condition::PrerequisiteToBuild {
            player: s(0),
            types: s(1),
        },
        "SKIRMISH_SUPPLIES_VALUE_WITHIN_DISTANCE" => Condition::SuppliesWithinDistance {
            player: s(0),
            distance: c.parameters[1].real,
            area: s(2),
            value: c.parameters[3].real,
        },
        "SUPPLY_SOURCE_ATTACKED" => Condition::SupplySourceAttacked { player: s(0) },
        "PLAYER_HAS_OBJECT_COMPARISON" => match comparison(1) {
            Some(comparison) => Condition::PlayerHasObjects {
                player: s(0),
                comparison,
                count: int(2),
                types: s(3),
            },
            None => Condition::False,
        },
        "BUILT_BY_PLAYER" => Condition::BuiltByPlayer {
            types: s(0),
            player: s(1),
        },
        "PLAYER_HAS_CREDITS" => match comparison(1) {
            Some(comparison) => Condition::Credits {
                credits: int(0),
                comparison,
                player: s(2),
            },
            None => Condition::False,
        },
        "START_POSITION_IS" => Condition::StartPosition {
            player: s(0),
            start: int(1),
        },
        "SKIRMISH_PLAYER_FACTION" => Condition::Faction {
            player: s(0),
            side: s(1),
        },
        "PLAYER_HAS_POWER" => Condition::Power {
            player: s(0),
            sufficient: true,
        },
        "PLAYER_HAS_NO_POWER" => Condition::Power {
            player: s(0),
            sufficient: false,
        },
        "PLAYER_POWER_COMPARE_PERCENT" => match comparison(1) {
            Some(comparison) => Condition::PowerPercent {
                player: s(0),
                comparison,
                percent: int(2),
            },
            None => Condition::False,
        },
        name @ ("TEAM_INSIDE_AREA_PARTIALLY"
        | "TEAM_INSIDE_AREA_ENTIRELY"
        | "TEAM_OUTSIDE_AREA_ENTIRELY"
        | "TEAM_ENTERED_AREA_PARTIALLY"
        | "TEAM_ENTERED_AREA_ENTIRELY"
        | "TEAM_EXITED_AREA_PARTIALLY"
        | "TEAM_EXITED_AREA_ENTIRELY") => Condition::TeamArea {
            team: s(0),
            area: s(1),
            surfaces: int(2),
            test: match name {
                "TEAM_INSIDE_AREA_PARTIALLY" => TeamAreaTest::InsidePartially,
                "TEAM_INSIDE_AREA_ENTIRELY" => TeamAreaTest::InsideEntirely,
                "TEAM_OUTSIDE_AREA_ENTIRELY" => TeamAreaTest::OutsideEntirely,
                "TEAM_ENTERED_AREA_PARTIALLY" => TeamAreaTest::EnteredPartially,
                "TEAM_ENTERED_AREA_ENTIRELY" => TeamAreaTest::EnteredEntirely,
                "TEAM_EXITED_AREA_PARTIALLY" => TeamAreaTest::ExitedPartially,
                _ => TeamAreaTest::ExitedEntirely,
            },
        },
        name @ ("NAMED_INSIDE_AREA" | "NAMED_OUTSIDE_AREA" | "NAMED_ENTERED_AREA"
        | "NAMED_EXITED_AREA") => Condition::NamedArea {
            unit: s(0),
            area: s(1),
            test: match name {
                "NAMED_INSIDE_AREA" => NamedAreaTest::Inside,
                "NAMED_OUTSIDE_AREA" => NamedAreaTest::Outside,
                "NAMED_ENTERED_AREA" => NamedAreaTest::Entered,
                _ => NamedAreaTest::Exited,
            },
        },
        "TEAM_ATTACKED_BY_PLAYER" => Condition::TeamAttackedBy {
            team: s(0),
            player: s(1),
        },
        "NAMED_ATTACKED_BY_PLAYER" => Condition::NamedAttackedBy {
            unit: s(0),
            player: s(1),
        },
        "TEAM_ATTACKED_BY_OBJECTTYPE" => Condition::TeamAttackedByType {
            team: s(0),
            types: s(1),
        },
        "NAMED_ATTACKED_BY_OBJECTTYPE" => Condition::NamedAttackedByType {
            unit: s(0),
            types: s(1),
        },
        "TEAM_REACHED_WAYPOINTS_END" => Condition::TeamReachedWaypointsEnd {
            team: s(0),
            path: s(1),
        },
        "NAMED_REACHED_WAYPOINTS_END" => Condition::NamedReachedWaypointsEnd {
            unit: s(0),
            path: s(1),
        },
        "TEAM_CREATED" => Condition::TeamCreated { team: s(0) },
        "HAS_FINISHED_SPEECH" | "HAS_FINISHED_AUDIO" => Condition::AudioCompleted {
            event: s(0),
            speech: CONDITIONS[c.kind].value == "HAS_FINISHED_SPEECH",
        },
        "NAMED_DISCOVERED" => Condition::NamedDiscovered {
            unit: s(0),
            player: s(1),
        },
        "TEAM_DISCOVERED" => Condition::TeamDiscovered {
            team: s(0),
            player: s(1),
        },
        "NAMED_BUILDING_IS_EMPTY" => Condition::NamedBuildingIsEmpty { unit: s(0) },
        "NAMED_OWNED_BY_PLAYER" => Condition::NamedOwnedBy {
            unit: s(0),
            player: s(1),
        },
        "TEAM_OWNED_BY_PLAYER" => Condition::TeamOwnedBy {
            team: s(0),
            player: s(1),
        },
        // Fewer than five parameters evaluate false; the kind is a KindOf bit.
        "PLAYER_HAS_COMPARISON_UNIT_KIND_IN_TRIGGER_AREA" => {
            let kinds = rgenerals_assets::data::table::names("KindOfMaskType::s_bitNameList");
            let kind = (c.parameters.len() >= 5)
                .then(|| usize::try_from(int(3)).ok())
                .flatten()
                .and_then(|k| kinds.and_then(|n| n.get(k)));
            match (
                kind,
                (c.parameters.len() >= 5).then(|| comparison(1)).flatten(),
            ) {
                (Some(kind), Some(comparison)) => Condition::UnitKindInArea {
                    player: s(0),
                    comparison,
                    count: int(2),
                    kind: (*kind).into(),
                    area: s(4),
                },
                _ => Condition::False,
            }
        }
        // The object statuses stock scripts test.
        "TEAM_SOME_HAVE_OBJECT_STATUS" | "TEAM_ALL_HAS_OBJECT_STATUS"
            if object_status(&s(1)).is_some() =>
        {
            Condition::TeamHasStatus {
                team: s(0),
                status: object_status(&s(1)).unwrap(),
                all: CONDITIONS[c.kind].value == "TEAM_ALL_HAS_OBJECT_STATUS",
            }
        }
        "UNIT_HAS_OBJECT_STATUS" if object_status(&s(1)).is_some() => Condition::NamedHasStatus {
            unit: s(0),
            status: object_status(&s(1)).unwrap(),
        },
        "PLAYER_HAS_N_OR_FEWER_BUILDINGS" | "PLAYER_HAS_N_OR_FEWER_FACTION_BUILDINGS" => {
            Condition::PlayerFewBuildings {
                player: s(0),
                count: int(1),
                faction: CONDITIONS[c.kind].value == "PLAYER_HAS_N_OR_FEWER_FACTION_BUILDINGS",
            }
        }
        "SKIRMISH_PLAYER_HAS_BEEN_ATTACKED_BY_PLAYER" => Condition::PlayerAttackedByPlayer {
            player: s(0),
            attacker: s(1),
        },
        "BUILDING_ENTERED_BY_PLAYER" => Condition::BuildingEnteredBy {
            unit: s(1),
            player: s(0),
        },
        // Fewer than three parameters evaluate false.
        "ENEMY_SIGHTED" if c.parameters.len() >= 3 => Condition::Sighted {
            unit: s(0),
            player: s(2),
            relation: Some(int(1)),
            types: None,
        },
        "TYPE_SIGHTED" => Condition::Sighted {
            unit: s(0),
            player: s(2),
            relation: None,
            types: Some(s(1)),
        },
        "PLAYER_ALL_BUILDFACILITIES_DESTROYED" => {
            Condition::AllBuildFacilitiesDestroyed { player: s(0) }
        }
        // evaluatePlayerDestroyedNOrMoreBuildings is unimplemented: always false.
        "PLAYER_DESTROYED_N_BUILDINGS_PLAYER" | "ENEMY_SIGHTED" => Condition::False,
        // Defunct (DEBUG_CRASH, false) or without a case (the default: false).
        "DEFUNCT_PLAYER_SELECTED_GENERAL"
        | "DEFUNCT_PLAYER_SELECTED_GENERAL_FROM_NAMED"
        | "UNIT_COMPLETED_SEQUENTIAL_EXECUTION"
        | "TEAM_COMPLETED_SEQUENTIAL_EXECUTION" => Condition::False,
        // Nothing notifies a completed video: both notifyOfCompletedVideo calls are
        // commented out in the original ("sync error source").
        "HAS_FINISHED_VIDEO" => Condition::False,
        "PLAYER_BUILT_UPGRADE" | "PLAYER_BUILT_UPGRADE_FROM_NAMED" => {
            Condition::PlayerBuiltUpgrade {
                player: s(0),
                upgrade: s(1),
                source: (name == "PLAYER_BUILT_UPGRADE_FROM_NAMED").then(|| s(2)),
            }
        }
        "UNIT_HEALTH" => match comparison(1) {
            Some(comparison) => Condition::UnitHealth {
                unit: s(0),
                comparison,
                percent: int(2),
            },
            None => Condition::False,
        },
        "NAMED_NOT_DESTROYED" => Condition::NamedNotDestroyed { unit: s(0) },
        "NAMED_DESTROYED" => Condition::NamedDestroyed { unit: s(0) },
        "SKIRMISH_PLAYER_HAS_UNITS_IN_AREA" => Condition::PlayerHasUnitsInArea {
            player: s(0),
            area: s(1),
            outside: false,
        },
        "SKIRMISH_PLAYER_IS_OUTSIDE_AREA" => Condition::PlayerHasUnitsInArea {
            player: s(0),
            area: s(1),
            outside: true,
        },
        "NAMED_DYING" => Condition::NamedDying { unit: s(0) },
        "NAMED_TOTALLY_DEAD" => Condition::NamedTotallyDead { unit: s(0) },
        "NAMED_CREATED" => Condition::NamedCreated { unit: s(0) },
        "NAMED_SELECTED" => Condition::NamedSelected { unit: s(0) },
        "TEAM_STATE_IS" | "TEAM_STATE_IS_NOT" => Condition::TeamStateIs {
            team: s(0),
            state: s(1),
            not: name == "TEAM_STATE_IS_NOT",
        },
        "PLAYER_LOST_OBJECT_TYPE" => Condition::PlayerLostObjectType {
            player: s(0),
            types: s(1),
        },
        "SUPPLY_SOURCE_SAFE" => Condition::SupplySourceSafe {
            player: s(0),
            minimum: int(1),
        },
        "SKIRMISH_VALUE_IN_AREA" => match comparison(1) {
            Some(comparison) => Condition::ValueInArea {
                player: s(0),
                comparison,
                money: int(2),
                area: s(3),
            },
            None => Condition::False,
        },
        // Fewer than five parameters evaluate false.
        "PLAYER_HAS_COMPARISON_UNIT_TYPE_IN_TRIGGER_AREA" => {
            match (c.parameters.len() >= 5).then(|| comparison(1)).flatten() {
                Some(comparison) => Condition::UnitTypeInArea {
                    player: s(0),
                    comparison,
                    count: int(2),
                    types: s(3),
                    area: s(4),
                },
                None => Condition::False,
            }
        }
        "PLAYER_ALL_DESTROYED" => Condition::PlayerAllDestroyed { player: s(0) },
        "SKIRMISH_UNOWNED_FACTION_UNIT_EXISTS" => match comparison(1) {
            Some(comparison) => Condition::UnownedFactionUnits {
                comparison,
                count: int(2),
            },
            None => Condition::False,
        },
        "SKIRMISH_SPECIAL_POWER_READY" => Condition::SpecialPowerReady {
            player: s(0),
            power: s(1),
        },
        "SKIRMISH_TECH_BUILDING_WITHIN_DISTANCE" => Condition::TechBuildingNear {
            player: s(0),
            distance: c.parameters[1].real,
            area: s(2),
        },
        "UNIT_EMPTIED" => Condition::UnitEmptied { unit: s(0) },
        "BRIDGE_BROKEN" | "BRIDGE_REPAIRED" => Condition::BridgeChanged {
            bridge: s(0),
            broken: name == "BRIDGE_BROKEN",
        },
        "NAMED_HAS_FREE_CONTAINER_SLOTS" => Condition::NamedHasFreeContainerSlots { unit: s(0) },
        "PLAYER_EXCESS_POWER_COMPARE_VALUE" => match comparison(1) {
            Some(comparison) => Condition::ExcessPower {
                player: s(0),
                comparison,
                value: int(2),
            },
            None => Condition::False,
        },
        "SKIRMISH_PLAYER_HAS_COMPARISON_GARRISONED" => match comparison(1) {
            Some(comparison) => Condition::Garrisoned {
                player: s(0),
                comparison,
                count: int(2),
            },
            None => Condition::False,
        },
        name => Condition::Unported { name: name.into() },
    }
}

/// The ObjectStatusMaskType names scripts can test (stock tests the first four).
fn object_status(name: &str) -> Option<ObjectStatus> {
    match name {
        "IS_FIRING_WEAPON" => Some(ObjectStatus::Firing),
        "IS_ATTACKING" => Some(ObjectStatus::Attacking),
        "IS_CARBOMB" => Some(ObjectStatus::CarBomb),
        "DESTROYED" => Some(ObjectStatus::Destroyed),
        "SOLD" => Some(ObjectStatus::Sold),
        "UNDER_CONSTRUCTION" => Some(ObjectStatus::UnderConstruction),
        "AFLAME" => Some(ObjectStatus::Aflame),
        "BURNED" => Some(ObjectStatus::Burned),
        "WET" => Some(ObjectStatus::Wet),
        "STEALTHED" => Some(ObjectStatus::Stealthed),
        "DETECTED" => Some(ObjectStatus::Detected),
        "PARACHUTING" => Some(ObjectStatus::Parachuting),
        _ => None,
    }
}
fn action(a: &Call, qualify: Option<&Qualify>) -> Action {
    let s = |i: usize| string(&a.parameters[i], qualify);
    let int = |i: usize| a.parameters[i].int;
    let set = |setting| Action::SetPresentation { setting };
    let volume = |slot| {
        set(Setting::Volume {
            slot,
            percent: a.parameters[0].real,
        })
    };
    let name = ACTIONS[a.kind].value;
    match name {
        "NO_OP" => Action::NoOp,
        "SET_FLAG" => Action::SetFlag {
            flag: s(0),
            value: int(1) != 0,
        },
        "SET_COUNTER" => Action::SetCounter {
            counter: s(0),
            value: int(1),
        },
        "INCREMENT_COUNTER" => Action::AddCounter {
            counter: s(1),
            value: int(0),
        },
        "DECREMENT_COUNTER" => Action::AddCounter {
            counter: s(1),
            value: -int(0),
        },
        "SET_TIMER" => Action::SetTimer {
            counter: s(0),
            frames: int(1),
        },
        "SET_MILLISECOND_TIMER" => Action::SetSecondsTimer {
            counter: s(0),
            seconds: a.parameters[1].real,
        },
        "STOP_TIMER" => Action::StopTimer { counter: s(0) },
        "RESTART_TIMER" => Action::RestartTimer { counter: s(0) },
        "ENABLE_SCRIPT" => Action::Enable { name: s(0) },
        "DISABLE_SCRIPT" => Action::Disable { name: s(0) },
        "CALL_SUBROUTINE" => Action::Call { name: s(0) },
        "BUILD_TEAM" => Action::BuildTeam { team: s(0) },
        "TEAM_GUARD_AREA" => Action::TeamGuardArea {
            team: s(0),
            area: s(1),
        },
        "TEAM_EXECUTE_SEQUENTIAL_SCRIPT" => Action::TeamSequentialScript {
            team: s(0),
            script: s(1),
            loops: 0,
        },
        "TEAM_EXECUTE_SEQUENTIAL_SCRIPT_LOOPING" => Action::TeamSequentialScript {
            team: s(0),
            script: s(1),
            loops: int(2) - 1,
        },
        "PLAYER_EXCLUDE_FROM_SCORE_SCREEN" => Action::ExcludeFromScoreScreen { player: s(0) },
        "SET_FPS_LIMIT" => set(Setting::FpsLimit {
            fps: int(0).max(0) as u32,
        }),
        "UNIT_AFFECT_OBJECT_PANEL_FLAGS" | "TEAM_AFFECT_OBJECT_PANEL_FLAGS" => {
            Action::ObjectPanelFlag {
                target: s(0),
                team: name == "TEAM_AFFECT_OBJECT_PANEL_FLAGS",
                flag: s(1),
                on: int(2) != 0,
            }
        }
        // The client draws the whole terrain and culls models by their bounding
        // spheres, so the drawn-terrain oversize and the guard band bias have nothing
        // to widen.
        "OVERSIZE_TERRAIN" | "RESIZE_VIEW_GUARDBAND" => Action::NoOp,
        "OBJECT_ALLOW_BONUSES" => Action::AllowBonuses { on: int(0) != 0 },
        "PLAYER_AFFECT_RECEIVING_EXPERIENCE" => Action::SkillPointsModifier {
            player: s(0),
            modifier: a.parameters[1].real,
        },
        "NAMED_SET_ATTITUDE" => Action::NamedSetAttitude {
            unit: s(0),
            attitude: int(1),
        },
        "PLAYER_HUNT" => Action::PlayerHunt { player: s(0) },
        "PLAYER_KILL" => Action::PlayerKill { player: s(0) },
        "NAMED_HIDE_SPECIAL_POWER_DISPLAY" | "NAMED_SHOW_SPECIAL_POWER_DISPLAY" => {
            Action::NamedSpecialPowerDisplay {
                unit: s(0),
                show: name == "NAMED_SHOW_SPECIAL_POWER_DISPLAY",
            }
        }
        // setAudioEventEnabled(empty, TRUE): every volume override goes.
        "SOUND_ENABLE_ALL" => Action::AudioVolume {
            event: String::new(),
            percent: -100.0,
        },
        "SOUND_REMOVE_ALL_DISABLED" => Action::AudioRemove { event: None },
        "SOUND_REMOVE_TYPE" => Action::AudioRemove { event: Some(s(0)) },
        "TEAM_USE_COMMANDBUTTON_ABILITY_AT_WAYPOINT" => Action::TeamUseCommandButtonAtWaypoint {
            team: s(0),
            ability: s(1),
            waypoint: s(2),
        },
        "UNIT_EXECUTE_SEQUENTIAL_SCRIPT" => Action::UnitSequentialScript {
            unit: s(0),
            script: s(1),
            loops: 0,
        },
        "UNIT_EXECUTE_SEQUENTIAL_SCRIPT_LOOPING" => Action::UnitSequentialScript {
            unit: s(0),
            script: s(1),
            loops: int(2) - 1,
        },
        "UNIT_STOP_SEQUENTIAL_SCRIPT" => Action::UnitStopSequential { unit: s(0) },
        "SET_ATTACK_PRIORITY_KIND_OF" => {
            let kinds = rgenerals_assets::data::table::names("KindOfMaskType::s_bitNameList");
            match usize::try_from(int(1))
                .ok()
                .and_then(|k| kinds.and_then(|n| n.get(k)))
            {
                Some(kind) => Action::SetAttackPriorityKindOf {
                    set: s(0),
                    kind: (*kind).into(),
                    priority: int(2),
                },
                None => Action::NoOp,
            }
        }
        "NAMED_APPLY_ATTACK_PRIORITY_SET" => Action::NamedApplyAttackPrioritySet {
            unit: s(0),
            set: s(1),
        },
        "TEAM_ATTACK_TEAM" | "NAMED_ATTACK_TEAM" => Action::AttackTeam {
            attacker: s(0),
            named: name == "NAMED_ATTACK_TEAM",
            victim: s(1),
        },
        "NAMED_TRANSFER_OWNERSHIP_PLAYER" => Action::NamedTransferOwnership {
            unit: s(0),
            player: s(1),
        },
        "NAMED_ENTER_NAMED" => Action::NamedEnterNamed {
            unit: s(0),
            target: s(1),
        },
        "TECHTREE_MODIFY_BUILDABILITY_OBJECT" => Action::ModifyBuildability {
            template: s(0),
            status: int(1),
        },
        "NAMED_SET_STEALTH_ENABLED" | "TEAM_SET_STEALTH_ENABLED" => Action::SetStealthEnabled {
            target: s(0),
            team: name == "TEAM_SET_STEALTH_ENABLED",
            enabled: int(1) != 0,
        },
        "CHOOSE_VICTIM_ALWAYS_USES_NORMAL" => Action::ChooseVictimAlwaysNormal { on: int(0) != 0 },
        "TEAM_LOAD_TRANSPORTS" => Action::TeamLoadTransports { team: s(0) },
        "SKIRMISH_MOVE_TO_APPROACH_PATH" => Action::MoveToApproachPath {
            team: s(0),
            path: s(1),
        },
        "SKIRMISH_FOLLOW_APPROACH_PATH" => Action::FollowApproachPath {
            team: s(0),
            path: s(1),
            as_team: int(2) != 0,
        },
        "TEAM_HUNT" => Action::TeamHunt { team: s(0) },
        "TEAM_FOLLOW_WAYPOINTS" | "TEAM_FOLLOW_WAYPOINTS_EXACT" => Action::TeamFollowWaypoints {
            team: s(0),
            path: s(1),
            as_team: int(2) != 0,
            exact: name == "TEAM_FOLLOW_WAYPOINTS_EXACT",
        },
        "NAMED_FOLLOW_WAYPOINTS" | "NAMED_FOLLOW_WAYPOINTS_EXACT" => Action::NamedFollowWaypoints {
            unit: s(0),
            path: s(1),
            exact: name == "NAMED_FOLLOW_WAYPOINTS_EXACT",
        },
        "TEAM_TRANSFER_TO_PLAYER" => Action::TransferTeam {
            team: s(0),
            player: s(1),
        },
        "CREATE_OBJECT" => Action::CreateObject {
            unit: String::new(),
            template: s(0),
            team: s(1),
            position: a.parameters[2].coord.unwrap_or_default(),
            angle: a.parameters[3].real,
        },
        "PLAYER_SET_OVERRIDE_RELATION_TO_TEAM" | "PLAYER_REMOVE_OVERRIDE_RELATION_TO_TEAM" => {
            Action::PlayerTeamRelation {
                player: s(0),
                team: s(1),
                relation: (name == "PLAYER_SET_OVERRIDE_RELATION_TO_TEAM")
                    .then(|| relationship(a.parameters[2].int)),
            }
        }
        "TEAM_SET_OVERRIDE_RELATION_TO_PLAYER" | "TEAM_REMOVE_OVERRIDE_RELATION_TO_PLAYER" => {
            Action::TeamPlayerRelation {
                team: s(0),
                player: s(1),
                relation: (name == "TEAM_SET_OVERRIDE_RELATION_TO_PLAYER")
                    .then(|| relationship(a.parameters[2].int)),
            }
        }
        "PLAYER_SET_MONEY" => Action::SetMoney {
            player: s(0),
            amount: a.parameters[1].int,
        },
        "TEAM_ATTACK_NAMED" => Action::TeamAttackNamed {
            team: s(0),
            unit: s(1),
        },
        "TEAM_GARRISON_SPECIFIC_BUILDING" => Action::TeamGarrisonBuilding {
            team: s(0),
            building: s(1),
        },
        "TEAM_GUARD_FOR_FRAMECOUNT" | "TEAM_IDLE_FOR_FRAMECOUNT" => Action::TeamIdleForFrames {
            team: s(0),
            frames: a.parameters[1].int,
        },
        "TEAM_WAIT_FOR_NOT_CONTAINED_ALL" | "TEAM_WAIT_FOR_NOT_CONTAINED_PARTIAL" => {
            Action::WaitForNotContained {
                team: s(0),
                all: name == "TEAM_WAIT_FOR_NOT_CONTAINED_ALL",
            }
        }
        "NAMED_USE_COMMANDBUTTON_ABILITY" => Action::NamedUseCommandButton {
            unit: s(0),
            ability: s(1),
        },
        "NAMED_USE_COMMANDBUTTON_ABILITY_ON_NAMED" => Action::NamedUseCommandButtonOnNamed {
            unit: s(0),
            ability: s(1),
            target: s(2),
        },
        "NAMED_HUNT" => Action::NamedHunt { unit: s(0) },
        "NAMED_CUSTOM_COLOR" => Action::NamedCustomColor {
            unit: s(0),
            color: int(1),
        },
        "OBJECT_CREATE_RADAR_EVENT" => Action::RadarEvent {
            at: rgenerals_sim::scripts::RadarAt::Unit { unit: s(0) },
            kind: int(1),
        },
        "TEAM_CREATE_RADAR_EVENT" => Action::RadarEvent {
            at: rgenerals_sim::scripts::RadarAt::Team { team: s(0) },
            kind: int(1),
        },
        "RADAR_CREATE_EVENT" => Action::RadarEvent {
            at: rgenerals_sim::scripts::RadarAt::Position {
                position: a.parameters[0].coord.unwrap_or_default(),
            },
            kind: int(1),
        },
        "SCREEN_SHAKE" => Action::ScreenShake { intensity: int(0) },
        "DISABLE_INPUT" | "ENABLE_INPUT" => Action::Input {
            enabled: name == "ENABLE_INPUT",
        },
        "COMMANDBAR_REMOVE_BUTTON_OBJECTTYPE" => Action::CommandBarButton {
            button: s(0),
            template: s(1),
            slot: None,
        },
        "COMMANDBAR_ADD_BUTTON_OBJECTTYPE_SLOT" => Action::CommandBarButton {
            button: s(0),
            template: s(1),
            slot: Some(int(2)),
        },
        "PLAY_SOUND_EFFECT_AT" => Action::PlaySoundAt {
            sound: s(0),
            waypoint: s(1),
        },
        "NAMED_FLASH" | "NAMED_FLASH_WHITE" | "TEAM_FLASH" | "TEAM_FLASH_WHITE" => Action::Flash {
            target: s(0),
            team: name.starts_with("TEAM"),
            seconds: int(1),
            white: name.ends_with("WHITE"),
        },
        "TEAM_KILL" => Action::TeamKill { team: s(0) },
        "IDLE_ALL_UNITS" => Action::IdleAllUnits,
        "NAMED_SET_SPECIAL_POWER_COUNTDOWN" => Action::NamedSetSpecialPowerCountdown {
            unit: s(0),
            power: s(1),
            seconds: int(2),
        },
        "UNIT_SPAWN_NAMED_LOCATION_ORIENTATION" => Action::CreateObject {
            unit: s(0),
            template: s(1),
            team: s(2),
            position: a.parameters[3].coord.unwrap_or_default(),
            angle: a.parameters[4].real,
        },
        "NAMED_FIRE_SPECIAL_POWER_AT_WAYPOINT" => Action::NamedFireSpecialPowerAtWaypoint {
            unit: s(0),
            power: s(1),
            waypoint: s(2),
        },
        "PLAYER_RELATES_PLAYER" => Action::PlayerRelatesPlayer {
            player: s(0),
            other: s(1),
            relation: relationship(a.parameters[2].int),
        },
        "PLAYER_GRANT_SCIENCE" => Action::GrantScience {
            player: s(0),
            science: s(1),
        },
        "PLAYER_SCIENCE_AVAILABILITY" => Action::ScienceAvailability {
            player: s(0),
            science: s(1),
            availability: s(2),
        },
        "MOVE_TEAM_TO" => Action::TeamMoveTo {
            team: s(0),
            waypoint: s(1),
        },
        "CREATE_UNNAMED_ON_TEAM_AT_WAYPOINT" => Action::CreateNamedOnTeam {
            unit: String::new(),
            template: s(0),
            team: s(1),
            waypoint: s(2),
        },
        "MOVE_NAMED_UNIT_TO" => Action::NamedMoveTo {
            unit: s(0),
            waypoint: s(1),
        },
        "NAMED_ATTACK_NAMED" => Action::NamedAttackNamed {
            unit: s(0),
            victim: s(1),
        },
        "NAMED_SET_HELD" => Action::NamedSetHeld {
            unit: s(0),
            held: int(1) != 0,
        },
        "TEAM_GUARD" => Action::TeamGuard { team: s(0) },
        "TEAM_GUARD_POSITION" => Action::TeamGuardPosition {
            team: s(0),
            waypoint: s(1),
        },
        "TEAM_DELETE" | "TEAM_DELETE_LIVING" => Action::TeamDelete {
            team: s(0),
            living: name == "TEAM_DELETE_LIVING",
        },
        "TEAM_SET_STATE" => Action::TeamSetState {
            team: s(0),
            state: s(1),
        },
        "NAMED_FACE_NAMED" | "NAMED_FACE_WAYPOINT" | "TEAM_FACE_NAMED" | "TEAM_FACE_WAYPOINT" => {
            Action::Face {
                who: s(0),
                team: name.starts_with("TEAM"),
                at: s(1),
                waypoint: name.ends_with("WAYPOINT"),
            }
        }
        "NAMED_STOP_SPECIAL_POWER_COUNTDOWN" | "NAMED_START_SPECIAL_POWER_COUNTDOWN" => {
            Action::NamedPauseSpecialPower {
                unit: s(0),
                power: s(1),
                pause: name == "NAMED_STOP_SPECIAL_POWER_COUNTDOWN",
            }
        }
        "ADD_TO_MSEC_TIMER" | "SUB_FROM_MSEC_TIMER" => Action::AdjustSecondsTimer {
            counter: s(1),
            seconds: a.parameters[0].real,
            add: name == "ADD_TO_MSEC_TIMER",
        },
        "UNIT_IDLE_FOR_FRAMECOUNT" => Action::UnitIdleForFrames {
            unit: s(0),
            frames: int(1),
        },
        "TEAM_GUARD_OBJECT" => Action::TeamGuardObject {
            team: s(0),
            unit: s(1),
        },
        "SET_BASE_CONSTRUCTION_SPEED" => Action::TeamDelaySeconds {
            player: s(0),
            seconds: int(1),
        },
        "NAMED_USE_COMMANDBUTTON_ABILITY_USING_WAYPOINT_PATH" => {
            Action::NamedUseCommandButtonOnPath {
                unit: s(0),
                ability: s(1),
                path: s(2),
            }
        }
        "NAMED_EXIT_BUILDING" | "TEAM_EXIT_ALL_BUILDINGS" => Action::ExitBuilding {
            who: s(0),
            team: name == "TEAM_EXIT_ALL_BUILDINGS",
        },
        "PLAYER_EXIT_ALL_BUILDINGS" => Action::PlayerExitAllBuildings { player: s(0) },
        "NAMED_GUARD" => Action::NamedGuard { unit: s(0) },
        "SET_DEFAULT_ATTACK_PRIORITY" => Action::SetDefaultAttackPriority {
            set: s(0),
            priority: int(1),
        },
        "NAMED_FIRE_SPECIAL_POWER_AT_NAMED" => Action::NamedFireSpecialPowerAtNamed {
            unit: s(0),
            power: s(1),
            target: s(2),
        },
        "PLAYER_PURCHASE_SCIENCE" => Action::PlayerPurchaseScience {
            player: s(0),
            science: s(1),
        },
        "MAP_SWITCH_BORDER" => Action::MapSwitchBorder { index: int(0) },
        "WATER_CHANGE_HEIGHT" => Action::WaterChangeHeight {
            water: s(0),
            height: a.parameters[1].real,
            seconds: None,
            damage: 999_999.9,
        },
        "WATER_CHANGE_HEIGHT_OVER_TIME" => Action::WaterChangeHeight {
            water: s(0),
            height: a.parameters[1].real,
            seconds: Some(a.parameters[2].real),
            damage: a.parameters[3].real,
        },
        "RADAR_DISABLE" | "RADAR_ENABLE" => Action::RadarHidden {
            hidden: name == "RADAR_DISABLE",
        },
        "REFRESH_RADAR" => Action::RefreshRadar,
        "PLAYER_REPAIR_NAMED_STRUCTURE" => Action::PlayerRepairStructure {
            player: s(0),
            structure: s(1),
        },
        "SOUND_PLAY_NAMED" => Action::SoundPlayNamed {
            sound: s(0),
            unit: s(1),
        },
        "SUSPEND_BACKGROUND_SOUNDS" | "RESUME_BACKGROUND_SOUNDS" => Action::SuspendSounds {
            suspend: name == "SUSPEND_BACKGROUND_SOUNDS",
        },
        "CAMEO_FLASH" => Action::CameoFlash {
            button: s(0),
            seconds: int(1),
        },
        "RESUME_SUPPLY_TRUCKING" => Action::ResumeSupplyTrucking,
        "DEBUG_MESSAGE_BOX" | "DEBUG_STRING" | "SOUND_AMBIENT_PAUSE" | "SOUND_AMBIENT_RESUME" => {
            Action::NoEffect
        }
        "PLAYER_TRANSFER_OWNERSHIP_PLAYER" => Action::PlayerTransferOwnership {
            from: s(0),
            to: s(1),
        },
        "SET_TRAIN_HELD" => Action::SetTrainHeld {
            unit: s(0),
            held: int(1) != 0,
        },
        "NAMED_SET_UNMANNED_STATUS" | "TEAM_SET_UNMANNED_STATUS" => Action::SetUnmanned {
            target: s(0),
            team: name == "TEAM_SET_UNMANNED_STATUS",
        },
        "DELETE_ALL_UNMANNED" => Action::DeleteAllUnmanned,
        "PLAYER_ADD_RANKLEVEL" => Action::AddRankLevel {
            player: s(0),
            delta: int(1),
        },
        "NAMED_SET_EVAC_LEFT_OR_RIGHT" => Action::NamedSetEvacDisposition {
            unit: s(0),
            disposition: int(1),
        },
        "NAMED_SET_STOPPING_DISTANCE" | "SET_STOPPING_DISTANCE" => Action::SetStoppingDistance {
            target: s(0),
            team: name == "SET_STOPPING_DISTANCE",
            distance: a.parameters[1].real,
        },
        "UNIT_DESTROY_ALL_CONTAINED" => Action::DestroyAllContained { unit: s(0) },
        "DAMAGE_MEMBERS_OF_TEAM" => Action::DamageTeamMembers {
            team: s(0),
            amount: a.parameters[1].real,
        },
        "NAMED_SET_BOOBYTRAPPED" => Action::NamedSetBoobyTrapped {
            template: s(0),
            unit: s(1),
        },
        "TEAM_REMOVE_ALL_OVERRIDE_RELATIONS" => {
            Action::TeamRemoveAllOverrideRelations { team: s(0) }
        }
        "NAMED_GARRISON_NEAREST_BUILDING" => Action::NamedGarrisonNearest { unit: s(0) },
        "UNIT_MOVE_TOWARDS_NEAREST_OBJECT_TYPE" => Action::UnitMoveTowardsNearest {
            unit: s(0),
            types: s(1),
            area: s(2),
        },
        "TEAM_GUARD_SUPPLY_CENTER" => Action::TeamGuardSupplyCenter {
            team: s(0),
            supplies: int(1),
        },
        "NAMED_GARRISON_SPECIFIC_BUILDING" => Action::NamedGarrisonBuilding {
            unit: s(0),
            building: s(1),
        },
        "NAMED_ATTACK_AREA" => Action::NamedAttackArea {
            unit: s(0),
            area: s(1),
        },
        "NAMED_STOP" => Action::NamedStop { unit: s(0) },
        "EXIT_SPECIFIC_BUILDING" => Action::ExitSpecificBuilding { building: s(0) },
        "SCRIPTING_OVERRIDE_HULK_LIFETIME" => Action::HulkLifetime {
            seconds: a.parameters[0].real,
        },
        "NAMED_SET_TOPPLE_DIRECTION" => Action::NamedToppleDirection {
            unit: s(0),
            direction: a.parameters[1].coord.unwrap_or_default(),
        },
        "ENABLE_SCORING" | "DISABLE_SCORING" => Action::Scoring {
            enabled: name == "ENABLE_SCORING",
        },
        "TEAM_SET_BOOBYTRAPPED" => Action::TeamSetBoobyTrapped {
            template: s(0),
            team: s(1),
        },
        "TEAM_USE_COMMANDBUTTON_ABILITY_ON_NAMED" => Action::TeamUseCommandButtonOnNamed {
            team: s(0),
            ability: s(1),
            target: s(2),
        },
        "TEAM_WANDER_IN_PLACE" => Action::TeamWanderInPlace { team: s(0) },
        "PLAYER_SELECT_SKILLSET" => Action::PlayerSelectSkillset {
            player: s(0),
            skillset: int(1),
        },
        "NAMED_EXIT_ALL" => Action::NamedExitAll { unit: s(0) },
        "MAP_REVEAL_ALL_PERM" => Action::MapRevealAllPermanently { player: s(0) },
        "MAP_REVEAL_ALL" | "MAP_REVEAL_ALL_UNDO_PERM" | "MAP_SHROUD_ALL" => Action::MapEntire {
            player: s(0),
            change: match name {
                "MAP_REVEAL_ALL" => MapChange::Reveal,
                "MAP_REVEAL_ALL_UNDO_PERM" => MapChange::UndoPermanentReveal,
                _ => MapChange::Shroud,
            },
        },
        "MAP_REVEAL_AT_WAYPOINT" | "MAP_SHROUD_AT_WAYPOINT" => Action::MapAtWaypoint {
            waypoint: s(0),
            radius: a.parameters[1].real,
            player: s(2),
            shroud: name == "MAP_SHROUD_AT_WAYPOINT",
        },
        "MAP_REVEAL_PERMANENTLY_AT_WAYPOINT" => Action::MapRevealNamed {
            waypoint: s(0),
            radius: a.parameters[1].real,
            player: s(2),
            name: s(3),
        },
        "MAP_UNDO_REVEAL_PERMANENTLY_AT_WAYPOINT" => Action::MapUndoRevealNamed { name: s(0) },
        "CAMERA_FOLLOW_NAMED" => Action::CameraLock {
            unit: s(0),
            snap: a.parameters.get(1).is_some_and(|p| p.int != 0),
            tether: None,
        },
        "CAMERA_TETHER_NAMED" => Action::CameraLock {
            unit: s(0),
            snap: int(1) != 0,
            tether: Some(a.parameters[2].real),
        },
        "CAMERA_STOP_FOLLOW" | "CAMERA_STOP_TETHER_NAMED" => Action::Camera {
            request: CameraRequest::Unlock,
        },
        "MOVE_CAMERA_TO" => Action::MoveCameraTo {
            waypoint: s(0),
            seconds: a.parameters[1].real,
            stutter: a.parameters[2].real,
            ease_in: a.parameters[3].real,
            ease_out: a.parameters[4].real,
        },
        "CAMERA_MOD_LOOK_TOWARD" => Action::CameraLookToward { waypoint: s(0) },
        "MOVE_CAMERA_ALONG_WAYPOINT_PATH" => Action::MoveCameraAlongPath {
            waypoint: s(0),
            seconds: a.parameters[1].real,
            stutter: a.parameters[2].real,
            ease_in: a.parameters[3].real,
            ease_out: a.parameters[4].real,
        },
        "SETUP_CAMERA" => Action::SetupCamera {
            waypoint: s(0),
            zoom: a.parameters[1].real,
            pitch: a.parameters[2].real,
            look_toward: s(3),
        },
        "RESET_CAMERA" => Action::ResetCamera {
            waypoint: s(0),
            seconds: a.parameters[1].real,
            ease_in: a.parameters[2].real,
            ease_out: a.parameters[3].real,
        },
        "CAMERA_MOD_FINAL_LOOK_TOWARD" => Action::CameraFinalLookToward { waypoint: s(0) },
        "CAMERA_LOOK_TOWARD_WAYPOINT" => Action::CameraRotateToward {
            waypoint: s(0),
            seconds: a.parameters[1].real,
            ease_in: a.parameters[2].real,
            ease_out: a.parameters[3].real,
            reverse: int(4) != 0,
        },
        "CAMERA_LOOK_TOWARD_OBJECT" => Action::CameraLookTowardObject {
            unit: s(0),
            seconds: a.parameters[1].real,
            hold: a.parameters[2].real,
            ease_in: a.parameters[3].real,
            ease_out: a.parameters[4].real,
        },
        "ZOOM_CAMERA" | "PITCH_CAMERA" | "ROTATE_CAMERA" => {
            let value = a.parameters[0].real;
            let milliseconds = (a.parameters[1].real * 1000.0).trunc();
            let ease_in = a.parameters[2].real * 1000.0;
            let ease_out = a.parameters[3].real * 1000.0;
            Action::Camera {
                request: match name {
                    "ZOOM_CAMERA" => CameraRequest::Zoom {
                        value,
                        milliseconds,
                        ease_in,
                        ease_out,
                    },
                    "PITCH_CAMERA" => CameraRequest::Pitch {
                        value,
                        milliseconds,
                        ease_in,
                        ease_out,
                    },
                    _ => CameraRequest::Rotate {
                        rotations: value,
                        milliseconds,
                        ease_in,
                        ease_out,
                    },
                },
            }
        }
        "CAMERA_MOD_SET_FINAL_ZOOM" | "CAMERA_MOD_SET_FINAL_PITCH" => {
            let value = a.parameters[0].real;
            let ease_in = a.parameters[1].real;
            let ease_out = a.parameters[2].real;
            Action::Camera {
                request: if name == "CAMERA_MOD_SET_FINAL_ZOOM" {
                    CameraRequest::FinalZoom {
                        value,
                        ease_in,
                        ease_out,
                    }
                } else {
                    CameraRequest::FinalPitch {
                        value,
                        ease_in,
                        ease_out,
                    }
                },
            }
        }
        "CAMERA_MOD_FREEZE_ANGLE" => Action::Camera {
            request: CameraRequest::FreezeAngle,
        },
        "CAMERA_MOD_SET_ROLLING_AVERAGE" => Action::Camera {
            request: CameraRequest::RollingAverage { frames: int(0) },
        },
        "CAMERA_LETTERBOX_BEGIN" | "CAMERA_LETTERBOX_END" => Action::Camera {
            request: CameraRequest::LetterBox {
                on: name == "CAMERA_LETTERBOX_BEGIN",
            },
        },
        "CAMERA_ADD_SHAKER_AT" => Action::CameraShakerAt {
            waypoint: s(0),
            amplitude: a.parameters[1].real,
            seconds: a.parameters[2].real,
            radius: a.parameters[3].real,
        },
        "CAMERA_MOTION_BLUR" => Action::Camera {
            request: CameraRequest::MotionBlur {
                zoom_in: int(0) != 0,
                saturate: int(1) != 0,
                jump: None,
            },
        },
        "CAMERA_MOTION_BLUR_JUMP" => Action::CameraMotionBlurJump {
            waypoint: s(0),
            saturate: int(1) != 0,
        },
        "CAMERA_MOTION_BLUR_END_FOLLOW" => Action::Camera {
            request: CameraRequest::MotionBlurEndFollow,
        },
        "CAMERA_MOTION_BLUR_FOLLOW" => Action::Camera {
            request: CameraRequest::MotionBlurFollow { factor: int(0) },
        },
        "CAMERA_SET_DEFAULT" => Action::Camera {
            request: CameraRequest::Default {
                max_height: a.parameters[2].real,
            },
        },
        "SET_VISUAL_SPEED_MULTIPLIER" => Action::Camera {
            request: CameraRequest::TimeMultiplier { value: int(0) },
        },
        "CAMERA_MOD_SET_FINAL_SPEED_MULTIPLIER" => Action::Camera {
            request: CameraRequest::FinalTimeMultiplier { value: int(0) },
        },
        "MOVE_CAMERA_TO_SELECTION" => Action::Camera {
            request: CameraRequest::FinalMoveToSelection,
        },
        "CAMERA_ENABLE_SLAVE_MODE" => Action::CameraSlave {
            unit: s(0),
            bone: s(1),
        },
        "CAMERA_DISABLE_SLAVE_MODE" => Action::Camera {
            request: CameraRequest::Unslave,
        },
        // doCameraMoveHome and doCameraSetAudibleDistance are empty.
        "CAMERA_MOVE_HOME" | "CAMERA_SET_AUDIBLE_DISTANCE" => Action::NoOp,
        "CAMERA_BW_MODE_BEGIN" | "CAMERA_BW_MODE_END" => Action::Camera {
            request: CameraRequest::BlackWhite {
                begin: name == "CAMERA_BW_MODE_BEGIN",
                frames: a.parameters.first().map_or(0, |p| p.int),
            },
        },
        "CREATE_REINFORCEMENT_TEAM" => Action::CreateReinforcementTeam {
            team: s(0),
            waypoint: s(1),
        },
        "CREATE_NAMED_ON_TEAM_AT_WAYPOINT" => Action::CreateNamedOnTeam {
            unit: s(0),
            template: s(1),
            team: s(2),
            waypoint: s(3),
        },
        "TEAM_GUARD_IN_TUNNEL_NETWORK" => Action::TeamGuardInTunnelNetwork { team: s(0) },
        "TEAM_ENTER_NAMED" => Action::TeamEnterNamed {
            team: s(0),
            unit: s(1),
        },
        "TEAM_EXIT_ALL" => Action::TeamExitAll { team: s(0) },
        "TEAM_USE_COMMANDBUTTON_ABILITY" => Action::TeamUseCommandButton {
            team: s(0),
            ability: s(1),
        },
        "TEAM_ALL_USE_COMMANDBUTTON_ON_NEAREST_OBJECTTYPE" => {
            Action::TeamUseCommandButtonOnNearestType {
                team: s(0),
                ability: s(1),
                object_type: s(2),
            }
        }
        "WAREHOUSE_SET_VALUE" => Action::WarehouseSetValue {
            warehouse: s(0),
            cash: int(1),
        },
        "OBJECTLIST_ADDOBJECTTYPE" | "OBJECTLIST_REMOVEOBJECTTYPE" => Action::AddObjectType {
            list: s(0),
            object: s(1),
            remove: name == "OBJECTLIST_REMOVEOBJECTTYPE",
        },
        "NAMED_ADD_SPECIAL_POWER_COUNTDOWN" => Action::NamedAddSpecialPowerCountdown {
            unit: s(0),
            power: s(1),
            seconds: int(2),
        },
        "PLAYER_ADD_SKILLPOINTS" => Action::AddSkillPoints {
            player: s(0),
            points: int(1),
        },
        "TEAM_REMOVE_OVERRIDE_RELATION_TO_TEAM" => Action::TeamRemoveOverrideRelationToTeam {
            team: s(0),
            other: s(1),
        },
        "NAMED_RECEIVE_UPGRADE" => Action::NamedReceiveUpgrade {
            unit: s(0),
            upgrade: s(1),
        },
        "PLAYER_ENABLE_FACTORIES" | "PLAYER_DISABLE_FACTORIES" => Action::PlayerObjectsEnabled {
            player: s(0),
            object: s(1),
            enabled: name == "PLAYER_ENABLE_FACTORIES",
        },
        "QUICKVICTORY" => Action::QuickVictory,
        "TEAM_SPIN_FOR_FRAMECOUNT" => Action::TeamSpinForFrames {
            team: s(0),
            frames: int(1),
        },
        "UNIT_GUARD_FOR_FRAMECOUNT" => Action::UnitGuardForFrames {
            unit: s(0),
            frames: int(1),
        },
        "PLAYER_GARRISON_ALL_BUILDINGS" => Action::PlayerGarrisonAll { player: s(0) },
        // doCollectNearbyForTeam is unimplemented and doCreateTeamFromCapturedUnits
        // only looks up the team.
        "TEAM_COLLECT_NEARBY_FOR_TEAM" | "PLAYER_CREATE_TEAM_FROM_CAPTURED_UNITS" => Action::NoOp,
        "TEAM_ALL_USE_COMMANDBUTTON_ON_NAMED" => Action::TeamAllUseCommandButtonOnNamed {
            team: s(0),
            ability: s(1),
            unit: s(2),
        },
        "TEAM_ALL_USE_COMMANDBUTTON_ON_NEAREST_ENEMY_UNIT"
        | "TEAM_ALL_USE_COMMANDBUTTON_ON_NEAREST_GARRISONED_BUILDING"
        | "TEAM_ALL_USE_COMMANDBUTTON_ON_NEAREST_KINDOF"
        | "TEAM_ALL_USE_COMMANDBUTTON_ON_NEAREST_ENEMY_BUILDING"
        | "TEAM_ALL_USE_COMMANDBUTTON_ON_NEAREST_ENEMY_BUILDING_CLASS" => {
            let kinds = rgenerals_assets::data::table::names("KindOfMaskType::s_bitNameList");
            let kind = name.ends_with("KINDOF") || name.ends_with("CLASS");
            let kind = kind.then(|| {
                usize::try_from(int(2))
                    .ok()
                    .and_then(|k| kinds.and_then(|n| n.get(k)))
                    .map(|k| k.to_string())
            });
            match kind {
                // An unknown KindOf bit matches nothing.
                Some(None) => Action::NoOp,
                kind => Action::TeamUseCommandButtonOnNearestEnemy {
                    team: s(0),
                    ability: s(1),
                    filter: rgenerals_sim::scripts::EnemyFilter {
                        structure: name.contains("BUILDING"),
                        garrisonable: name.ends_with("GARRISONED_BUILDING"),
                        kind: kind.flatten(),
                    },
                },
            }
        }
        // Other comparisons leave the original's location unset (not ported).
        // DEBUG_CRASH_BOX shows a message only in debug builds; the obsolete actions
        // have no case (the default does nothing).
        "DEBUG_CRASH_BOX" | "OBSOLETE_SCRIPT_1" | "OBSOLETE_SCRIPT_2" => Action::NoOp,
        "NAMED_FIRE_WEAPON_FOLLOWING_WAYPOINT_PATH" => Action::NamedFireWeaponFollowingPath {
            unit: s(0),
            path: s(1),
        },
        "SKIRMISH_ATTACK_NEAREST_GROUP_WITH_VALUE" => match Comparison::from_index(int(1)) {
            Some(Comparison::GreaterEqual | Comparison::Greater) => Action::AttackNearestValue {
                team: s(0),
                value: int(2),
            },
            _ => Action::NoOp,
        },
        "SKIRMISH_PERFORM_COMMANDBUTTON_ON_MOST_VALUABLE_OBJECT" => {
            Action::CommandButtonOnMostValuable {
                team: s(0),
                ability: s(1),
                range: a.parameters[2].real,
            }
        }
        "SKIRMISH_FIRE_SPECIAL_POWER_AT_MOST_COST" => Action::FireSpecialPowerAtMostCost {
            player: s(0),
            power: s(1),
        },
        "PLAYER_SET_RANKLEVEL" => Action::SetRankLevel {
            player: s(0),
            level: int(1),
        },
        "PLAYER_GIVE_MONEY" => Action::GiveMoney {
            player: s(0),
            amount: int(1),
        },
        "SET_TREE_SWAY" => Action::SetTreeSway {
            direction: a.parameters[0].real,
            intensity: a.parameters[1].real,
            lean: a.parameters[2].real,
            period: int(3),
            randomness: a.parameters[4].real,
        },
        "MUSIC_SET_TRACK" => Action::MusicSetTrack {
            track: s(0),
            fade_out: int(1) != 0,
            fade_in: int(2) != 0,
        },
        "SET_RANDOM_MSEC_TIMER" => Action::SetRandomTimer {
            counter: s(0),
            low: a.parameters[1].real,
            high: a.parameters[2].real,
        },
        "TEAM_STOP" => Action::TeamStop {
            team: s(0),
            disband: false,
        },
        "TEAM_STOP_AND_DISBAND" => Action::TeamStop {
            team: s(0),
            disband: true,
        },
        "TEAM_ATTACK_AREA" => Action::TeamAttackArea {
            team: s(0),
            area: s(1),
        },
        "TEAM_AVAILABLE_FOR_RECRUITMENT" => Action::TeamRecruitable {
            team: s(0),
            recruitable: int(1) != 0,
        },
        "TEAM_PARTIAL_USE_COMMANDBUTTON" => Action::TeamPartialUseCommandButton {
            percentage: a.parameters[0].real,
            team: s(1),
            ability: s(2),
        },
        "TEAM_CAPTURE_NEAREST_UNOWNED_FACTION_UNIT" => {
            Action::TeamCaptureNearestUnmanned { team: s(0) }
        }
        "SET_RANDOM_TIMER" => Action::SetRandomFrameTimer {
            counter: s(0),
            low: a.parameters[1].int,
            high: a.parameters[2].int,
        },
        "NAMED_DAMAGE" => Action::NamedDamage {
            unit: s(0),
            amount: int(1),
        },
        "NAMED_DELETE" => Action::NamedDelete { unit: s(0) },
        "NAMED_KILL" => Action::NamedKill { unit: s(0) },
        "CAMERA_FADE_ADD"
        | "CAMERA_FADE_SUBTRACT"
        | "CAMERA_FADE_SATURATE"
        | "CAMERA_FADE_MULTIPLY" => {
            use rgenerals_sim::scripts::FadeKind;
            Action::CameraFade {
                kind: match ACTIONS[a.kind].value {
                    "CAMERA_FADE_ADD" => FadeKind::Add,
                    "CAMERA_FADE_SUBTRACT" => FadeKind::Subtract,
                    "CAMERA_FADE_SATURATE" => FadeKind::Saturate,
                    _ => FadeKind::Multiply,
                },
                min: a.parameters[0].real,
                max: a.parameters[1].real,
                frames: [int(2), int(3), int(4)],
            }
        }
        "PLAY_SOUND_EFFECT" => Action::PlaySound { sound: s(0) },
        "TEAM_WANDER" => Action::TeamWander {
            team: s(0),
            path: s(1),
        },
        "SOUND_SET_VOLUME" => volume(0),
        "SPEECH_SET_VOLUME" => volume(1),
        "MUSIC_SET_VOLUME" => volume(2),
        "EVA_SET_ENABLED_DISABLED" => set(Setting::Eva { on: int(0) != 0 }),
        "ENABLE_SPECIAL_POWER_DISPLAY" => set(Setting::SuperweaponDisplay { on: true }),
        "DISABLE_SPECIAL_POWER_DISPLAY" => set(Setting::SuperweaponDisplay { on: false }),
        "ENABLE_BORDER_SHROUD" => set(Setting::BorderShroud { on: true }),
        "DISABLE_BORDER_SHROUD" => set(Setting::BorderShroud { on: false }),
        "OPTIONS_SET_OCCLUSION_MODE" => set(Setting::BehindBuildingMarkers { on: int(0) != 0 }),
        "OPTIONS_SET_DRAWICON_UI_MODE" => set(Setting::DrawIconUi { on: int(0) != 0 }),
        "OPTIONS_SET_PARTICLE_CAP_MODE" => set(Setting::DynamicLod { on: int(0) != 0 }),
        "SHOW_WEATHER" => set(Setting::Weather { on: int(0) != 0 }),
        // setAudioEventEnabled: a volume override of 0, or its restore.
        "SOUND_DISABLE_TYPE" => Action::AudioVolume {
            event: s(0),
            percent: 0.0,
        },
        "SOUND_ENABLE_TYPE" => Action::AudioVolume {
            event: s(0),
            percent: -100.0,
        },
        "NAMED_USE_COMMANDBUTTON_ABILITY_AT_WAYPOINT" => Action::NamedUseCommandButtonAtWaypoint {
            unit: s(0),
            ability: s(1),
            waypoint: s(2),
        },
        "PLAYER_SET_RANKLEVELLIMIT" => Action::SetRankLevelLimit { level: int(0) },
        "TEAM_PANIC" => Action::TeamPanic {
            team: s(0),
            path: s(1),
        },
        "SET_CAVE_INDEX" => Action::SetCaveIndex {
            cave: s(0),
            index: int(1),
        },
        "AUDIO_OVERRIDE_VOLUME_TYPE" => Action::AudioVolume {
            event: s(0),
            percent: a.parameters[1].real,
        },
        "AUDIO_RESTORE_VOLUME_TYPE" => Action::AudioVolume {
            event: s(0),
            percent: -100.0,
        },
        "AUDIO_RESTORE_VOLUME_ALL_TYPE" => Action::AudioVolume {
            event: String::new(),
            percent: -100.0,
        },
        "NAMED_SET_REPULSOR" => Action::NamedSetRepulsor {
            unit: s(0),
            on: int(1) != 0,
        },
        "TEAM_SET_REPULSOR" => Action::TeamSetRepulsor {
            team: s(0),
            on: int(1) != 0,
        },
        // Relationship: ENEMIES 0, NEUTRAL 1, ALLIES 2.
        "TEAM_SET_OVERRIDE_RELATION_TO_TEAM" => Action::TeamSetOverrideRelationToTeam {
            team: s(0),
            other: s(1),
            relation: relationship(int(2)),
        },
        "TEAM_SET_ATTITUDE" => Action::TeamSetAttitude {
            team: s(0),
            attitude: a.parameters[1].int,
        },
        "TEAM_STOP_SEQUENTIAL_SCRIPT" => Action::TeamStopSequential { team: s(0) },
        "RECRUIT_TEAM" => Action::RecruitTeam {
            team: s(0),
            radius: a.parameters[1].real,
        },
        "SKIRMISH_WAIT_FOR_COMMANDBUTTON_AVAILABLE_ALL"
        | "SKIRMISH_WAIT_FOR_COMMANDBUTTON_AVAILABLE_PARTIAL" => Action::WaitForCommandButtonAll {
            team: s(1),
            button: s(2),
            all: name == "SKIRMISH_WAIT_FOR_COMMANDBUTTON_AVAILABLE_ALL",
        },
        "AI_PLAYER_BUILD_TYPE_NEAREST_TEAM" => Action::BuildNearestTeam {
            player: s(0),
            object: s(1),
            team: s(2),
        },
        "TEAM_INCREASE_PRIORITY" => Action::TeamPriority {
            team: s(0),
            success: true,
        },
        "TEAM_DECREASE_PRIORITY" => Action::TeamPriority {
            team: s(0),
            success: false,
        },
        "TEAM_MERGE_INTO_TEAM" => Action::TeamMerge {
            source: s(0),
            target: s(1),
        },
        "TEAM_HUNT_WITH_COMMAND_BUTTON" => Action::TeamHuntWithButton {
            team: s(0),
            ability: s(1),
        },
        "TEAM_GARRISON_NEAREST_BUILDING" => Action::TeamGarrisonNearest { team: s(0) },
        "TEAM_MOVE_TOWARDS_NEAREST_OBJECT_TYPE" => Action::TeamMoveTowardsNearest {
            team: s(0),
            types: s(1),
            area: s(2),
        },
        "PLAYER_SELL_EVERYTHING" => Action::SellEverything { player: s(0) },
        "SKIRMISH_BUILD_BUILDING" => Action::BuildBuilding { template: s(0) },
        "SKIRMISH_BUILD_BASE_DEFENSE_FRONT" => Action::BuildBaseDefense { flank: false },
        "SKIRMISH_BUILD_BASE_DEFENSE_FLANK" => Action::BuildBaseDefense { flank: true },
        "SKIRMISH_BUILD_STRUCTURE_FRONT" | "SKIRMISH_BUILD_STRUCTURE_FLANK" => {
            Action::BuildBaseStructure {
                template: s(0),
                flank: ACTIONS[a.kind].value.ends_with("FLANK"),
            }
        }
        "SET_ATTACK_PRIORITY_THING" => Action::SetAttackPriorityThing {
            set: s(0),
            types: s(1),
            priority: int(2),
        },
        "TEAM_APPLY_ATTACK_PRIORITY_SET" => Action::TeamApplyAttackPrioritySet {
            team: s(0),
            set: s(1),
        },
        "AI_PLAYER_BUILD_UPGRADE" => Action::BuildUpgrade {
            player: s(0),
            upgrade: s(1),
        },
        "AI_PLAYER_BUILD_SUPPLY_CENTER" => Action::BuildSupplyCenter {
            player: s(0),
            template: s(1),
            cash: int(2),
        },
        "PLAYER_ENABLE_BASE_CONSTRUCTION" | "PLAYER_DISABLE_BASE_CONSTRUCTION" => {
            Action::BaseConstruction {
                player: s(0),
                enabled: !ACTIONS[a.kind].value.contains("DISABLE"),
            }
        }
        "PLAYER_ENABLE_UNIT_CONSTRUCTION" | "PLAYER_DISABLE_UNIT_CONSTRUCTION" => {
            Action::UnitConstruction {
                player: s(0),
                enabled: !ACTIONS[a.kind].value.contains("DISABLE"),
            }
        }
        "FREEZE_TIME" | "UNFREEZE_TIME" => Action::FreezeTime {
            frozen: name == "FREEZE_TIME",
        },
        "CAMERA_MOD_FREEZE_TIME" => Action::CameraFreezeTime,
        "DRAW_SKYBOX_BEGIN" | "DRAW_SKYBOX_END" => Action::DrawSkyBox {
            draw: ACTIONS[a.kind].value.ends_with("BEGIN"),
        },
        "SET_INFANTRY_LIGHTING_OVERRIDE" => {
            let scale = a.parameters[0].real;
            set(Setting::InfantryLighting {
                scale: (scale != -1.0).then_some(scale),
            })
        }
        "RESET_INFANTRY_LIGHTING_OVERRIDE" => set(Setting::InfantryLighting { scale: None }),
        "RADAR_FORCE_ENABLE" | "RADAR_REVERT_TO_NORMAL" => Action::RadarForce {
            on: ACTIONS[a.kind].value == "RADAR_FORCE_ENABLE",
        },
        "ENABLE_OBJECT_SOUND" | "DISABLE_OBJECT_SOUND" => Action::ObjectSound {
            unit: s(0),
            enable: ACTIONS[a.kind].value == "ENABLE_OBJECT_SOUND",
        },
        "SPEECH_PLAY" => Action::SpeechPlay {
            dialog: s(0),
            overlap: int(1) != 0,
        },
        "SHOW_MILITARY_CAPTION" => Action::Ui {
            request: UiRequest::Caption {
                label: s(0),
                milliseconds: int(1),
            },
        },
        "DISPLAY_CINEMATIC_TEXT" => Action::Ui {
            request: UiRequest::CinematicText {
                label: s(0),
                font: s(1),
                seconds: int(2),
            },
        },
        "MOVIE_PLAY_FULLSCREEN" | "MOVIE_PLAY_RADAR" => Action::Ui {
            request: UiRequest::Movie {
                name: s(0),
                radar: name == "MOVIE_PLAY_RADAR",
            },
        },
        "NAMED_SET_EMOTICON" => Action::NamedEmoticon {
            unit: s(0),
            emoticon: s(1),
            seconds: a.parameters[2].real,
        },
        "TEAM_SET_EMOTICON" => Action::TeamEmoticon {
            team: s(0),
            emoticon: s(1),
            seconds: a.parameters[2].real,
        },
        "OBJECT_FORCE_SELECT" => Action::ForceSelect {
            team: s(0),
            template: s(1),
            center: int(2) != 0,
            sound: s(3),
        },
        "DISPLAY_TEXT" => Action::Ui {
            request: UiRequest::Message { label: s(0) },
        },
        "INGAME_POPUP_MESSAGE" => Action::Ui {
            request: UiRequest::Popup {
                label: s(0),
                x: int(1),
                y: int(2),
                width: int(3),
                pause: int(4) != 0,
            },
        },
        "DISPLAY_COUNTDOWN_TIMER" | "DISPLAY_COUNTER" => Action::ShowNamedTimer {
            counter: s(0),
            text: s(1),
            countdown: ACTIONS[a.kind].value == "DISPLAY_COUNTDOWN_TIMER",
        },
        "HIDE_COUNTDOWN_TIMER" | "HIDE_COUNTER" => Action::HideNamedTimer { counter: s(0) },
        "ENABLE_COUNTDOWN_TIMER_DISPLAY" | "DISABLE_COUNTDOWN_TIMER_DISPLAY" => {
            Action::NamedTimerDisplay {
                on: ACTIONS[a.kind].value == "ENABLE_COUNTDOWN_TIMER_DISPLAY",
            }
        }
        "VICTORY" => Action::EndGame {
            outcome: Outcome::Victory,
        },
        "DEFEAT" => Action::EndGame {
            outcome: Outcome::Defeat,
        },
        "LOCALDEFEAT" => Action::EndGame {
            outcome: Outcome::LocalDefeat,
        },
        name => Action::Unported { name: name.into() },
    }
}

/// AudioSettings' folders (`generateFilenamePrefix`) for play lengths.
struct AudioFolders {
    root: String,
    music: String,
    streaming: String,
    sounds: String,
    extension: String,
}
impl AudioFolders {
    fn new(catalog: &rgenerals_assets::data::Catalog) -> Self {
        let setting = |token: &str, default: &str| {
            catalog
                .of_kind("AudioSettings")
                .flat_map(|b| b.fields.iter().filter(|e| e.token == token))
                .filter_map(|e| match &e.value {
                    rgenerals_assets::data::Value::Str(s) => Some(s.clone()),
                    _ => None,
                })
                .last()
                .unwrap_or_else(|| default.into())
                .replace('\\', "/")
        };
        Self {
            root: setting("AudioRoot", "Data\\Audio"),
            music: setting("MusicFolder", "Tracks"),
            streaming: setting("StreamingFolder", "Speech"),
            sounds: setting("SoundsFolder", "Sounds"),
            extension: setting("SoundsExtension", "wav"),
        }
    }
    /// `getFileLengthMS` of the file under the folder, the localized one first
    /// (adjustForLocalization); MP3 by its frames, anything else as WAVE.
    fn length(
        &self,
        vfs: &rgenerals_assets::vfs::VirtualFileSystem,
        folder: &str,
        name: &str,
    ) -> Option<u32> {
        let paths = [
            format!("{}/{folder}/english/{name}", self.root),
            format!("{}/{folder}/{name}", self.root),
        ];
        paths.iter().find_map(|path| {
            let size = vfs.source(path).ok()?.size;
            let head = vfs.read_head(path, 16 * 1024).ok()?;
            if name.to_ascii_lowercase().ends_with(".mp3") {
                rgenerals_assets::mp3::duration_ms(&head, size)
            } else {
                rgenerals_assets::wav::duration_ms(&head, size)
            }
        })
    }
}
/// A string field's last value among the named definitions of the kinds.
fn audio_field(
    catalog: &rgenerals_assets::data::Catalog,
    kinds: &[&str],
    names: &[&str],
    field: &str,
) -> Option<String> {
    kinds
        .iter()
        .flat_map(|k| names.iter().flat_map(move |n| catalog.definitions(k, n)))
        .flat_map(|b| b.fields.iter().filter(|e| e.token == field))
        .filter_map(|e| match &e.value {
            rgenerals_assets::data::Value::Str(s) => Some(s.clone()),
            rgenerals_assets::data::Value::Tokens(t)
            | rgenerals_assets::data::Value::Strings(t) => Some(t.join(" ")),
            _ => None,
        })
        .next_back()
}
fn all_conditions(lists: &[List]) -> impl Iterator<Item = &Condition> {
    lists.iter().flat_map(|l| {
        let groups = l.groups.iter().flat_map(|g| &g.scripts);
        l.scripts
            .iter()
            .chain(groups)
            .flat_map(|s| s.conditions.iter().flatten())
    })
}

/// The play length (milliseconds) of each music track a MUSIC_TRACK_HAS_COMPLETED
/// waits on: the MusicTrack's Filename (DefaultMusicTrack's otherwise) under AudioRoot
/// and MusicFolder, the localized file first (generateFilename, adjustForLocalization).
pub fn music_lengths(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    catalog: &rgenerals_assets::data::Catalog,
    lists: &[List],
) -> Vec<(String, u32)> {
    let folders = AudioFolders::new(catalog);
    let mut out: Vec<(String, u32)> = vec![];
    for c in all_conditions(lists) {
        let Condition::MusicCompleted { track, .. } = c else {
            continue;
        };
        if out.iter().any(|(t, _)| t == track) {
            continue;
        }
        let names = ["DefaultMusicTrack", track.as_str()];
        let Some(name) = audio_field(catalog, &["MusicTrack"], &names, "Filename") else {
            continue;
        };
        if let Some(length) = folders.length(vfs, &folders.music, &name) {
            out.push((track.clone(), length));
        }
    }
    out
}

/// `getAudioLengthMS` of each event a HAS_FINISHED_SPEECH or HAS_FINISHED_AUDIO waits
/// on: a dialog event's Filename under the StreamingFolder, else a sound event's first
/// Sounds entry (its Attack and Decay files are not added).
pub fn audio_lengths(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    catalog: &rgenerals_assets::data::Catalog,
    lists: &[List],
) -> Vec<(String, u32)> {
    let folders = AudioFolders::new(catalog);
    let mut out: Vec<(String, u32)> = vec![];
    for c in all_conditions(lists) {
        let Condition::AudioCompleted { event, .. } = c else {
            continue;
        };
        if out.iter().any(|(e, _)| e == event) {
            continue;
        }
        let names = [event.as_str()];
        let length = match audio_field(catalog, &["DialogEvent"], &names, "Filename") {
            Some(file) => folders.length(vfs, &folders.streaming, &file),
            None => audio_field(catalog, &["AudioEvent"], &names, "Sounds")
                .and_then(|s| s.split_whitespace().next().map(str::to_owned))
                .and_then(|sound| {
                    let file = format!("{sound}.{}", folders.extension);
                    folders.length(vfs, &folders.sounds, &file)
                }),
        };
        out.push((event.clone(), length.unwrap_or(0)));
    }
    out
}

/// Template names the ported actions and conditions may create or count.
pub fn templates(lists: &[List]) -> Vec<String> {
    let mut names = vec![];
    for l in lists {
        let groups = l.groups.iter().flat_map(|g| &g.scripts);
        for s in l.scripts.iter().chain(groups) {
            for a in s.actions.iter().chain(&s.false_actions) {
                match a {
                    Action::BuildBuilding { template }
                    | Action::BuildBaseStructure { template, .. }
                    | Action::BuildSupplyCenter { template, .. }
                    | Action::CreateNamedOnTeam { template, .. } => names.push(template.clone()),
                    _ => {}
                }
            }
        }
    }
    names
}

/// The command buttons the scripts press (a dozer button builds its Object).
pub fn abilities(lists: &[List]) -> Vec<String> {
    let mut names = vec![];
    for l in lists {
        let groups = l.groups.iter().flat_map(|g| &g.scripts);
        for s in l.scripts.iter().chain(groups) {
            for a in s.actions.iter().chain(&s.false_actions) {
                match a {
                    Action::TeamPartialUseCommandButton { ability, .. }
                    | Action::NamedUseCommandButton { ability, .. }
                    | Action::NamedUseCommandButtonOnNamed { ability, .. }
                    | Action::NamedUseCommandButtonOnPath { ability, .. }
                    | Action::TeamUseCommandButtonOnNamed { ability, .. }
                    | Action::TeamUseCommandButton { ability, .. }
                    | Action::TeamUseCommandButtonOnNearestType { ability, .. }
                    | Action::TeamAllUseCommandButtonOnNamed { ability, .. }
                    | Action::TeamUseCommandButtonOnNearestEnemy { ability, .. }
                    | Action::CommandButtonOnMostValuable { ability, .. }
                    | Action::TeamHuntWithButton { ability, .. }
                    | Action::TeamUseCommandButtonAtWaypoint { ability, .. }
                    | Action::NamedUseCommandButtonAtWaypoint { ability, .. } => {
                        names.push(ability.clone())
                    }
                    _ => {}
                }
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use rgenerals_assets::map::scripts::{PARAMETER_TYPES, ParameterType, index};

    fn parameter(kind: &str, string: &str) -> Parameter {
        Parameter {
            kind: ParameterType(PARAMETER_TYPES.iter().position(|t| *t == kind).unwrap() as u8),
            int: 0,
            real: 0.0,
            string: string.into(),
            coord: None,
        }
    }

    /// Source-derived ScriptActions: timed scalar actions convert seconds to whole
    /// milliseconds; final modifiers keep ease fractions, and Parameter::qualify
    /// leaves named units and waypoints unchanged.
    #[test]
    fn camera_actions_preserve_native_time_units_and_named_targets() {
        let real = |value| Parameter {
            real: value,
            ..parameter("REAL", "")
        };
        let boolean = |value| Parameter {
            int: i32::from(value),
            ..parameter("BOOLEAN", "")
        };
        let call = |name: &str, parameters| Call {
            kind: index(ACTIONS, name),
            parameters,
            invalid: false,
        };
        let q = Qualify {
            qualifier: "1".into(),
            template: "SkirmishAmerica1".into(),
            player: "player1".into(),
        };
        for (parameters, snap) in [
            (vec![parameter("UNIT", "tank")], false),
            (vec![parameter("UNIT", "tank"), boolean(false)], false),
            (vec![parameter("UNIT", "tank"), boolean(true)], true),
        ] {
            assert_eq!(
                action(&call("CAMERA_FOLLOW_NAMED", parameters), Some(&q)),
                Action::CameraLock {
                    unit: "tank".into(),
                    snap,
                    tether: None,
                }
            );
        }
        assert_eq!(
            action(
                &call(
                    "CAMERA_TETHER_NAMED",
                    vec![parameter("UNIT", "tank"), boolean(true), real(2.5)]
                ),
                Some(&q)
            ),
            Action::CameraLock {
                unit: "tank".into(),
                snap: true,
                tether: Some(2.5),
            }
        );
        for name in ["CAMERA_STOP_FOLLOW", "CAMERA_STOP_TETHER_NAMED"] {
            assert_eq!(
                action(&call(name, vec![]), None),
                Action::Camera {
                    request: CameraRequest::Unlock
                }
            );
        }
        // doLetterBoxMode and doBlackWhiteMode; END's missing parameter is 0 frames.
        let int = |value| Parameter {
            int: value,
            ..parameter("INT", "")
        };
        for (name, parameters, request) in [
            (
                "CAMERA_LETTERBOX_BEGIN",
                vec![],
                CameraRequest::LetterBox { on: true },
            ),
            (
                "CAMERA_LETTERBOX_END",
                vec![],
                CameraRequest::LetterBox { on: false },
            ),
            (
                "CAMERA_BW_MODE_BEGIN",
                vec![int(45)],
                CameraRequest::BlackWhite {
                    begin: true,
                    frames: 45,
                },
            ),
            (
                "CAMERA_BW_MODE_END",
                vec![],
                CameraRequest::BlackWhite {
                    begin: false,
                    frames: 0,
                },
            ),
            (
                "CAMERA_MOTION_BLUR",
                vec![boolean(false), boolean(true)],
                CameraRequest::MotionBlur {
                    zoom_in: false,
                    saturate: true,
                    jump: None,
                },
            ),
            (
                "CAMERA_MOTION_BLUR_END_FOLLOW",
                vec![],
                CameraRequest::MotionBlurEndFollow,
            ),
            (
                "CAMERA_MOTION_BLUR_FOLLOW",
                vec![int(12)],
                CameraRequest::MotionBlurFollow { factor: 12 },
            ),
            // setDefaultView reads only the maximum height.
            (
                "CAMERA_SET_DEFAULT",
                vec![real(0.5), real(30.0), real(0.75)],
                CameraRequest::Default { max_height: 0.75 },
            ),
            (
                "SET_VISUAL_SPEED_MULTIPLIER",
                vec![int(4)],
                CameraRequest::TimeMultiplier { value: 4 },
            ),
            (
                "CAMERA_MOD_SET_FINAL_SPEED_MULTIPLIER",
                vec![int(2)],
                CameraRequest::FinalTimeMultiplier { value: 2 },
            ),
            (
                "MOVE_CAMERA_TO_SELECTION",
                vec![],
                CameraRequest::FinalMoveToSelection,
            ),
        ] {
            assert_eq!(
                action(&call(name, parameters), None),
                Action::Camera { request }
            );
        }
        // Client presentation requests keep their parameters.
        let text = |value: &str| parameter("TEXT_STRING", value);
        assert_eq!(
            action(
                &call(
                    "DISPLAY_CINEMATIC_TEXT",
                    vec![text("MAP:Title"), text("Arial - Size:16"), int(3)]
                ),
                None
            ),
            Action::Ui {
                request: UiRequest::CinematicText {
                    label: "MAP:Title".into(),
                    font: "Arial - Size:16".into(),
                    seconds: 3,
                }
            }
        );
        assert_eq!(
            action(&call("MOVIE_PLAY_RADAR", vec![text("Intro")]), None),
            Action::Ui {
                request: UiRequest::Movie {
                    name: "Intro".into(),
                    radar: true,
                }
            }
        );
        assert_eq!(
            action(
                &call(
                    "OBJECT_FORCE_SELECT",
                    vec![text("team"), text("Unit"), boolean(true), text("Beep")]
                ),
                None
            ),
            Action::ForceSelect {
                team: "team".into(),
                template: "Unit".into(),
                center: true,
                sound: "Beep".into(),
            }
        );
        assert_eq!(
            action(
                &call(
                    "CAMERA_ENABLE_SLAVE_MODE",
                    vec![text("Plane"), text("CAMERA01")]
                ),
                None
            ),
            Action::CameraSlave {
                unit: "Plane".into(),
                bone: "CAMERA01".into(),
            }
        );
        // doCameraMoveHome and doCameraSetAudibleDistance are empty.
        assert_eq!(
            action(&call("CAMERA_MOVE_HOME", vec![]), None),
            Action::NoOp
        );
        assert_eq!(
            action(&call("CAMERA_SET_AUDIBLE_DISTANCE", vec![real(9.0)]), None),
            Action::NoOp
        );
        assert_eq!(
            action(
                &call(
                    "ZOOM_CAMERA",
                    vec![real(1.5), real(0.1009), real(0.02), real(0.03)]
                ),
                None
            ),
            Action::Camera {
                request: CameraRequest::Zoom {
                    value: 1.5,
                    milliseconds: 100.0,
                    ease_in: 20.0,
                    ease_out: 30.0
                }
            }
        );
        assert_eq!(
            action(
                &call(
                    "CAMERA_MOD_SET_FINAL_PITCH",
                    vec![real(0.4), real(0.2), real(0.3)]
                ),
                None
            ),
            Action::Camera {
                request: CameraRequest::FinalPitch {
                    value: 0.4,
                    ease_in: 0.2,
                    ease_out: 0.3
                }
            }
        );
        assert_eq!(
            action(
                &call(
                    "SETUP_CAMERA",
                    vec![
                        parameter("WAYPOINT", "start"),
                        real(0.5),
                        real(0.3),
                        parameter("WAYPOINT", "end")
                    ]
                ),
                Some(&q)
            ),
            Action::SetupCamera {
                waypoint: "start".into(),
                look_toward: "end".into(),
                zoom: 0.5,
                pitch: 0.3
            }
        );
        assert_eq!(
            action(
                &call(
                    "CAMERA_LOOK_TOWARD_OBJECT",
                    vec![
                        parameter("UNIT", "tank"),
                        real(2.0),
                        real(3.0),
                        real(0.5),
                        real(0.6)
                    ]
                ),
                Some(&q)
            ),
            Action::CameraLookTowardObject {
                unit: "tank".into(),
                seconds: 2.0,
                hold: 3.0,
                ease_in: 0.5,
                ease_out: 0.6
            }
        );
    }

    /// Local integration: inventory both branches of stock map scripts, including
    /// grouped and inactive calls, and decode camera and map vision calls headlessly.
    #[test]
    fn installed_map_camera_and_vision_actions_decode_with_explicit_boundaries() {
        use rgenerals_assets::{install, map, vfs::VirtualFileSystem};
        let Some(install) = install::local() else {
            return;
        };
        let vfs = VirtualFileSystem::mount(&install).unwrap();
        let mut counts = std::collections::BTreeMap::<String, usize>::new();
        let mut boundaries = std::collections::BTreeMap::<String, usize>::new();
        let mut maps = 0;
        for file in vfs
            .list("maps/")
            .unwrap()
            .into_iter()
            .filter(|f| f.path.ends_with(".map"))
        {
            let (map, _) = map::decode(&vfs.read(&file.path).unwrap()).unwrap();
            maps += 1;
            let Some(sides) = map.world.sides else {
                continue;
            };
            for list in sides.scripts {
                for script in list
                    .scripts
                    .iter()
                    .chain(list.groups.iter().flat_map(|g| &g.scripts))
                {
                    for c in script.conditions.iter().flatten() {
                        if CONDITIONS[c.kind].value == "CAMERA_MOVEMENT_FINISHED" {
                            assert_eq!(condition(c, None), Condition::CameraMovementFinished);
                            *counts.entry("CAMERA_MOVEMENT_FINISHED".into()).or_default() += 1;
                        }
                    }
                    for call in script.actions.iter().chain(&script.false_actions) {
                        let name = ACTIONS[call.kind].value;
                        let vision = name.starts_with("MAP_") && name != "MAP_SWITCH_BORDER";
                        if !name.contains("CAMERA") && !vision {
                            continue;
                        }
                        *counts.entry(name.into()).or_default() += 1;
                        let decoded = action(call, None);
                        if matches!(decoded, Action::Unported { .. }) {
                            *boundaries.entry(name.into()).or_default() += 1;
                        }
                        if matches!(
                            name,
                            "MOVE_CAMERA_TO"
                                | "CAMERA_FOLLOW_NAMED"
                                | "CAMERA_STOP_FOLLOW"
                                | "CAMERA_TETHER_NAMED"
                                | "CAMERA_STOP_TETHER_NAMED"
                                | "MOVE_CAMERA_ALONG_WAYPOINT_PATH"
                                | "SETUP_CAMERA"
                                | "RESET_CAMERA"
                                | "CAMERA_LOOK_TOWARD_WAYPOINT"
                                | "CAMERA_LOOK_TOWARD_OBJECT"
                                | "ZOOM_CAMERA"
                                | "PITCH_CAMERA"
                                | "ROTATE_CAMERA"
                                | "CAMERA_MOD_LOOK_TOWARD"
                                | "CAMERA_MOD_FINAL_LOOK_TOWARD"
                                | "CAMERA_MOD_SET_FINAL_ZOOM"
                                | "CAMERA_MOD_SET_FINAL_PITCH"
                                | "CAMERA_MOD_FREEZE_ANGLE"
                                | "CAMERA_MOD_SET_ROLLING_AVERAGE"
                                | "CAMERA_LETTERBOX_BEGIN"
                                | "CAMERA_LETTERBOX_END"
                                | "CAMERA_BW_MODE_BEGIN"
                                | "CAMERA_BW_MODE_END"
                                | "CAMERA_ADD_SHAKER_AT"
                                | "CAMERA_MOTION_BLUR_JUMP"
                                | "CAMERA_MOTION_BLUR_END_FOLLOW"
                                | "CAMERA_MOD_FREEZE_TIME"
                        ) || vision
                        {
                            assert!(
                                !matches!(decoded, Action::NoOp | Action::Unported { .. }),
                                "{name}: {}",
                                file.path
                            );
                        }
                    }
                }
            }
        }
        assert!(maps > 0);
        for name in [
            "MOVE_CAMERA_TO",
            "MOVE_CAMERA_ALONG_WAYPOINT_PATH",
            "CAMERA_MOD_SET_FINAL_ZOOM",
            "CAMERA_MOD_SET_FINAL_PITCH",
            "CAMERA_FOLLOW_NAMED",
            "CAMERA_STOP_FOLLOW",
            "CAMERA_TETHER_NAMED",
            "CAMERA_STOP_TETHER_NAMED",
            "CAMERA_LETTERBOX_BEGIN",
            "CAMERA_LETTERBOX_END",
            "CAMERA_BW_MODE_BEGIN",
            "CAMERA_BW_MODE_END",
            "CAMERA_ADD_SHAKER_AT",
            "CAMERA_MOTION_BLUR_JUMP",
            "CAMERA_MOTION_BLUR_END_FOLLOW",
            "CAMERA_MOD_FREEZE_TIME",
            "MAP_REVEAL_AT_WAYPOINT",
            "MAP_REVEAL_PERMANENTLY_AT_WAYPOINT",
            "MAP_UNDO_REVEAL_PERMANENTLY_AT_WAYPOINT",
            "MAP_REVEAL_ALL",
            "MAP_SHROUD_ALL",
        ] {
            assert!(
                !boundaries.contains_key(name),
                "stock action unported: {name}"
            );
        }
        for name in [
            "MAP_REVEAL_AT_WAYPOINT",
            "MAP_REVEAL_PERMANENTLY_AT_WAYPOINT",
        ] {
            assert!(counts.contains_key(name), "{name}");
        }
        println!(
            "{maps} stock maps; camera and vision calls: {counts:?}; boundaries: {boundaries:?}"
        );
        assert!(counts.contains_key("CAMERA_MOVEMENT_FINISHED"));
        assert!(boundaries.is_empty(), "{boundaries:?}");
    }
    /// Local integration: every stock map's mission calls listed here decode to a
    /// ported action or condition, grouped and inactive scripts included; the rest
    /// are printed as the remaining boundaries.
    #[test]
    fn installed_map_mission_calls_decode() {
        use rgenerals_assets::{install, map, vfs::VirtualFileSystem};
        const PORTED: &[&str] = &[
            "CREATE_UNNAMED_ON_TEAM_AT_WAYPOINT",
            "MOVE_TEAM_TO",
            "NAMED_OWNED_BY_PLAYER",
            "TEAM_OWNED_BY_PLAYER",
            "PLAYER_HAS_COMPARISON_UNIT_KIND_IN_TRIGGER_AREA",
            "TEAM_INSIDE_AREA_ENTIRELY",
            "TEAM_ENTERED_AREA_PARTIALLY",
            "TEAM_EXITED_AREA_PARTIALLY",
            "TEAM_EXITED_AREA_ENTIRELY",
            "NAMED_INSIDE_AREA",
            "NAMED_OUTSIDE_AREA",
            "NAMED_ENTERED_AREA",
            "NAMED_EXITED_AREA",
            "TEAM_GARRISON_SPECIFIC_BUILDING",
            "TEAM_GUARD_FOR_FRAMECOUNT",
            "TEAM_WAIT_FOR_NOT_CONTAINED_ALL",
            "NAMED_USE_COMMANDBUTTON_ABILITY",
            "NAMED_FIRE_SPECIAL_POWER_AT_WAYPOINT",
            "PLAYER_RELATES_PLAYER",
            "PLAYER_GRANT_SCIENCE",
            "PLAYER_SCIENCE_AVAILABILITY",
            "TEAM_TRANSFER_TO_PLAYER",
            "CREATE_OBJECT",
            "PLAYER_SET_OVERRIDE_RELATION_TO_TEAM",
            "PLAYER_REMOVE_OVERRIDE_RELATION_TO_TEAM",
            "TEAM_SET_OVERRIDE_RELATION_TO_PLAYER",
            "PLAYER_SET_MONEY",
            "TEAM_ATTACK_NAMED",
            "TEAM_ATTACKED_BY_PLAYER",
            "NAMED_ATTACKED_BY_PLAYER",
            "NAMED_FOLLOW_WAYPOINTS_EXACT",
            "TEAM_FOLLOW_WAYPOINTS_EXACT",
            "NAMED_HUNT",
            "NAMED_USE_COMMANDBUTTON_ABILITY_ON_NAMED",
            "NAMED_SET_SPECIAL_POWER_COUNTDOWN",
            "UNIT_SPAWN_NAMED_LOCATION_ORIENTATION",
            "TEAM_KILL",
            "IDLE_ALL_UNITS",
            "NAMED_BUILDING_IS_EMPTY",
            "TEAM_ATTACKED_BY_OBJECTTYPE",
            "NAMED_ATTACKED_BY_OBJECTTYPE",
            "TEAM_REACHED_WAYPOINTS_END",
            "NAMED_REACHED_WAYPOINTS_END",
            "TEAM_CREATED",
            "NAMED_CUSTOM_COLOR",
            "OBJECT_CREATE_RADAR_EVENT",
            "TEAM_CREATE_RADAR_EVENT",
            "RADAR_CREATE_EVENT",
            "SCREEN_SHAKE",
            "DISABLE_INPUT",
            "ENABLE_INPUT",
            "COMMANDBAR_REMOVE_BUTTON_OBJECTTYPE",
            "COMMANDBAR_ADD_BUTTON_OBJECTTYPE_SLOT",
            "PLAY_SOUND_EFFECT_AT",
            "NAMED_FLASH",
            "NAMED_FLASH_WHITE",
            "TEAM_FLASH",
            "TEAM_FLASH_WHITE",
            "HAS_FINISHED_SPEECH",
            "HAS_FINISHED_AUDIO",
            "NAMED_DISCOVERED",
            "TEAM_DISCOVERED",
            "SKIRMISH_PLAYER_HAS_BEEN_ATTACKED_BY_PLAYER",
            "TEAM_SOME_HAVE_OBJECT_STATUS",
            "TEAM_ALL_HAS_OBJECT_STATUS",
            "UNIT_HAS_OBJECT_STATUS",
            "UNIT_EXECUTE_SEQUENTIAL_SCRIPT",
            "SET_ATTACK_PRIORITY_KIND_OF",
            "BUILDING_ENTERED_BY_PLAYER",
            "TYPE_SIGHTED",
            "ENEMY_SIGHTED",
            "TEAM_ATTACK_TEAM",
            "NAMED_TRANSFER_OWNERSHIP_PLAYER",
            "NAMED_ENTER_NAMED",
            "TECHTREE_MODIFY_BUILDABILITY_OBJECT",
            "NAMED_ATTACK_TEAM",
            "PLAYER_ALL_BUILDFACILITIES_DESTROYED",
            "NAMED_SET_STEALTH_ENABLED",
            "PLAYER_DESTROYED_N_BUILDINGS_PLAYER",
            "PLAYER_EXCLUDE_FROM_SCORE_SCREEN",
            "SET_FPS_LIMIT",
            "UNIT_AFFECT_OBJECT_PANEL_FLAGS",
            "TEAM_AFFECT_OBJECT_PANEL_FLAGS",
            "OVERSIZE_TERRAIN",
            "RESIZE_VIEW_GUARDBAND",
            "OBJECT_ALLOW_BONUSES",
            "PLAYER_AFFECT_RECEIVING_EXPERIENCE",
            "PLAYER_HAS_N_OR_FEWER_FACTION_BUILDINGS",
            "PLAYER_HAS_N_OR_FEWER_BUILDINGS",
            "NAMED_HIDE_SPECIAL_POWER_DISPLAY",
            "NAMED_SHOW_SPECIAL_POWER_DISPLAY",
            "NAMED_SET_ATTITUDE",
            "PLAYER_HUNT",
            "PLAYER_KILL",
            "SOUND_ENABLE_ALL",
            "SOUND_REMOVE_ALL_DISABLED",
            "SOUND_REMOVE_TYPE",
            "TEAM_USE_COMMANDBUTTON_ABILITY_AT_WAYPOINT",
            "NAMED_FACE_WAYPOINT",
            "NAMED_GARRISON_SPECIFIC_BUILDING",
            "NAMED_ATTACK_AREA",
            "NAMED_DYING",
            "TEAM_DELETE_LIVING",
            "SCRIPTING_OVERRIDE_HULK_LIFETIME",
            "SKIRMISH_PLAYER_IS_OUTSIDE_AREA",
            "EXIT_SPECIFIC_BUILDING",
            "NAMED_SELECTED",
            "NAMED_CREATED",
            "NAMED_STOP",
            "NAMED_SET_TOPPLE_DIRECTION",
            "DISABLE_SCORING",
            "ENABLE_SCORING",
            "TEAM_SET_BOOBYTRAPPED",
            "PLAYER_TRANSFER_OWNERSHIP_PLAYER",
            "WATER_CHANGE_HEIGHT",
            "PLAYER_REPAIR_NAMED_STRUCTURE",
            "BRIDGE_BROKEN",
            "BRIDGE_REPAIRED",
            "WATER_CHANGE_HEIGHT_OVER_TIME",
            "RADAR_ENABLE",
            "REFRESH_RADAR",
            "SOUND_PLAY_NAMED",
            "SUSPEND_BACKGROUND_SOUNDS",
            "RESUME_BACKGROUND_SOUNDS",
            "CAMEO_FLASH",
            "RESUME_SUPPLY_TRUCKING",
            "DEBUG_MESSAGE_BOX",
            "DEBUG_STRING",
            "SOUND_AMBIENT_PAUSE",
            "SOUND_AMBIENT_RESUME",
            "SHOW_WEATHER",
            "SET_TRAIN_HELD",
            "NAMED_SET_UNMANNED_STATUS",
            "TEAM_SET_UNMANNED_STATUS",
            "DELETE_ALL_UNMANNED",
            "PLAYER_ADD_RANKLEVEL",
            "NAMED_SET_EVAC_LEFT_OR_RIGHT",
            "NAMED_SET_STOPPING_DISTANCE",
            "SET_STOPPING_DISTANCE",
            "UNIT_DESTROY_ALL_CONTAINED",
            "DAMAGE_MEMBERS_OF_TEAM",
            "NAMED_SET_BOOBYTRAPPED",
            "TEAM_REMOVE_ALL_OVERRIDE_RELATIONS",
            "NAMED_GARRISON_NEAREST_BUILDING",
            "UNIT_MOVE_TOWARDS_NEAREST_OBJECT_TYPE",
            "UNIT_EMPTIED",
            "NAMED_HAS_FREE_CONTAINER_SLOTS",
            "PLAYER_EXCESS_POWER_COMPARE_VALUE",
            "SKIRMISH_PLAYER_HAS_COMPARISON_GARRISONED",
            "TEAM_USE_COMMANDBUTTON_ABILITY_ON_NAMED",
            "TEAM_WANDER_IN_PLACE",
            "NAMED_TOTALLY_DEAD",
            "PLAYER_SELECT_SKILLSET",
            "TEAM_STATE_IS",
            "TEAM_SET_STATE",
            "NAMED_STOP_SPECIAL_POWER_COUNTDOWN",
            "ADD_TO_MSEC_TIMER",
            "NAMED_START_SPECIAL_POWER_COUNTDOWN",
            "UNIT_IDLE_FOR_FRAMECOUNT",
            "TEAM_GUARD_OBJECT",
            "SET_BASE_CONSTRUCTION_SPEED",
            "TEAM_IDLE_FOR_FRAMECOUNT",
            "NAMED_USE_COMMANDBUTTON_ABILITY_USING_WAYPOINT_PATH",
            "TEAM_EXIT_ALL_BUILDINGS",
            "NAMED_GUARD",
            "SET_DEFAULT_ATTACK_PRIORITY",
            "NAMED_FIRE_SPECIAL_POWER_AT_NAMED",
            "SKIRMISH_WAIT_FOR_COMMANDBUTTON_AVAILABLE_PARTIAL",
            "PLAYER_PURCHASE_SCIENCE",
            "TEAM_FACE_NAMED",
            "TEAM_GUARD_SUPPLY_CENTER",
            "PLAYER_EXIT_ALL_BUILDINGS",
            "NAMED_EXIT_BUILDING",
            "TEAM_FACE_WAYPOINT",
            "NAMED_FACE_NAMED",
            "MAP_SWITCH_BORDER",
        ];
        let Some(install) = install::local() else {
            return;
        };
        let vfs = VirtualFileSystem::mount(&install).unwrap();
        let mut seen = std::collections::BTreeSet::new();
        let mut boundaries = std::collections::BTreeMap::<String, usize>::new();
        for file in vfs.list("maps/").unwrap() {
            if !file.path.ends_with(".map") {
                continue;
            }
            let (map, _) = map::decode(&vfs.read(&file.path).unwrap()).unwrap();
            let Some(sides) = map.world.sides else {
                continue;
            };
            for list in sides.scripts {
                for script in list
                    .scripts
                    .iter()
                    .chain(list.groups.iter().flat_map(|g| &g.scripts))
                {
                    let conditions = script.conditions.iter().flatten().map(|c| {
                        let unported = matches!(condition(c, None), Condition::Unported { .. });
                        (CONDITIONS[c.kind].value, unported)
                    });
                    let actions = script.actions.iter().chain(&script.false_actions).map(|a| {
                        (
                            ACTIONS[a.kind].value,
                            matches!(action(a, None), Action::Unported { .. }),
                        )
                    });
                    for (name, unported) in conditions.chain(actions) {
                        seen.insert(name);
                        assert!(
                            !(unported && PORTED.contains(&name)),
                            "{name}: {}",
                            file.path
                        );
                        if unported {
                            *boundaries.entry(name.into()).or_default() += 1;
                        }
                    }
                }
            }
        }
        for name in PORTED {
            assert!(seen.contains(name), "{name} is not used by stock maps");
        }
        let mut boundaries: Vec<_> = boundaries.into_iter().collect();
        boundaries.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        println!("remaining stock script boundaries: {boundaries:?}");
    }
    /// Local integration: every speech and sound event a stock map's
    /// HAS_FINISHED_SPEECH/AUDIO waits on resolves to a file with a play length.
    #[test]
    fn installed_finished_speech_events_have_lengths() {
        use rgenerals_assets::{data::Catalog, install, map, vfs::VirtualFileSystem};
        let Some(install) = install::local() else {
            return;
        };
        let vfs = VirtualFileSystem::mount(&install).unwrap();
        let catalog = Catalog::load(&vfs).unwrap();
        let mut conditions = vec![];
        for file in vfs.list("maps/").unwrap() {
            if !file.path.ends_with(".map") {
                continue;
            }
            let (map, _) = map::decode(&vfs.read(&file.path).unwrap()).unwrap();
            let Some(sides) = map.world.sides else {
                continue;
            };
            for list in sides.scripts {
                let scripts = list.groups.iter().flat_map(|g| &g.scripts);
                for script in list.scripts.iter().chain(scripts) {
                    for c in script.conditions.iter().flatten() {
                        let c = condition(c, None);
                        if matches!(c, Condition::AudioCompleted { .. }) && !conditions.contains(&c)
                        {
                            conditions.push(c);
                        }
                    }
                }
            }
        }
        let script = rgenerals_sim::scripts::Script {
            name: "waits".into(),
            active: true,
            one_shot: false,
            easy: true,
            normal: true,
            hard: true,
            subroutine: false,
            delay_seconds: 0,
            conditions: vec![conditions.clone()],
            actions: vec![],
            false_actions: vec![],
            frame_to_evaluate: 0,
        };
        let list = List {
            player: 0,
            difficulty: rgenerals_sim::scripts::Difficulty::Normal,
            scripts: vec![script],
            groups: vec![],
        };
        let lengths = audio_lengths(&vfs, &catalog, &[list]);
        assert_eq!(lengths.len(), conditions.len());
        // An undefined event has no length, so it completes at once, as in the original.
        let defined = |e: &str| {
            audio_field(&catalog, &["DialogEvent", "AudioEvent"], &[e], "Filename")
                .or_else(|| audio_field(&catalog, &["AudioEvent"], &[e], "Sounds"))
                .is_some()
        };
        let missing: Vec<_> = lengths
            .iter()
            .filter(|(e, ms)| *ms == 0 && defined(e))
            .collect();
        let found = lengths.iter().filter(|(_, ms)| *ms > 0).count();
        println!("{found} of {} waited events have lengths", lengths.len());
        assert!(found > 0 && missing.is_empty(), "{missing:?}");
    }
    /// Source-derived: ScriptActions' map vision calls keep their waypoint, real
    /// radius, side and reveal name (doRevealMapAtWaypoint and friends).
    #[test]
    fn map_vision_actions_keep_their_parameters() {
        let text = parameter;
        let mut radius = parameter("REAL", "");
        radius.real = 150.0;
        let call = |name: &str, parameters: Vec<Parameter>| Call {
            kind: index(ACTIONS, name),
            parameters,
            invalid: false,
        };
        let at = |name: &str| {
            call(
                name,
                vec![
                    text("WAYPOINT", "Look"),
                    radius.clone(),
                    text("SIDE", "Player_1"),
                ],
            )
        };
        assert_eq!(
            action(&at("MAP_SHROUD_AT_WAYPOINT"), None),
            Action::MapAtWaypoint {
                waypoint: "Look".into(),
                radius: 150.0,
                player: "Player_1".into(),
                shroud: true,
            }
        );
        let mut named = at("MAP_REVEAL_PERMANENTLY_AT_WAYPOINT");
        named.parameters.push(text("REVEALNAME", "Base"));
        assert_eq!(
            action(&named, None),
            Action::MapRevealNamed {
                waypoint: "Look".into(),
                radius: 150.0,
                player: "Player_1".into(),
                name: "Base".into(),
            }
        );
        assert_eq!(
            action(
                &call(
                    "MAP_UNDO_REVEAL_PERMANENTLY_AT_WAYPOINT",
                    vec![text("REVEALNAME", "Base")]
                ),
                None
            ),
            Action::MapUndoRevealNamed {
                name: "Base".into()
            }
        );
        assert_eq!(
            action(&call("MAP_SHROUD_ALL", vec![text("SIDE", "")]), None),
            Action::MapEntire {
                player: String::new(),
                change: MapChange::Shroud,
            }
        );
    }
    /// Source-derived: CREATE_UNNAMED_ON_TEAM_AT_WAYPOINT is createUnitOnTeamAt without
    /// a name, the kind-in-area condition names its KindOf bit, PLAYER_RELATES_PLAYER
    /// reads Relationship (ENEMIES 0) from its third parameter, CREATE_OBJECT keeps
    /// its coordinate and angle, a removed override has no relation, and
    /// TEAM_GUARD_FOR_FRAMECOUNT keeps its frame count.
    #[test]
    fn unnamed_creation_and_kind_in_area_decode() {
        let call = |name: &str, parameters: Vec<Parameter>| Call {
            kind: index(ACTIONS, name),
            parameters,
            invalid: false,
        };
        let created = call(
            "CREATE_UNNAMED_ON_TEAM_AT_WAYPOINT",
            vec![
                parameter("OBJECT_TYPE", "Tank"),
                parameter("TEAM", "attackers"),
                parameter("WAYPOINT", "start"),
            ],
        );
        assert_eq!(
            action(&created, None),
            Action::CreateNamedOnTeam {
                unit: String::new(),
                template: "Tank".into(),
                team: "attackers".into(),
                waypoint: "start".into(),
            }
        );
        let int = |kind: &str, value: i32| Parameter {
            int: value,
            ..parameter(kind, "")
        };
        let mut kind = Call {
            kind: index(
                CONDITIONS,
                "PLAYER_HAS_COMPARISON_UNIT_KIND_IN_TRIGGER_AREA",
            ),
            parameters: vec![
                parameter("SIDE", "Player_1"),
                int("COMPARISON", 2),
                int("INT", 3),
                int("KIND_OF_PARAM", 8),
                parameter("TRIGGER_AREA", "zone"),
            ],
            invalid: false,
        };
        assert_eq!(
            condition(&kind, None),
            Condition::UnitKindInArea {
                player: "Player_1".into(),
                comparison: Comparison::Equal,
                count: 3,
                kind: "INFANTRY".into(),
                area: "zone".into(),
            }
        );
        kind.parameters.pop();
        assert_eq!(condition(&kind, None), Condition::False);
        let relates = call(
            "PLAYER_RELATES_PLAYER",
            vec![
                parameter("SIDE", "Player_1"),
                parameter("SIDE", "Player_2"),
                int("RELATION", 0),
            ],
        );
        assert_eq!(
            action(&relates, None),
            Action::PlayerRelatesPlayer {
                player: "Player_1".into(),
                other: "Player_2".into(),
                relation: rgenerals_sim::players::Relationship::Enemies,
            }
        );
        let mut at = parameter("COORD3D", "");
        at.coord = Some([1.0, 2.0, 3.0]);
        let mut angle = parameter("ANGLE", "");
        angle.real = 0.5;
        let create = call(
            "CREATE_OBJECT",
            vec![
                parameter("OBJECT_TYPE", "Tank"),
                parameter("TEAM", "t"),
                at,
                angle,
            ],
        );
        assert_eq!(
            action(&create, None),
            Action::CreateObject {
                unit: String::new(),
                template: "Tank".into(),
                team: "t".into(),
                position: [1.0, 2.0, 3.0],
                angle: 0.5,
            }
        );
        // UNIT_SPAWN_NAMED_LOCATION_ORIENTATION is doCreateObject with a name first.
        let mut spawn = create.clone();
        spawn.kind = index(ACTIONS, "UNIT_SPAWN_NAMED_LOCATION_ORIENTATION");
        spawn.parameters.insert(0, parameter("UNIT", "Hero"));
        assert!(matches!(
            action(&spawn, None),
            Action::CreateObject { unit, template, angle: 0.5, .. }
                if unit == "Hero" && template == "Tank"
        ));
        let exact = call(
            "TEAM_FOLLOW_WAYPOINTS_EXACT",
            vec![
                parameter("TEAM", "t"),
                parameter("WAYPOINT_PATH", "path"),
                int("BOOLEAN", 1),
            ],
        );
        assert_eq!(
            action(&exact, None),
            Action::TeamFollowWaypoints {
                team: "t".into(),
                path: "path".into(),
                as_team: true,
                exact: true,
            }
        );
        let removal = call(
            "PLAYER_REMOVE_OVERRIDE_RELATION_TO_TEAM",
            vec![parameter("SIDE", "Player_1"), parameter("TEAM", "t")],
        );
        assert_eq!(
            action(&removal, None),
            Action::PlayerTeamRelation {
                player: "Player_1".into(),
                team: "t".into(),
                relation: None,
            }
        );
        let guard = call(
            "TEAM_GUARD_FOR_FRAMECOUNT",
            vec![parameter("TEAM", "attackers"), int("INT", 90)],
        );
        assert_eq!(
            action(&guard, None),
            Action::TeamIdleForFrames {
                team: "attackers".into(),
                frames: 90,
            }
        );
    }
    /// Source-derived: ScriptActions' DRAW_SKYBOX_BEGIN/END call doSkyBoxSet(1/0), and
    /// RADAR_FORCE_ENABLE/RADAR_REVERT_TO_NORMAL Radar::forceOn(true/false).
    #[test]
    fn sky_box_and_radar_actions_set_their_flags() {
        let call = |name: &str| Call {
            kind: index(ACTIONS, name),
            parameters: vec![],
            invalid: false,
        };
        assert_eq!(
            action(&call("DRAW_SKYBOX_BEGIN"), None),
            Action::DrawSkyBox { draw: true }
        );
        assert_eq!(
            action(&call("DRAW_SKYBOX_END"), None),
            Action::DrawSkyBox { draw: false }
        );
        assert_eq!(
            action(&call("RADAR_FORCE_ENABLE"), None),
            Action::RadarForce { on: true }
        );
        assert_eq!(
            action(&call("RADAR_REVERT_TO_NORMAL"), None),
            Action::RadarForce { on: false }
        );
    }
    /// Source-derived ScriptActions::doSetInfantryLightingOverride.
    #[test]
    fn infantry_lighting_actions_set_and_reset_the_override() {
        let call = |name, real| Call {
            kind: index(ACTIONS, name),
            parameters: vec![Parameter {
                real,
                ..parameter("REAL", "")
            }],
            invalid: false,
        };
        for (name, value, scale) in [
            ("SET_INFANTRY_LIGHTING_OVERRIDE", 2.5, Some(2.5)),
            ("SET_INFANTRY_LIGHTING_OVERRIDE", -1.0, None),
            ("RESET_INFANTRY_LIGHTING_OVERRIDE", 0.0, None),
        ] {
            assert_eq!(
                action(&call(name, value), None),
                Action::SetPresentation {
                    setting: Setting::InfantryLighting { scale }
                }
            );
        }
    }
    /// Source-derived: ENABLE_OBJECT_SOUND/DISABLE_OBJECT_SOUND call
    /// doEnableObjectSound(name, true/false).
    #[test]
    fn object_sound_actions_name_their_unit() {
        let call = |name: &str| Call {
            kind: index(ACTIONS, name),
            parameters: vec![parameter("UNIT", "Fountain")],
            invalid: false,
        };
        for (name, enable) in [
            ("ENABLE_OBJECT_SOUND", true),
            ("DISABLE_OBJECT_SOUND", false),
        ] {
            assert_eq!(
                action(&call(name), None),
                Action::ObjectSound {
                    unit: "Fountain".into(),
                    enable
                }
            );
        }
    }
    #[test]
    fn qualify_appends_the_start_to_names_and_renames_the_template_side() {
        let q = Qualify {
            qualifier: "1".into(),
            template: "SkirmishAmerica1".into(),
            player: "player1".into(),
        };
        let call = |name: &str, parameters| Call {
            kind: index(ACTIONS, name),
            parameters,
            invalid: false,
        };
        assert_eq!(
            action(
                &call(
                    "AI_PLAYER_BUILD_SUPPLY_CENTER",
                    vec![
                        parameter("SIDE", "SkirmishAmerica"),
                        parameter("OBJECT_TYPE", "AmericaSupplyCenter"),
                        Parameter {
                            int: 10000,
                            ..parameter("INT", "")
                        },
                    ],
                ),
                Some(&q)
            ),
            Action::BuildSupplyCenter {
                player: "player1".into(),
                template: "AmericaSupplyCenter".into(),
                cash: 10000,
            }
        );
        assert_eq!(
            action(
                &call(
                    "SET_FLAG",
                    vec![parameter("FLAG", "_Ready"), parameter("BOOLEAN", "")]
                ),
                Some(&q)
            ),
            Action::SetFlag {
                flag: "_Ready1".into(),
                value: false,
            }
        );
        assert_eq!(string(&parameter("TEAM", THIS_TEAM), Some(&q)), THIS_TEAM);
        assert_eq!(
            string(&parameter("SIDE", "<This Player>"), Some(&q)),
            "<This Player>"
        );
        assert_eq!(
            action(
                &call(
                    "TEAM_GUARD_AREA",
                    vec![
                        parameter("TEAM", THIS_TEAM),
                        parameter("TRIGGER_AREA", "[Skirmish]MyOuterPerimeter"),
                    ],
                ),
                Some(&q)
            ),
            Action::TeamGuardArea {
                team: THIS_TEAM.into(),
                area: "[Skirmish]MyOuterPerimeter".into(),
            }
        );
        assert_eq!(
            action(
                &call(
                    "TEAM_EXECUTE_SEQUENTIAL_SCRIPT",
                    vec![
                        parameter("TEAM", THIS_TEAM),
                        parameter("SCRIPT", "USA Attack Enemy Base Center"),
                    ],
                ),
                Some(&q)
            ),
            Action::TeamSequentialScript {
                team: THIS_TEAM.into(),
                script: "USA Attack Enemy Base Center1".into(),
                loops: 0,
            }
        );
    }
}
