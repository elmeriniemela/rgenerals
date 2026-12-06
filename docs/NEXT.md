# Next: exact waypoint paths and mission unit orders

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The installed maps' scripts next most often reach these unported simulation calls:
NAMED_FOLLOW_WAYPOINTS_EXACT and TEAM_FOLLOW_WAYPOINTS_EXACT
(AIFollowWaypointPathExactState with `setPathFromWaypoint`), NAMED_HUNT,
NAMED_USE_COMMANDBUTTON_ABILITY_ON_NAMED, NAMED_SET_SPECIAL_POWER_COUNTDOWN,
UNIT_SPAWN_NAMED_LOCATION_ORIENTATION, TEAM_KILL, IDLE_ALL_UNITS, and the conditions
NAMED_BUILDING_IS_EMPTY, TEAM_ATTACKED_BY_OBJECTTYPE, TEAM_REACHED_WAYPOINTS_END and
TEAM_CREATED. Port them beside the existing waypoint paths, hunt, command-button,
special-power and team paths, tracing the original call sites.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Mission units walk exact authored paths through other units and off the map
  edge, hunt, use abilities on named targets, have their power timers set, spawn
  at named spots, and scripts react to empty buildings, attackers by type, path
  ends and team creation as the original does.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md) and [WORKFLOW](WORKFLOW.md#verification).
- `ai/waypoint.rs`, `objects/team_scripts`, `objects/command`; original
  `AIStates.cpp` (AIFollowWaypointPathExactState), `AIUpdate::setPathFromWaypoint`,
  `ScriptActions` and `ScriptConditions` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover each call. Local integration
  (`installed_map_mission_calls_decode`) lists them as ported with no stock use left
  unported. Relevant exact tests, formatting and Clippy pass.
