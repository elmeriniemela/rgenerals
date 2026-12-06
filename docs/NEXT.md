# Next: mission panel flags, bonuses, borders and player orders

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The installed maps' scripts next most often reach these unported calls:
PLAYER_EXCLUDE_FROM_SCORE_SCREEN, SET_FPS_LIMIT, UNIT_AFFECT_OBJECT_PANEL_FLAGS,
OVERSIZE_TERRAIN, MAP_SWITCH_BORDER, OBJECT_ALLOW_BONUSES (with the solo
difficulty health and weapon bonuses), PLAYER_AFFECT_RECEIVING_EXPERIENCE,
RESIZE_VIEW_GUARDBAND, PLAYER_HAS_N_OR_FEWER_FACTION_BUILDINGS,
NAMED_HIDE/SHOW_SPECIAL_POWER_DISPLAY, NAMED_SET_ATTITUDE, PLAYER_HUNT,
SOUND_ENABLE_ALL, TEAM_USE_COMMANDBUTTON_ABILITY_AT_WAYPOINT,
TEAM_AFFECT_OBJECT_PANEL_FLAGS, SOUND_REMOVE_ALL_DISABLED and PLAYER_KILL. Port them
beside the existing script calls, tracing the original call sites; presentation
calls queue requests for the client.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Missions toggle object panel flags, bonuses, experience and map borders, order
  whole players to hunt or die, and react to faction building counts as the original
  does; the client receives the presentation calls.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md) and [WORKFLOW](WORKFLOW.md#verification).
- `objects/scripts`, `objects/team_scripts`, `scripts.rs`; original `ScriptActions`
  and `ScriptConditions` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover each call. Local integration
  (`installed_map_mission_calls_decode`) lists them as ported with no stock use left
  unported. Relevant exact tests, formatting and Clippy pass.
