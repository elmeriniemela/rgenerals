# Next: map border switch, ownership transfers and unmanned units

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The installed maps' scripts next most often reach these unported calls:
MAP_SWITCH_BORDER (`TerrainLogic::setActiveBoundary` rebuilding the partition, shroud
and radar with the stored fog), PLAYER_TRANSFER_OWNERSHIP_PLAYER, SET_TRAIN_HELD,
CAMEO_FLASH, NAMED_SET_UNMANNED_STATUS, TEAM_SET_UNMANNED_STATUS, DELETE_ALL_UNMANNED,
PLAYER_ADD_RANKLEVEL, PLAYER_EXCESS_POWER_COMPARE_VALUE, SOUND_PLAY_NAMED,
UNIT_EMPTIED, NAMED_HAS_FREE_CONTAINER_SLOTS, SHOW_WEATHER,
WATER_CHANGE_HEIGHT_OVER_TIME, NAMED_SET_EVAC_LEFT_OR_RIGHT,
NAMED_SET_STOPPING_DISTANCE, SKIRMISH_PLAYER_HAS_COMPARISON_GARRISONED and
UNIT_DESTROY_ALL_CONTAINED. Port them beside the existing script calls, tracing the
original call sites.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Missions switch the map's active border, transfer players' units, unman
  vehicles and test containers as the original does.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md) and [WORKFLOW](WORKFLOW.md#verification).
- `objects/scripts`, `objects/team_scripts`, `scripts.rs`; original `ScriptActions`
  and `ScriptConditions` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover each call. Local integration
  (`installed_map_mission_calls_decode`) lists them as ported with no stock use left
  unported. Relevant exact tests, formatting and Clippy pass.
