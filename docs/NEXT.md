# Next: map borders and named unit orders

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The installed maps' scripts next most often reach these unported calls:
MAP_SWITCH_BORDER (`TerrainLogic::setActiveBoundary` rebuilding the partition, shroud
and radar with the stored fog), NAMED_FACE_WAYPOINT, NAMED_GARRISON_SPECIFIC_BUILDING,
NAMED_ATTACK_AREA, NAMED_DYING, TEAM_DELETE_LIVING, SCRIPTING_OVERRIDE_HULK_LIFETIME,
SKIRMISH_PLAYER_IS_OUTSIDE_AREA, EXIT_SPECIFIC_BUILDING, NAMED_SELECTED,
NAMED_CREATED, NAMED_STOP, NAMED_SET_TOPPLE_DIRECTION, DISABLE/ENABLE_SCORING,
TEAM_SET_BOOBYTRAPPED, TEAM_USE_COMMANDBUTTON_ABILITY_ON_NAMED, TEAM_WANDER_IN_PLACE,
NAMED_TOTALLY_DEAD, PLAYER_SELECT_SKILLSET and TEAM_STATE_IS. Port them beside the
existing script calls, tracing the original call sites.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Missions switch the map's active border and order, select, stop, garrison, face
  and delete named units and teams as the original does.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md) and [WORKFLOW](WORKFLOW.md#verification).
- `objects/scripts`, `objects/team_scripts`, `scripts.rs`; original `ScriptActions`
  and `ScriptConditions` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover each call. Local integration
  (`installed_map_mission_calls_decode`) lists them as ported with no stock use left
  unported. Relevant exact tests, formatting and Clippy pass.
