# Next: mission presentation, input and discovery calls

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The installed maps' scripts next most often reach these unported calls:
NAMED_CUSTOM_COLOR, OBJECT_CREATE_RADAR_EVENT and RADAR_CREATE_EVENT,
HAS_FINISHED_SPEECH, SCREEN_SHAKE, DISABLE_INPUT and ENABLE_INPUT,
COMMANDBAR_REMOVE_BUTTON_OBJECTTYPE and COMMANDBAR_ADD_BUTTON_OBJECTTYPE_SLOT,
PLAY_SOUND_EFFECT_AT, NAMED_DISCOVERED and TEAM_DISCOVERED, NAMED_FLASH and
NAMED_FLASH_WHITE. Port the simulation-visible state each call changes (colors,
radar events, input gating, command-set overrides, discovery) beside the existing
script requests, tracing the original call sites; the clients present it.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Missions recolor, flash and reveal units, raise radar events, shake the screen,
  lock input during cinematics, wait for speech, play positional sounds, change
  command bars and react to discovered units as the original does.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md) and [WORKFLOW](WORKFLOW.md#verification).
- `objects/scripts`, `scripts.rs` requests, the viewer's script request handling;
  original `ScriptActions` and `ScriptConditions` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover each call. Local integration
  (`installed_map_mission_calls_decode`) lists them as ported with no stock use left
  unported. Relevant exact tests, formatting and Clippy pass.
