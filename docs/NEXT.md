# Next: cameo flashes, named sounds, weather, water heights and radar calls

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The installed maps' scripts next most often reach these unported calls:
CAMEO_FLASH, SOUND_PLAY_NAMED, SHOW_WEATHER, WATER_CHANGE_HEIGHT_OVER_TIME,
WATER_CHANGE_HEIGHT, RADAR_ENABLE, REFRESH_RADAR, RESUME_SUPPLY_TRUCKING,
PLAYER_REPAIR_NAMED_STRUCTURE, BRIDGE_BROKEN, BRIDGE_REPAIRED and the background and
ambient sound pauses. Port them beside the existing script calls, tracing the
original call sites.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Missions flash cameos, play named sounds, show weather, raise and lower water
  and switch the radar as the original does.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md) and [WORKFLOW](WORKFLOW.md#verification).
- `objects/scripts`, `objects/team_scripts`, `scripts.rs`; original `ScriptActions`
  and `ScriptConditions` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover each call. Local integration
  (`installed_map_mission_calls_decode`) lists them as ported with no stock use left
  unported. Relevant exact tests, formatting and Clippy pass.
