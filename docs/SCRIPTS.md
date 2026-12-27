# Script engine and AI players

The stock skirmish AI is mostly scripts: `SkirmishScripts.scb` holds one list per AI
side, loaded by `SidesList::prepareForMP_or_Skirmish` when a map has none of its own.
`rgenerals_assets::map::scripts::decode` reads the scripts, with condition, action and
parameter tables generated from `Scripts.h` (D23); the CLI reports them (`assets
scripts`). The sim's ScriptEngine runs the conditions and actions stock skirmish,
campaign and Challenge maps reach, and AIPlayer/AISkirmishPlayer build bases, run the
economy and produce teams. Evidence: source-derived ports, synthetic tests and
stock-data `skirmish::` and `campaign::` tests (local, D35).

## Players and teams

Players and teams follow `startNewGame`: lobby slots add `player<i>` sides with
singleton teams, AI slots take their skirmish side's qualified lists and teams,
`validateSides` re-adds the neutral side and default teams, and map objects join
`validateTeam(originalOwner)`. Relationships, solo difficulty bonuses and the replay
observer follow the source. Campaign and Challenge missions load with their own sides;
`skirmish::mission_backlogs` lists what each mission reaches unported, and it is empty.

## Engine

Each player's script list runs every frame in the original order: conditions,
true/false actions, subroutines, timers, counters, flags and once-only scripts;
`<This Player>` and `<Local Player>` resolve as in the original.

## Skirmish AI base building

`World::enable_skirmish_ai` takes AIData: the build list, structure timers, Poor and
Wealthy rates, dozer assignment, rebuilding and base defenses.

### Mission computer players

Named computer sides that are not skirmish slots become computer players with their
map build lists.

## Economy production lifecycle

AIPlayer's queue trains dozers, gatherers and replacements before authored teams.

## Authored team production lifecycle

Teams are built from their prototypes' unit lists, gathered at their rally points and
released to their scripts.

## Team hooks and sequential scripts

`Team::updateGenericScripts`, team created/destroyed/idle hooks and sequential
scripts run per team.

### Reached boundaries of the stock USA AI

On Tournament Desert the USA AI against an idle player reaches no script or team
boundary (`skirmish::usa_ai_destroys_an_idle_player`). Each faction and general has a
landmark test (`skirmish::*_ai_landmarks`) with tick windows from its scripts,
AIData.ini and build list.

## Attack priorities and reached conditions

SET_ATTACK_PRIORITY_THING and SET_ATTACK_PRIORITY_KIND_OF fill named
`AttackPriorityInfo` sets used by targeting.

## Command buttons

`doTeamUseCommandButtonAbility` and its named and waypoint variants run command buttons
(special powers, weapons, combat drops, disguises).

## Special power readiness

SKIRMISH_SPECIAL_POWER_READY scans the player's ready special powers; paused countdowns
keep their percent.

## Victory conditions

Every skirmish lobby enables `VictoryConditions`: a player with no units and structures
(by KindOf) is defeated and an alliance alone wins.

## AI suites

`rgenerals_scenario::suite::Suite` plays stock skirmish AIs headlessly over seeds and
seat orders and tallies wins; a library call for tests, not a host mode (D30).

## Faction script calls

The team, player, timer, sound, music, radar, camera, caption, movie, emoticon,
attitude, repulsor, ownership, rank, water, bridge, container and border actions and
conditions of the stock maps run as the original does. `MUSIC_TRACK_HAS_COMPLETED`
uses each track's MP3 length from its header.

## Not ported

- Map-embedded player scripts' behavior beyond the ported subset, object upgrades from
  scripts and the build list's object script (no stock map sets one).
- Command-button kinds other than those above (boundary notes).
- Vision changes from crates, and object statuses other than IS_FIRING_WEAPON,
  IS_ATTACKING, IS_CARBOMB, DESTROYED, SOLD, UNDER_CONSTRUCTION, AFLAME, BURNED, WET,
  STEALTHED, DETECTED and PARACHUTING (no stock or ShockWave script tests another).
- Cross-map lifetime of the infantry lighting override (only the Generals campaign maps
  that Campaign.ini never starts set it) and of scripted cameras.
- DisableCameraMovement (set only by the `-noMoveCamera` command line; stock GameData
  leaves it off) and the real-zoom projection branch (nothing calls
  `cameraEnableRealZoomMode`).
- WATER_CHANGE_HEIGHT on a river or the water grid: river meshes keep their load-time
  surface, where `renderWater` redraws rivers from the polygon. The Zero Hour missions
  that change water (md_gla04, md_chi04) change standing water only.
