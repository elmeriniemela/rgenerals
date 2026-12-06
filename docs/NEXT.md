# Next: map border switch, guards and special power countdowns

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The installed maps' scripts next most often reach these unported calls:
MAP_SWITCH_BORDER (`TerrainLogic::setActiveBoundary` rebuilding the partition, shroud
and radar with the stored fog), NAMED_STOP/START_SPECIAL_POWER_COUNTDOWN,
ADD_TO_MSEC_TIMER, UNIT_IDLE_FOR_FRAMECOUNT, TEAM_IDLE_FOR_FRAMECOUNT,
TEAM_GUARD_OBJECT, SET_BASE_CONSTRUCTION_SPEED,
NAMED_USE_COMMANDBUTTON_ABILITY_USING_WAYPOINT_PATH, TEAM_EXIT_ALL_BUILDINGS,
NAMED_GUARD, SET_DEFAULT_ATTACK_PRIORITY, NAMED_FIRE_SPECIAL_POWER_AT_NAMED,
SKIRMISH_WAIT_FOR_COMMANDBUTTON_AVAILABLE_PARTIAL, PLAYER_PURCHASE_SCIENCE,
TEAM_FACE_NAMED and TEAM_GUARD_SUPPLY_CENTER. Port them beside the existing script
calls, tracing the original call sites.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Missions switch the map's active border, guard, idle and face with named units
  and teams, and pause or fire their special powers as the original does.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md) and [WORKFLOW](WORKFLOW.md#verification).
- `objects/scripts`, `objects/team_scripts`, `scripts.rs`; original `ScriptActions`
  and `ScriptConditions` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover each call. Local integration
  (`installed_map_mission_calls_decode`) lists them as ported with no stock use left
  unported. Relevant exact tests, formatting and Clippy pass.
