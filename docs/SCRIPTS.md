# Script engine

The stock skirmish AI is mostly scripts: `Data/Scripts/SkirmishScripts.scb` holds one
script list per AI player, and `SidesList::prepareForMP_or_Skirmish` loads it when a
skirmish map carries no scripts of its own. Scripts are decoded and reported; the
ScriptEngine does not run them yet. Evidence is source-derived readers plus stock data.

## Decoding

`rsage_assets::map::scripts::decode` reads the CkMp file's `PlayerScriptsList`
(ScriptList → Script/ScriptGroup → OrCondition → Condition, ScriptAction,
ScriptActionFalse → Parameter), `ScriptsPlayers` (list owners) and `ScriptTeams` (team
dicts; the owner filter belongs to the host). Other chunks are skipped, as
`DataChunkInput::parse` does. The load fix-ups of `Scripts.cpp` are ported:

- condition/action rematch by internal name, else `CONDITION_FALSE` / `NO_OP`, and the
  parameter-count check (against the rematch loop's last template when no name matched);
- the "heal old files" parameter additions, `SKIRMISH_BUILD_BASE_DEFENSE_FRONT` → `FLANK`
  and the version-1 `SURFACES_ALLOWED` parameter;
- `Fundamentalist*` → `GLA*`, the capture-building upgrade rename and KindOf names to
  indices (`CRUSHER`/`CRUSHABLE`/`OVERLAPPABLE` → 0, `MISSILE` → `SMALL_MISSILE`).

`OBJECT_STATUS` names stay strings until the engine resolves them. Calls that loading
invalidates are flagged (`Call::invalid`).

## Templates

`tools/reference/script_tables.py` generates `crates/rsage-assets/src/map/scripts/tables.rs`
from `Scripts.h` (`ParameterType`, `ScriptActionType`, `ConditionType`) and the
`ScriptEngine::init` template blocks: 109 conditions and 344 actions with internal names
and parameter types. A later block for the same template assigns only its own fields.
Source quirks are kept: `CAMERA_BW_MODE_END` declares a parameter it never types (`None`),
and `CAMERA_MOTION_BLUR_FOLLOW` types one past its count (unused). `--check` fails when the
output is stale; a Rust test compares the source hash.

## Report

```bash
target/release/rsage assets scripts --profile artifacts/stock.json
```

Per player: scripts, groups and the condition/action types used; overall: types used and
invalidated calls. Stock data: 14 lists (an empty one, 12 AI players, `PlyrCivilian`),
1,340 teams, no invalidated call. `SkirmishAmerica` has 323 scripts in 32 groups using 26
condition and 45 action types; all players together use 33 condition and 56 action
types. `--full` emits the decoded file.

Not ported: map-embedded player scripts, script evaluation, Player/Team runtime objects
and the AI players' build lists.
