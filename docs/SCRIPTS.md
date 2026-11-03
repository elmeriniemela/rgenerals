# Script engine

The stock skirmish AI is mostly scripts: `Data/Scripts/SkirmishScripts.scb` holds one
script list per AI player, and `SidesList::prepareForMP_or_Skirmish` loads it when a
skirmish map carries no scripts of its own. Scripts are decoded and reported, and the
sim's ScriptEngine runs the subset the USA AI's base building and economy need. Evidence is
source-derived readers and stock-data scenario expectations.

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

## Players and teams

A skirmish scenario's players and teams follow startNewGame
(`rsage_scenario::players::skirmish`): `prepareForMP_or_Skirmish` keeps only the
civilian map side and loads the `.scb` when no skirmish side has scripts; each lobby slot
adds side `player<i>` with singleton team `teamplayer<i>`, then the replay observer;
`validateSides` re-adds the neutral side and every default team; `Player::initFromDict`
makes a human slot take the civilian skirmish side's list and an AI slot (`"ai": true`)
take its skirmish side's name, list and teams qualified with its start index, replacing
`teamplayer<i>`. The world holds the registry (`rsage_sim::players`): map objects join
`validateTeam(originalOwner)`, everything created later joins its player's default team,
and a garrisoned building takes its first rider's default team and reverts when empty.
Tournament Desert with a human and a USA AI: players neutral, `PlyrCivilian`, `player0`,
`SkirmishAmerica1` and `ReplayObserver`; the AI owns `teamSkirmishAmerica1` and 102 more
`.scb` teams. Script names, team dict fields other than name/owner/singleton, lobby teams
(all slots stay mutual enemies) and skirmish difficulty are not ported.

## Engine

The host converts each player's list (`rsage_scenario::scripts`): a lobby player's copy
is qualified (`duplicateAndQualify`: script/group names and COUNTER, FLAG, SCRIPT,
SCRIPT_SUBROUTINE and TEAM other than `<This Team>` parameters get the start index; a
SIDE naming the qualified skirmish side becomes the player's name). The sim
(`rsage_sim::scripts`, `World::enable_scripts`) gives each delayed script a random first
frame (newMap's `checkConditionsForTeamNames`), then runs `ScriptEngine::update` first
in every frame: countdown timers, then per list its top-level scripts and active
non-subroutine groups, with difficulty (Normal), delay, one-shot, false actions and
subroutines as `executeScript`. Ported conditions: CONDITION_TRUE/FALSE, FLAG, COUNTER,
TIMER_EXPIRED, PLAYER_HAS_OBJECT_COMPARISON (object-type lists), BUILT_BY_PLAYER,
PLAYER_HAS_CREDITS (reversed operands), START_POSITION_IS, SKIRMISH_PLAYER_FACTION and
the three power checks. Ported actions: NO_OP, flags, counters, the two timers,
STOP/RESTART_TIMER, ENABLE/DISABLE_SCRIPT, CALL_SUBROUTINE, OBJECTLIST_ADDOBJECTTYPE,
PLAYER_GIVE_MONEY, base/unit construction switches, SKIRMISH_BUILD_BUILDING and
AI_PLAYER_BUILD_SUPPLY_CENTER. Reaching another condition skips that script for the
frame (neither branch runs); another action is skipped; each records one boundary per
name. Team conditions evaluate once, without a condition team.

## Skirmish AI base building

`World::enable_skirmish_ai` takes AIData (structure timer, Poor/Wealthy rates,
RebuildDelayTimeSeconds, SupplyCenterSafeRadius, RotateSkirmishBases) and the side's last
`SkirmishBuildList` after the start buildings. `AISkirmishPlayer::newMap` destroys the
start Command Center and rebuilds it from the list turned onto it (3π/4; the loop tests
the list head, so every entry turns). Each frame after the pathfind queue,
`doBaseBuilding`'s timers run `processBaseBuilding`: the first safe priority entry (the
scripts' SKIRMISH_BUILD_BUILDING marks them), the power override and the source's
`canMakeUnit(bldgPlan)` quirk for automatic entries, then `buildStructureWithDozer`
(enemy-overlap and legality checks, the skirmish ring search) and the structure timer.
`buildBySupplies` picks the warehouse nearest the base worth the cash (halving), not
nearer the enemy's structures, and prepends a priority entry beside it; findDozer,
isLocationSafe, acquireEnemy and checkForSupplyCenter are ported. Tournament Desert: the
AI builds a power plant, supply center, barracks, airfield, war factory, strategy
center and a second power plant (`scenarios/skirmish-start.json`).

Not ported: map-embedded player scripts' own behavior beyond the subset, authored team
production (BUILD_TEAM), team activation, rebuild holes, an unreachable
build site's dozer teleport, upgrades, base defenses and attacks.

## Economy production lifecycle

The connected economy slice precedes authored combat teams: AIPlayer's queue and
production callbacks require the supply center's one-shot SpawnBehavior free unit.
Other SpawnBehavior modes and combat team instances remain explicit boundaries.
Economy orders use the already-active default team; completed orders pass through the
ready queue without new OnCreate actions. Polling follows ready → queued → production,
with five-second retries shortcut by structure/unit completion. Cancellation retains
the work order while its factory exists, as `validateFactory` does in the source.
Missing/captured factories clear on validation and retry on the following poll.

`scenarios/skirmish-start.json` covers the free Chinook, three paid gatherers and
supply-funded expansion. `scenarios/skirmish-ai-recovery.json` kills the first dozer,
withdraws the attackers, then verifies one paid replacement resumes base building and
supply gathering. Synthetic tests cover rejection, queue/accounting, producer death,
disabled building and clone agreement. Computer trucks double the warehouse scan
radius. Evidence is source-derived and stock-data, not stock-executable verified.

| Stage | Original source |
|---|---|
| Missing builder queues one required default-team order, temporarily enabling units | AIPlayer.cpp `queueDozer`, `dozerInQueue`, `findDozer` |
| Supply demand queues one gatherer; current=-1 awaits the free spawn without payment | AIPlayer.cpp `checkForSupplyCenter`, `queueSupplyTruck` |
| Find idle factory first, optionally last busy one; deduct cost only on successful production | AIPlayer.cpp `findFactory`, `startTraining`; ProductionUpdate.cpp `queueCreateUnit` |
| Free one-shot spawn waits for construction, exits through the supply center | SpawnBehavior.cpp `update`, `shouldTryToSpawn`, `createSpawn` |
| Produced unit completes the first matching factory/type order and gets its dock | AIPlayer.cpp `onUnitProduced` |
| Completed orders leave the build queue; missing/captured factories retry | AIPlayer.cpp `checkQueuedTeams`, `checkReadyTeams`, `queueUnits`, `WorkOrder::validateFactory` |
