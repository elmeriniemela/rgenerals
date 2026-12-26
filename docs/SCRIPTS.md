# Script engine

The stock skirmish AI is mostly scripts: `Data/Scripts/SkirmishScripts.scb` holds one
script list per AI player, and `SidesList::prepareForMP_or_Skirmish` loads it when a
skirmish map carries no scripts of its own. Scripts are decoded and reported, and the
sim's ScriptEngine runs the subset the USA AI's base building, economy and team production need. Evidence is
source-derived readers, synthetic tests and stock-data installed tests, including
the [USA skirmish outcome](#reached-boundaries-of-the-stock-usa-ai) (D35).

## Decoding

`rgenerals_assets::map::scripts::decode` reads the CkMp file's `PlayerScriptsList`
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

`crates/rgenerals-assets/src/map/scripts/tables.rs` was generated (D23) from `Scripts.h` (`ParameterType`, `ScriptActionType`, `ConditionType`) and the
`ScriptEngine::init` template blocks: 109 conditions and 344 actions with internal names
and parameter types. A later block for the same template assigns only its own fields.
Source quirks are kept: `CAMERA_BW_MODE_END` declares a parameter it never types (`None`),
and `CAMERA_MOTION_BLUR_FOLLOW` types one past its count (unused). `--check` fails when the
output is stale; a Rust test compares the source hash.

## Report

```bash
target/release/rgenerals-cli assets scripts
```

Per player: scripts, groups and the condition/action types used; overall: types used and
invalidated calls. Stock data: 14 lists (an empty one, 12 AI players, `PlyrCivilian`),
1,340 teams, no invalidated call. `SkirmishAmerica` has 323 scripts in 32 groups using 26
condition and 45 action types; all players together use 33 condition and 56 action
types. `--full` emits the decoded file.

## Players and teams

A skirmish scenario's players and teams follow startNewGame
(`rgenerals_scenario::players::skirmish`): `prepareForMP_or_Skirmish` keeps only the
civilian map side and loads the `.scb` when no skirmish side has scripts; each lobby slot
adds side `player<i>` with singleton team `teamplayer<i>`, then the replay observer;
`validateSides` re-adds the neutral side and every default team; `Player::initFromDict`
makes a human slot take the civilian skirmish side's list and an AI slot (`"ai": true`)
take its skirmish side's name, list and teams qualified with its start index, replacing
`teamplayer<i>`. The world holds the registry (`rgenerals_sim::players`): map objects join
`validateTeam(originalOwner)`, everything created later joins its player's default team,
and a garrisoned building takes its first rider's default team and reverts when empty.
Tournament Desert with a human and a USA AI: players neutral, `PlyrCivilian`, `player0`,
`SkirmishAmerica1` and `ReplayObserver`; the AI owns `teamSkirmishAmerica1` and 102 more
`.scb` teams. TeamTemplateInfo production data and script hooks are retained; script
references receive the start qualifier. Runtime objects keep both a
prototype and a stable instance identity, including garrison ownership restoration.
Joining a team (Object `setTeam`) prepends the object to the member list, so team
scripts walk the newest member first, and a team's "first member" (leader, estimated
position, reinforcement origin) is its newest.

A scenario with `"map_sides": true` and no lobby is a game without one (single player
or the shell map). It skips `prepareForMP_or_Skirmish`, so every map side keeps its
own teams, TeamTemplateInfo data and script list (unqualified), and only the replay
observer is added before `validateSides`. `PlayerList::newGame` makes the first human
side the local player. Each player starts with its PlayerTemplate's StartMoney, else
GameData DefaultStartingCash, plus the side's `playerStartMoney`. There is no
skirmish victory rule. Evidence: `skirmish::shell_map_keeps_its_sides_teams_and_scripts`.

A `map_sides` scenario with `"challenge": {"template", "color"}` is a Generals'
Challenge game (TheChallengeGameInfo): one human lobby slot (`player0`, the
persona's PlayerTemplate, random start and color) joins the map's own sides, with
no `prepareForMP_or_Skirmish` because it has no AI slot. That slot is the local player
(`multiplayerIsLocal`), gets its starting buildings, DefaultStartingCash (unless the
template has StartMoney) and an unshrouded map. It takes the placeholder ThePlayer's
enemies both ways. Without a ThePlayer, it is the enemy of every player except the neutral
player and PlyrCivilian. Scripts read "ThePlayer" and "teamThePlayer" as the local
player and its default team, and the skirmish enemy skips the human ThePlayer.
Evidence: installed `a_challenge_adds_the_local_slot_to_the_map_sides` and synthetic
`team_scripts::tests::a_challenge_reads_the_player_as_the_local_player`.

Lobby slots accept `"team": N`: equal nonnegative teams are allied; omitted or
negative teams are solo. GameLogic::startNewGame builds each slot's allies/enemies,
and PlayerList::newGame resolves map-side `playerAllies`/`playerEnemies` by
playerNameKey, then sets self ALLIES and neutral NEUTRAL. Relationships are directed;
unspecified entries are neutral. Targeting, projectile filters, pathfinder ally
checks, AI enemy selection, allied support and [vision](PARTITION.md#shroud-and-fog)
use these records. TransportContain retains its own-player boarding restriction.
Source-derived synthetic AI selection and mutual-victory tests supplement
`skirmish::lobby_allies_share_vision_healing_and_victory` (local stock-data integration).
`TEAM_SET_OVERRIDE_RELATION_TO_TEAM` sets a directed override between existing team
instances. TEAM_SET/REMOVE_OVERRIDE_RELATION_TO_PLAYER set or clear a team's view of a
player, PLAYER_SET/REMOVE_OVERRIDE_RELATION_TO_TEAM a player's view of a team instance,
and PLAYER_RELATES_PLAYER the player relationship (the override actions name the side
itself, `findPlayerWithNameKey`). Object relationships follow Team::getRelationship:
the team-to-team override, then team-to-player, then the player's team override
(Player::getRelationship), then the players' relationship. Each check uses the
original's form: object to object (attacks, special abilities such as capture,
hijack, sabotage, demo traps, kill credit, blast, EMP, leaflet and neutron filters,
rappel clearing, command-button hunting, enemy sighted), a player to an object's
team (PartitionFilterPlayerAffiliation, which also passes the player's own objects;
construction clearing; the AI's supply and safety searches), or a team or player to
another player's default team (disguises, apparent garrison owners, spy vision, the
AI's enemy, victory alliances, self-destruct heirs). Evidence:
`skirmish::a_team_override_spares_a_vehicle_from_hijacking`,
`skirmish::rangers_do_not_capture_an_allys_building` and the source-derived synthetic
evidence:
`objects::team_scripts::tests::player_units_in_area_refresh_and_team_relations_are_directed`
and `overrides_attackers_and_team_transfer`.

Each AI lobby slot accepts `"difficulty": "easy"`, `"medium"` (the default) or
`"hard"`, the lobby's Easy, Medium and Hard Army. GameLogic's SLOT_EASY_AI/MED_AI/BRUTAL_AI mapping sets
Player::getPlayerDifficulty to internal Easy/Normal/Hard; human and map players use
global Normal. These select executeScript's easy/normal/hard flags and
TeamPrototype's production conditions. The stock USA opening is power first on
Easy/Medium and barracks first on Hard; an installed gameplay test checks all three.
This is source-derived and local integration evidence; the difficulty also picks
squad victims (TEAM_ATTACK_TEAM below).

A scenario naming a `difficulty` is a single-player game (GAME_SINGLE_PLAYER: a mission
or a challenge; the shell map names none). Each object then takes its controlling
player's difficulty bonus when created (`Object::initObject`,
`Player::friend_applyDifficultyBonusesForObject`): GameData's
`HumanSoloPlayerHealthBonus_*`/`AISoloPlayerHealthBonus_*` scale its maximum health
with the ratio kept, and it holds the SOLO_HUMAN_* or SOLO_AI_* weapon bonus condition
(stock: the human has 150%/100%/80% health, the computer 80%/100%/120% rate of fire).
OBJECT_ALLOW_BONUSES removes or reapplies it on every object and sets it for new ones
(`campaign_easy_difficulty_bonuses`, local integration). The factor is the creating
player's: a unit made for a computer side and handed over by TEAM_TRANSFER_TO_PLAYER
keeps it (md_usa03's Burton stays at 200).

Campaign missions and Generals' Challenge opponents are checked by `mission_backlogs`
(local integration): loading each Campaign.ini map with its own sides, as the shell
starts the mission, reaches no unported script, module or boundary. Whether a mission
can be won is not pinned, since a player's winning orders move with any balance or AI
change.

## Engine

The host converts each player's list (`rgenerals_scenario::scripts`): a lobby player's copy
is qualified (`duplicateAndQualify`: script/group names and COUNTER, FLAG, SCRIPT,
SCRIPT_SUBROUTINE and TEAM other than `<This Team>` parameters get the start index; a
SIDE naming the qualified skirmish side becomes the player's name). The sim
(`rgenerals_sim::scripts`, `World::enable_scripts`) gives each delayed script a random first
frame (newMap's `checkConditionsForTeamNames`), then runs `ScriptEngine::update` first
in every frame: countdown timers, then per list its top-level scripts and active
non-subroutine groups, with each player's difficulty, delay, one-shot, false actions and
subroutines as `executeScript`. Ported conditions: CONDITION_TRUE/FALSE, FLAG, COUNTER,
TIMER_EXPIRED, PLAYER_HAS_OBJECT_COMPARISON (object-type lists), BUILT_BY_PLAYER,
PLAYER_HAS_CREDITS (reversed operands), START_POSITION_IS, SKIRMISH_PLAYER_FACTION,
the three power checks, the seven TEAM_*_AREA_* tests (Team.cpp `allInside`,
`someInsideSomeOutside`, `didPartialEnter`, `didAllEnter`, `didPartialExit` and
`didAllExit` over the considered members; enters and exits count this or last frame
and need the team's m_enteredOrExited; an exit registers on the move after leaving,
since `setTriggerAreaFlagsForChangeInPosition` tests the previous position),
NAMED_INSIDE/OUTSIDE_AREA (the truncated position in the polygon) and
NAMED_ENTERED/EXITED_AREA (`didEnter`/`didExit`, never for INERT),
NAMED_OWNED_BY_PLAYER and TEAM_OWNED_BY_PLAYER (the controlling player),
the object status conditions (see the mission calls below), PLAYER_BUILT_UPGRADE and
PLAYER_TRIGGERED/COMPLETED_SPECIAL_POWER (each consumes one notification; the _FROM_NAMED forms
only the named source's, and are false once it is gone), PLAYER_CAN_PURCHASE_SCIENCE,
PLAYER_HAS_SCIENCEPURCHASEPOINTS, SKIRMISH_COMMAND_BUTTON_READY_ALL/PARTIAL,
SKIRMISH_NAMED_AREA_EXIST, SKIRMISH_PLAYER_HAS_COMPARISON_CAPTURED_UNITS (team members a
crew took over from unmanned, Object::setCaptured), SKIRMISH_PLAYER_HAS_DISCOVERED_PLAYER (a
team member partly clear to the other player), SKIRMISH_PLAYER_HAS_PREREQUISITE_TO_BUILD
(Player::canBuild for any type), SKIRMISH_SUPPLIES_VALUE_WITHIN_DISTANCE (the richest
neutral, on-map warehouse within the area radius plus the distance) and
SUPPLY_SOURCE_ATTACKED (AIPlayer::isSupplySourceAttacked; false without an AI). The midway
special power conditions, MISSION_ATTEMPTS, the defunct PLAYER_SELECTED_GENERAL pair and the
caseless UNIT/TEAM_COMPLETED_SEQUENTIAL_EXECUTION are always false, as nothing notifies a
midway power and evaluateMissionAttempts returns false; HAS_FINISHED_VIDEO is false too, since
the original's notifyOfCompletedVideo calls are commented out. DEBUG_CRASH_BOX (debug builds
only) and OBSOLETE_SCRIPT_1/2 do nothing. Ported actions: NO_OP, flags, counters, the two timers, SET_RANDOM_TIMER,
STOP/RESTART_TIMER, ENABLE/DISABLE_SCRIPT, CALL_SUBROUTINE, OBJECTLIST_ADDOBJECTTYPE,
PLAYER_GIVE_MONEY, PLAYER_SET_RANKLEVEL (lowering first resets the rank, `resetRank`: the player keeps only the intrinsic and rank-one sciences and points), base/unit construction switches (Player::allowedToBuild for every player: build orders are refused, and ProductionUpdate cancels and refunds a disallowed queued unit other than a dozer; AIPlayer::queueDozer turns units on for the moment it queues one), SKIRMISH_BUILD_BUILDING,
AI_PLAYER_BUILD_SUPPLY_CENTER, the base defense/structure builds, AI_PLAYER_BUILD_UPGRADE,
AI_PLAYER_BUILD_TYPE_NEAREST_TEAM (buildSpecificBuildingNearestTeam: only an illegal
first spot is searched around, so a legal one builds nothing, as written),
TEAM_SET_ATTITUDE, TEAM_STOP_SEQUENTIAL_SCRIPT and RECRUIT_TEAM (an inactive instance
recruits within the given radius, then activates). BUILD_TEAM dispatches by qualified prototype name to the original priority queue.
OBJECTLIST_REMOVEOBJECTTYPE drops a list left empty; NAMED_ADD_SPECIAL_POWER_COUNTDOWN moves
the module's ready frame; PLAYER_ADD_SKILLPOINTS promotes through Player::addSkillPoints;
PLAYER_ENABLE/DISABLE_FACTORIES set OBJECT_STATUS_SCRIPT_DISABLED on the player's team members of
the template; NAMED_RECEIVE_UPGRADE gives the object upgrade; TEAM_REMOVE_OVERRIDE_RELATION_TO_TEAM
clears a team override; TEAM_SPIN_FOR_FRAMECOUNT and UNIT_GUARD_FOR_FRAMECOUNT (guarding its
position) hold the sequential script; PLAYER_GARRISON_ALL_BUILDINGS sends each AI team member to
the farthest enterable structure from (50, 50, 50), since every aiEnter in the original's
near-to-far loop replaces the last; QUICKVICTORY ends the game victorious on the next frame with
no window. TEAM_ALL_USE_COMMANDBUTTON_ON_NAMED and the _NEAREST_ENEMY_UNIT/_ENEMY_BUILDING/
_ENEMY_BUILDING_CLASS/_GARRISONED_BUILDING/_KINDOF variants press the button at the named unit or
the nearest valid enemy target; SKIRMISH_PERFORM_COMMANDBUTTON_ON_MOST_VALUABLE_OBJECT at the
enemy with the highest BuildCost in range. TEAM_COLLECT_NEARBY_FOR_TEAM and
PLAYER_CREATE_TEAM_FROM_CAPTURED_UNITS do nothing, as in the original.
SKIRMISH_ATTACK_NEAREST_GROUP_WITH_VALUE attack-moves the team to the first cell, breadth
first from its center, whose enemy cash value (each object's BuildCost spread over its
vision range at its last cell maintenance, `Object::addValue`) exceeds the value; the
target is the cell index times the cell size, as in the original, and nothing is ordered
for other comparisons or without such a cell, where the original's location is unset
(`base::team_attack_moves_to_the_nearest_enemy_value`).
NAMED_FIRE_WEAPON_FOLLOWING_WAYPOINT_PATH force-fires the unit's last
CapableOfFollowingWaypoints weapon at its own position, and the missile's AI follows the
path from the waypoint closest to the unit (AIFollowWaypointPathState: the machine goal
is the current waypoint, so the missile's lock distance applies to it, and each finished
leg draws a next link); the shot's event log entry and the last leg's precise-Z
locomotor setting are not ported (`aircraft::scripted_tomahawk_follows_a_waypoint_path`).
TEAM_GUARD_AREA guards a qualified map trigger area ([GUARD](ATTACK.md#trigger-area-guards));
team hooks and sequences are below. Reaching another condition skips that script for the
frame (neither branch runs); another action is skipped; each records one boundary per
name. `checkConditionsForTeamNames` picks the conditions' condition team: the first
team named with teamMaxInstances of two or more that is not a singleton, else the last
other named team. A script with one runs once per existing instance, newest first, as
the condition team; a one-shot still runs for the rest of the instances, and false
actions there never deactivate it. Without one, or with no instance, it runs once.

## Skirmish AI base building

`World::enable_skirmish_ai` takes AIData (structure timer, Poor/Wealthy rates,
RebuildDelayTimeSeconds, SupplyCenterSafeRadius, RotateSkirmishBases), the difficulty's
SideInfo ResourceGatherersEasy/Normal/Hard (plus the free gatherer, as
AIPlayer::checkForSupplyCenter), and the side's last
`SkirmishBuildList` after the start buildings. `AISkirmishPlayer::newMap` destroys the
start Command Center and rebuilds it from the list turned onto it (3π/4; the loop tests
the list head, so every entry turns). Each frame after the pathfind queue,
`doBaseBuilding`'s timers run `processBaseBuilding`: the first safe priority entry (the
scripts' SKIRMISH_BUILD_BUILDING marks them), the power override and the source's
`canMakeUnit(bldgPlan)` quirk for automatic entries, then `buildStructureWithDozer`
(enemy-overlap and legality checks, the skirmish ring search) and the structure timer.
`buildBySupplies` picks the warehouse nearest the base worth the cash (halving), not
nearer the enemy's structures, and prepends a priority entry beside it; findDozer,
isLocationSafe (stealthed, undetected enemies do not count), acquireEnemy and
checkForSupplyCenter are ported. `DozerAIUpdate::construct` lets a computer player's
dozer skip `canMakeUnit` (prerequisites, money, count limit) and the location test,
so a lost Barracks does not stop an Airfield or War Factory going up; the command set
is still checked and the withdrawal takes at most the player's money.
`skirmish::usa_ai_builds_under_a_parked_spy_drone` keeps building under an enemy Spy
Drone. Tournament Desert: the
AI builds a power plant, supply center, barracks, airfield, war factory, strategy
center and a second power plant in the playable skirmish.

SKIRMISH_BUILD_BASE_DEFENSE_FRONT/FLANK build the side's `BaseDefenseStructure1`, and
SKIRMISH_BUILD_STRUCTURE_FRONT/FLANK a named one, through `buildAIBaseDefenseStructure`
(`objects/skirmish_ai/defense.rs`): the direction from the base center to the closest
waypoint of the player's own Center path (front; else the enemy's structure center) or,
alternately, its Backdoor and Flank paths (flank; none skips), on a circle of the base
radius plus `SkirmishBaseDefenseExtraDistance`. Candidates fan out from that point in
steps of two bounding diameters, alternately either side, with persistent per-path
counters; the first spot legal without a builder (NO_OBJECT_OVERLAP) is prepended as a
build-once priority entry, and a left angle beyond 60 degrees gives up. On Tournament
Desert the Normal scripts place a Fire Base and a Patriot toward Center2 and a Patriot
toward Backdoor2. AI_PLAYER_BUILD_UPGRADE (`AIPlayer::buildUpgrade`) queues an
affordable player upgrade, neither queued nor complete, at the first finished, unsold
build-list structure that can research it (TOW Missile at the war factory).

A build site the dozer has no quick path to (`clientSafeQuickDoesPathExist`) teleports the
dozer onto the spot before it starts building, as `buildStructureWithDozer` does.

A destroyed GLA entry takes the rebuild hole its structure left (`getSpawnerID`) and,
once the hole rebuilds it, the new structure (`getReconstructedBuildingID`), so the AI
sends no worker to a site its hole is rebuilding.

Not ported: map-embedded player scripts' own behavior beyond the subset and object
upgrades from scripts.

### Mission computer players

`Player::setPlayerType` gives every named computer side that is not a skirmish slot
the base `AIPlayer` (the neutral player gets none), on the same state with `mission`
set. It builds from its map side's build list (`PlayerList::newGame`'s
setBuildList: buildingName, initial health and unsellable carry over, -1 rebuilds is
unlimited). `AIPlayer::newMap` prepends the player's ProductionUpdate objects as
unrebuildable entries (oldest first) and only builds or adds the extra rebuild to the
map's own entries. Its `doBaseBuilding` has no three second structure timer cap and
its `processBaseBuilding` hands the first buildable missing entry in list order to a
dozer, one per pass, without the skirmish safety, automatic, priority, power and
`canMakeUnit` checks; a dead builder's site goes to `findDozer`. The placement search
steps every cell out to ten cells. `doTeamBuilding` has no team timer cap and checks
every five seconds (two for a skirmish AI). Its constructor turns unit building off
(`setCanBuildUnits(false)`), so BUILD_TEAM and team production wait for the map's
PLAYER_ENABLE_UNIT_CONSTRUCTION. Only the dozer and supply-truck orders turn it on for
the moment they queue (the skirmish AI starts with it on). The AI always takes SkillSet1;
SKIRMISH_BUILD_BUILDING, the base defense calls and `getAiEnemy` do nothing.
`economy::tests::mission_ai_prepends_factories_and_skips_the_skirmish_hooks` is
source-derived. The build list's rally offset never applies in the original (`gotOffset` is
never set). Not ported: the build list's object script (`runObjectScript` with the building
as `<This Object>`), which no stock campaign or challenge map sets.

## Economy production lifecycle

The connected economy slice precedes authored combat teams: AIPlayer's queue and
production callbacks require the supply center's one-shot SpawnBehavior free unit.
Authored instances share
the queue through the lifecycle below.
Economy orders use the already-active default team; completed orders pass through the
ready queue without new OnCreate actions. Polling follows ready → queued → production,
with two-second retries (five for a mission AI) shortcut by structure/unit completion. Cancellation retains
the work order while its factory exists, as `validateFactory` does in the source.
Missing/captured factories clear on validation and retry on the following poll.

In the playable skirmish the AI gets the free Chinook, trains paid gatherers and expands
on supply income; a script-trained reserve dozer resumes base building after the first
dies. Synthetic tests cover rejection, queue/accounting, producer death,
disabled building and clone agreement. Computer trucks double the warehouse scan
radius. Evidence is source-derived and stock-data, not stock-executable verified.

| Stage | Original source |
|---|---|
| Missing builder queues one required default-team order, temporarily enabling units | AIPlayer.cpp `queueDozer`, `dozerInQueue`, `findDozer` |
| Supply demand queues one gatherer, temporarily enabling units; current=-1 awaits the free spawn without payment | AIPlayer.cpp `checkForSupplyCenter`, `queueSupplyTruck` |
| Find idle factory first, optionally last busy one; deduct cost only on successful production | AIPlayer.cpp `findFactory`, `startTraining`; ProductionUpdate.cpp `queueCreateUnit` |
| Free one-shot spawn waits for construction, exits through the supply center | SpawnBehavior.cpp `update`, `shouldTryToSpawn`, `createSpawn` |
| Produced unit completes the first matching factory/type order and gets its dock | AIPlayer.cpp `onUnitProduced` |
| Completed orders leave the build queue; missing/captured factories retry | AIPlayer.cpp `checkQueuedTeams`, `checkReadyTeams`, `queueUnits`, `WorkOrder::validateFactory` |

## Authored team production lifecycle

The first Normal wave is selected automatically from `_USA_1ST_WAVE_N`; the dozer
replacement script also reaches BUILD_TEAM. TeamTemplateInfo supplies composition,
priority, limits, timeouts and qualified production/OnCreate script names. A production
condition copies only a script enabled for its owner's difficulty; missing or
disallowed scripts stay rejected. The copy ignores active/one-shot state, evaluates
immediately once, and then uses its delay independently of the ordinary script.

| Stage | Source |
|---|---|
| Validate factories/cost; scripted singleton rejects existing members | AIPlayer `isPossibleToBuildTeam`, `buildSpecificAITeam` |
| Select highest priority candidates after production condition/limit/queue checks | AIPlayer `isAGoodIdeaToBuildTeam`, `selectTeamToBuild`; TeamPrototype `evaluateProductionCondition` |
| Create inactive instance; prepend optional then required work orders | TeamFactory `createInactiveTeam`; AIPlayer `buildSpecificAITeam` |
| Recruit or train; callback moves unit to that instance, clears its factory | AIPlayer `queueUnits`, `onUnitProduced`; Team `tryToRecruit` |
| Timeout tests required counts including in-flight work; disband or wait for builds | AIPlayer `checkQueuedTeams`; TeamInQueue predicates/`disband` |
| Ready on idle/60-second timeout; mark active, run OnCreate next ScriptEngine update | AIPlayer `checkReadyTeams`; Team `setActive`/`updateState` |

Activated teams' OnCreate guards run TEAM_GUARD_AREA on the original polygon guard
machine. Each ScriptEngine update, Team `updateState` then runs an active team's hooks
with it as `<This Team>`. onDestroyed counts every member at creation (the dead
included) and sets the threshold to the count less count × teamDestroyedThreshold,
truncated and kept within 0..count-1. It fires once, when the living count changes and
falls to the threshold. onIdle fires on every frame after the first on which a team
with a living AI member has all its living AI members idle. The enemy sighted and all
clear hooks run when a team with a living member changes between seeing and not
seeing an enemy: any living member with a living enemy on its side of the map edge
within its vision range (2D centers). The unit destroyed hook runs from the end of
Object `onDie` (Team `notifyTeamOfObjectDeath`): at once, or after the running
scripts when a script caused the death. Synthetic tests cover the hooks, including
`team_sighting_and_unit_death_hooks_run_their_scripts`.


Production is enabled for the host's qualified team catalog (`rgenerals_sim::teams` and
`objects/teams.rs`). Conditions use private copies with the source's first-evaluation
and delay behavior; active/one-shot state of the ordinary script does not gate them.
Selection checks instance limits, existing builds, factories, average composition
cost, idle factories and highest priority, then randomly chooses among ties.
Work orders preserve required/optional prepend order and priority busy-factory rules
(a minimum above the maximum, as in Generals' GLA08, only skips the negative optional order);
callbacks count completions independently of live casualties. Recruitment uses the
lower-priority/recruitable/held checks and first-default-member distance override.
Timeouts count in-flight required units, wait for outstanding production, or disband
to the default team without cancelling the factory queue. Empty active non-singletons
are removed in prototype/instance order. Creation runs after ordinary scripts on the
next ScriptEngine update; production actions run twice, first without player/team
context, then with the created instance, as the source does.

The Normal opening trains its reserve dozer, Ranger/Humvee teams and later teams in
the playable skirmish; the economy tests cover staging and activation.
The free-spawn construction check now uses the site's under-construction status,
not the builder's CONSTRUCTING condition, so supply orders receive their free unit
after completion. Host-prepared products whose movement is unsupported stay named
capability boundaries and cannot silently disappear from a team's required counts.
Synthetic tests cover priorities/limits, money/factory rejection, recruitment,
required/optional completion, timeout/disband, callback timing and clone identity;
installed checks cover qualified composition and CPU-only game client preparation of a
synthetic stock skirmish. This is source-derived/stock-data evidence, not executable
verification. Trained teams guard their perimeter polygons and launch their attack
sequences.

teamAutoReinforce (AIPlayer `selectTeamToReinforce`) runs inside team selection, after
the highest buildable priority is known and before an empty candidate list returns.
The first auto-reinforcing prototype above that priority with nothing in the build
queue chooses its oldest non-empty instance's last unit slot that is short of
teamUnitMaxCount and has an idle factory. One required unit order is prepended; the
unit is recruited near the newest member and idled, otherwise trained. Selection does
not reset the team timer. The order expires and disbands like a new team, which moves
the whole existing team to the default team (the source behavior). Readiness waits on
the reinforcement alone, then AIUpdateInterface `joinTeam` moves it to the first other
non-held member if that member idles; otherwise the newcomer idles, because `joinTeam`
re-enters the state it has just cleared. A synthetic economy test covers the cycle.

## Team hooks and sequential scripts

`objects/team_scripts.rs` ports Team::updateGenericScripts: after each player's
AISkirmishPlayer update, every non-removed instance of the player's prototypes (newest
first) evaluates its teamGenericScriptHook0..15 conditions with the team as calling
team and no active, difficulty or delay check; a missing script disables its slot
and a one-shot hook stops after firing. TEAM_INSIDE_AREA_PARTIALLY is true when any
considered member (live, not inert, locomotor surfaces matching; no AI counts as
ground) is inside the area. TEAM_EXECUTE_SEQUENTIAL_SCRIPT(_LOOPING) idles the team and
chains the script behind its running sequence. After `updateTeamStates`, each step runs
when the team group is idle, further steps run in the same frame while it stays idle
(spin limit 20), a dead group drops its chain and a finished script loops or ends.
A step also waits out m_framesToWait: TEAM_GUARD_FOR_FRAMECOUNT idles the team and
sets it on the first sequence running on the team (`setSequentialTimer`). It counts
down once in its own frame, and the next step runs at zero, idle or not.
TEAM_WAIT_FOR_NOT_CONTAINED_ALL holds while every member is contained, and _PARTIAL
while any member is (`evaluateTeamIsContained`).
SKIRMISH_WAIT_FOR_COMMANDBUTTON_AVAILABLE_ALL holds its step (m_dontAdvanceInstruction)
until every team member with the button has its special power ready.
TEAM_GUARD_IN_TUNNEL_NETWORK sends every mobile member into AI_GUARD_TUNNEL_NETWORK
([TRANSPORT](TRANSPORT.md#tunnel-networks)); the Hard GLA AI uses it, and installed
tests run it. Ported sequence actions: TEAM_LOAD_TRANSPORTS (`doLoadAllTransports`: PartitionSolver's fast solution
sorts the members other than transports by TransportSlotCount and the transports by
slot capacity, both largest first, and gives each member the first transport with room;
riders already inside and whether the member may enter are not considered, so in a
default team the start dozer claims a Humvee; placed members with an AI enter from
script; an installed test pins this), SKIRMISH_MOVE_TO_APPROACH_PATH (closest waypoint labeled with the enemy's
start, groupMoveToPosition from script, with infantry and `friend_moveVehicleToPos`
vehicle columns), SKIRMISH_FOLLOW_APPROACH_PATH as a team and TEAM_HUNT. An alert or
aggressive AI unit's plain AI_MOVE_TO becomes an attack move and its waypoint follow
an attack-follow (getMoodMatrixActionAdjustment), so the aggressive replacement-dozer
team attack-moves to its build sites.

Map scripts also order named units and teams. TEAM_FOLLOW_WAYPOINTS starts from the
path waypoint closest to the members' mean position, as a team or as individuals.
NAMED_FOLLOW_WAYPOINTS starts from the waypoint closest to the unit, as an individual.
The _EXACT variants (AIFollowWaypointPathExactState) preset the path through each
waypoint's first link (up to 1024 points, the last snapped to the pathfinder, a team
member keeping its offset from the center at the group's speed) and walk it through
other units and off the map. A path that ends records its last waypoint for that AI
update (`setCompletedWaypoint`; the exact state records its first), which is when
NAMED/TEAM_REACHED_WAYPOINTS_END hold for a waypoint labelled with the path.
MOVE_NAMED_UNIT_TO moves to a named waypoint and MOVE_TEAM_TO group-moves the team's
mobile AI members there. TEAM_GARRISON_SPECIFIC_BUILDING sends the team's group
into a named container that is a structure nobody entered this script pass, or that
the team's player just entered (getPlayerWhoEntered).
TEAM_GARRISON_NEAREST_BUILDING fills buildings nearest (3D) the first member on its
side of the map edge, free slots in member order: internet centers of any owner when
that member is a MONEY_HACKER, otherwise structures `canPlayerGarrison` allows the
team's controller (its own, or empty under a team it is neutral to). NAMED_USE_COMMANDBUTTON_ABILITY presses each button of that name in the
unit's command set, and NAMED_USE_COMMANDBUTTON_ABILITY_ON_NAMED at a named target.
NAMED_SET_SPECIAL_POWER_COUNTDOWN sets the unit's module ready the seconds from now
(a shared power's player timer is untouched, as in the original). NAMED_HUNT hunts.
TEAM_KILL empties the members' containers, kills the members and turns tech
buildings neutral. IDLE_ALL_UNITS moves every human player's non-structure team
member with an AI to its own position. NAMED_FIRE_SPECIAL_POWER_AT_WAYPOINT fires the unit's module of
the power at the waypoint as COMMAND_FIRED_BY_SCRIPT. PLAYER_RELATES_PLAYER sets the
first player's relationship toward the second, and PLAYER_GRANT_SCIENCE grants a
science ([promotions](UPGRADES.md#generals-promotions)). NAMED_ATTACK_NAMED force-attacks
without a shot limit. NAMED_SET_HELD sets or clears DISABLED_HELD. TEAM_GUARD guards
each member's own spot, and TEAM_GUARD_POSITION a waypoint, both GUARDMODE_NORMAL.
TEAM_DELETE destroys the members; a player's default team first empties its
containers. NAMED_EXIT_ALL evacuates. CREATE_NAMED_ON_TEAM_AT_WAYPOINT creates an
object on the team at the waypoint, making and activating the team when it has no
instance; it takes the name unless a living object holds it.
CREATE_UNNAMED_ON_TEAM_AT_WAYPOINT does the same without a name, and CREATE_OBJECT
(doCreateObject) at a coordinate and angle, named by
UNIT_SPAWN_NAMED_LOCATION_ORIENTATION. TEAM_TRANSFER_TO_PLAYER hands the team's
prototype to the player: every instance's members answer to it, and this team's
members relook and update their upgrade modules; their power stays counted for the
old player, as in the original. A handed-over default team takes its old player's
later creations (death debris and other default-team objects) to the new owner. PLAYER_SET_MONEY withdraws all money and deposits the
amount (a negative amount wraps as unsigned). TEAM_ATTACK_NAMED is groupAttackObject
without a shot limit. TEAM_ATTACKED_BY_PLAYER is true when a member's last recorded
damage source still exists and belongs to the player. NAMED_ATTACKED_BY_PLAYER also
accepts the damage's recorded source player. Both stay true until another source
damages the unit. NAMED/TEAM_ATTACKED_BY_OBJECTTYPE test the recorded source
template, else the living source's. TEAM_CREATED holds from a team's creation to its
onCreate update. NAMED_BUILDING_IS_EMPTY needs a container holding nothing.
Evidence: `attacker_types_team_creation_named_spawn_and_team_kill`. CREATE_REINFORCEMENT_TEAM
without a transport makes a new instance. Its units line up from the
teamReinforcementOrigin waypoint (else the destination), 2.25 major radii apart, a
row of two radii per unit line. The team activates and, from an origin elsewhere,
group-moves to the destination. With a teamTransport the transport is made first
at the origin. teamStartsFull loads the members into the team's other transports
with the PartitionSolver's fast first fit, largest first. The remaining members
board the transport; when it is full another one is made at the destination, offset
by the transport count times its major radius (the original's position quirk). A
DeliverPayloadAIUpdate transport wraps each member in its PutInContainer and flies
a delivery with its module data; only the first transport's module is called, so
extra transports stay put. Other transports get `aiMoveToAndEvacuate`, or with
teamTransportsExit `aiMoveToAndEvacuateAndExit`. Members left outside move to the
destination unless held. The team stays inactive until a transport unloads.
Evidence: the synthetic `reinforcements_board_transports_and_wait_for_them`.
The map vision calls work on the [shroud](PARTITION.md#shroud-and-fog) for the named
player, else for every human player (the original ANDs an uninitialized mask with
the human masks; this takes the evident intent). MAP_REVEAL_ALL_PERM adds a lasting
looker to every cell; MAP_REVEAL_ALL_UNDO_PERM runs the pending undos and removes one;
MAP_REVEAL_ALL looks and releases (shroud to fog); MAP_SHROUD_ALL runs the pending
undos and pulses a shrouder over every cell, so unlooked cells shroud again.
MAP_REVEAL_AT_WAYPOINT is a quick look (`doShroudReveal` then `undoShroudReveal`) and
MAP_SHROUD_AT_WAYPOINT a `doShroudCover`/`undoShroudCover` pulse at the waypoint.
MAP_REVEAL_PERMANENTLY_AT_WAYPOINT creates a saved named reveal (a name in use keeps
its first definition) and looks for its player; MAP_UNDO_REVEAL_PERMANENTLY_AT_WAYPOINT
removes that look and the name. A redefinition still looks again, so one undo then
leaves a looker, as in the original. MAP_SWITCH_BORDER is described below. Evidence:
`scripts::map_vision_actions_reveal_and_shroud_cells`. The named-unit orders choose
LOCOMOTORSET_NORMAL first, and all of them come from CMD_FROM_SCRIPT. Local
integration: `skirmish::shell_map_keeps_its_sides_teams_and_scripts` (ShellMapMD).

`ai/waypoint.rs` ports AIFollowWaypointPathState and AIAttackFollowWaypointPathState
as a team or as individuals over the map's linked waypoints (addWaypointLink, bidirectional paths):
members keep their offset from the team group's center at the group's speed, the
team's current waypoint keeps them on one segment, a random link other than the way
back is chosen next (individuals skip the team's current waypoint and group speed,
and an alert one converts to the individual attack-follow), and a skirmish team arrives when its center is within count ×
SkirmishGroupFudgeDistance of the goal. AIHuntState scans every second for the
closest attackable enemy at any range and succeeds when none is left. Members of a
`teamAttackCommonTarget` team share a victim (Team::get/setTeamTargetObject, computer
players above Easy only): a hunter without attack info takes it outright, one with attack info
keeps it unless the closest enemy has a higher priority, and either stores its choice;
the first member to fire claims a free target; guards take it before scanning and the
inner and aggressor guard states clear it on exit; mood scans return it when the
member can attack it. A dead, contained, undetected-stealthed or aircraft target is
dropped. A synthetic test covers the hunt and guard choices. Computer
players' units acquire enemy buildings, and their mood scans ignore attack range
(WITHIN_ATTACK_RANGE is for human players). In the playable skirmish the
5403 wave attack-follows into player 1's base, destroys it by about 12100 and idles
at the path end; later waves take the Center and Flank paths. Before the follow,
`AISkirmishPlayer::checkBridges` walks the path from the approach waypoint and queues
for repair (`repairStructure`) the first destroyed bridge whose repair would join the
team's first member to a waypoint it cannot reach (`findBrokenBridge`,
`PathfindLayer::connectsZones`); mission AIs skip it. Source-derived synthetic
`route::bridge_layer_carries_a_path_over_a_trench` checks the broken-bridge search.
The follow runs as a team or as individuals (`groupFollowWaypointPath`). Boundaries:
off-map waypoint goals and crates.

TEAM_ATTACK_AREA puts each mobile member in AI_ATTACK_AREA (AIAttackAreaState): the hunt's
attack-then-idle machine, rescanning once a second for the closest enemy inside the trigger
area (attack priorities apply, no line of sight) and succeeding when none is left; an
out-of-ammo unit fails. TEAM_AVAILABLE_FOR_RECRUITMENT overrides the team's
teamIsAIRecruitable for `tryToRecruit`. TEAM_INCREASE/DECREASE_PRIORITY move the
prototype's production priority by its success increase or failure decrease.
TEAM_PARTIAL_USE_COMMANDBUTTON presses a button on the truncated percentage of the
members it is valid for: for an upgrade, a producer with no upgrade queued, affected by
and without it; otherwise an untargeted button whose power works without a target
(remote charges, CIA intelligence, communications download, dirty nuke, battle plans,
Baikonur), readiness unchecked.
TEAM_CAPTURE_NEAREST_UNOWNED_FACTION_UNIT sends the team into the closest unmanned object
it does not own, and PLAYER_ALL_DESTROYED holds when the player has no living object but
projectiles, inert things and mines. Evidence: `skirmish::script_team_attacks_an_area`.

### Reached boundaries of the stock USA AI

Tournament Desert, USA against an idle player 1 for 54,000 frames (`rgenerals-cli sim run
--notes`) reaches no script or team boundary, and every SkirmishAmerica condition,
action and team field has a mapping.

`skirmish::usa_ai_destroys_an_idle_player` runs with victory enabled for the full
54,000 frames and rejects reached unsupported boundaries, allowing only the documented
undefined-read notes in [PATHFINDING](PATHFINDING.md). It pins base construction,
the first wave, the destruction of player 1's Command Center and dozer, and the AI
as sole winner. The test owns tick and score expectations.

Each faction and general has a landmark test (`skirmish::*_ai_landmarks`). The test plays the stock
AI against itself at Normal on Tournament Desert and checks tick windows taken from
the scripts and AIPlayer, not from rgenerals runs:

- The first structure starts on frame 2: the script fires on frame 1 and
  `m_structureTimer(2)` is ready on frame 2.
- Each BUILT_BY_PLAYER follow-up starts within one 2-second `m_buildDelay` of its
  trigger finishing. GLA's frame-1 barracks waits for a second worker.
- No `_*_1ST_WAVE_N` team member appears before frame 1200, the earliest frame
  `_ESCALATION` can reach 5.
- `_LAUNCH_ATTACK` rises within [5400, 5460] for one frame, then again 2700 frames
  later. The 10-second escalation, the 5-second `Attack Wave 1 Set` and the 90-second
  `Attack Wave 1 Execute` all start within 0-2 s.

The stock data gives three quirks:

- The SuperWeapon General's `USA Barracks - N` waits for its own barracks, so it never
  queues one.
- The Stealth General's first wave needs bomb trucks and so waits for a Palace. It
  forms after the first launch, recruiting idle units as soon as it is selected.
- In USA mirrors, the enemy's `USA Sat Scan` drops a SpySatellitePing (INERT, 13 s)
  on the base. `isLocationSafe` does not skip it, so a follow-up can wait out the
  ping's life.

`findDozer` skips the bridge/structure repair dozer.

`skirmish::player_defeats_the_usa_ai` supplies active-opponent local integration
evidence: player-controlled Crusaders destroy the AI's Command Center, power and
replacement construction while its Rangers fight back and destroy a tank. After
losing its dozer, the AI runs `SELL_EVERYTHING`; removal of its last structure
defeats it and makes player 1 the winner. This early base
assault complements the later recovery coverage below.

The Hard AI-against-AI matches supply local integration evidence under sustained
opposition: the GLA, the China Tank General and the GLA Stealth General against the
Hard USA AI (`skirmish::hard_*_plays_the_hard_usa_ai`) play 48,000 frames on
Tournament Desert; `skirmish::map_match_backlogs` plays every faction and general at
Medium across the stock maps, and the `*_ai_landmarks` tests time each general's
opening. Each match rejects every unsupported
boundary, and each side's score passes 10,000, so both AIs built and fought. Who wins
moves with any change to combat, so no outcome is pinned.
`usa_ai_replaces_supply_and_production` sells the AI's supply center, barracks and
war factory through player commands, then finds a completed replacement of each.
`processBaseBuilding` detects the missing objects and applies its rebuild delay;
temporarily missing prerequisites reject construction normally and can be retried.

TEAM_HAS_UNITS (`ScriptConditions::evaluateHasUnits`, `Team::hasAnyUnits`) tests the
calling/condition team when its name matches; otherwise it tests every instance of
the named prototype. Missing teams are false; dead/destroyed members, structures,
projectiles and mines do not count. Evidence: the whole-skirmish test and the
synthetic `team_has_units_distinguishes_calling_team_and_prototype_instances` test.

## Attack priorities and reached conditions

SET_ATTACK_PRIORITY_THING fills ScriptEngine's named `AttackPriorityInfo` sets (default
priority 1, up to 255 sets; a single unloaded template name is a no-op).
TEAM_APPLY_ATTACK_PRIORITY_SET gives a named set to the prototype and its AI members;
new objects and setTeam take the prototype's set only when it names one, so produced
units keep the default team's 'USA Tank Priority'. findClosestEnemy then uses the
priority loop ([TARGETING](ATTACK.md#targeting)). Map object names fill m_namedObjects:
UNIT_HEALTH (rounded percentage of InitialHealth), NAMED_NOT_DESTROYED and
NAMED_DESTROYED read them. Destroyed names remain known after removal; a name that
never existed does not satisfy NAMED_DESTROYED. NAMED_DAMAGE applies sourceless
UNRESISTABLE damage, NAMED_KILL follows Object::kill and NAMED_DELETE queues direct
destruction. Source-derived synthetic
`scripts::named_damage_kill_delete_distinguish_destroyed_and_never_existing_names`
checks these actions and restore after death;
`<This Object>` is never set because build-list and object sequential scripts are not
ported. PLAYER_LOST_OBJECT_TYPE caches each (player, type) living count;
SUPPLY_SOURCE_SAFE holds its AI isSupplySourceSafe answer for two seconds;
SKIRMISH_VALUE_IN_AREA sums BuildCost and
PLAYER_HAS_COMPARISON_UNIT_TYPE_IN_TRIGGER_AREA counts members inside the area.
PLAYER_HAS_COMPARISON_UNIT_KIND_IN_TRIGGER_AREA counts the player's living, not inert
team members of the KindOf inside it; it stores the frame as custom data, not the
custom frame, so it recounts on every evaluation.
SKIRMISH_PLAYER_HAS_UNITS_IN_AREA checks for a living member of the player's teams
inside the area, excluding INERT and PROJECTILE objects, with the same count cache.
These area conditions, BUILT_BY_PLAYER and PLAYER_HAS_OBJECT_COMPARISON keep their answer in the
condition until `notifyOfObjectCreationOrDestruction` stamps a different frame (object
creation and destruction other than projectiles and inert objects, a produced unit, a
finished structure, entering AI_DEAD); the unit-type count only recounts for a newer
frame, and both area counts also recount when one of the player's teams entered or left
a trigger area since its last `Team::updateState`. Ownership changes are not notified,
so a captured object keeps counting for its old owner until the next stamp
(`team_scripts::tests::object_count_conditions_cache_until_the_count_changes`). TEAM_ENTER_NAMED (groupEnter) and TEAM_EXIT_ALL
(groupEvacuate; an airborne aircraft moves to the ground below it on its highest
layer and evacuates there, as `aiMoveToAndEvacuate`) let the stock garrison teams occupy
the named neutral buildings. In the playable skirmish the safe supply
center starts the base expansion (airfield, power, strategy center) and three teams
garrison the bunker, industrial building and hangar. A synthetic test covers the
lost-object cache. SKIRMISH_TECH_BUILDING_WITHIN_DISTANCE keeps its first answer
(a non-allied KINDOF_TECH_BUILDING within the area's radius plus the distance, 2D from
its center); in the stock opening it finds an oil derrick and the AI trains a capture team
whose hunt uses the Ranger capture command button. SKIRMISH_UNOWNED_FACTION_UNIT_EXISTS counts
the neutral player's DISABLED_UNMANNED objects: vehicles whose pilot was sniped
([ATTACK](ATTACK.md#damage-estimates-and-special-damage)) or killed by a neutron blast.

## Command buttons

`ScriptActions::doTeamUseCommandButtonAbility` looks the button up among the stock
`CommandButton` definitions (`ControlBar::findCommandButton`; an unknown name or team
does nothing) and every team member runs `Object::doCommandButton` from the script:
`OBJECT_UPGRADE`/`PLAYER_UPGRADE` queue the button's upgrade at the member
([UPGRADES](UPGRADES.md)), `UNIT_BUILD`/`DOZER_CONSTRUCT` queue its object and `SELL`
sells the member, `HACK_INTERNET` starts the hack, and `SPECIAL_POWER` runs
`Object::doSpecialPower` forced by the script: canUseSpecialPower's science check and
readiness are skipped, a paused module still ignores it, the button's OPTION_ONE..THREE
reach BattlePlanUpdate and members without the power do nothing. A member disabled by
low power ignores the button. `STOP` idles the member's AI and `SWITCH_WEAPON` locks
the button's slot permanently. A `FIRE_WEAPON` without a target dereferences a missing
position in the original, so it records a boundary note. At an object
(`doCommandButtonAtObject`), `COMBATDROP` combat-drops onto the object at its
position. `STOP` idles. `FIRE_WEAPON` needs an object-target button whose relationship
options accept the object; it locks the slot temporarily and attacks the object (its
position with ATTACK_OBJECTS_POSITION) with MaxShotsToFire. The hijack, car bomb and
sabotage buttons enter the object. At a position (`doCommandButtonAtPosition`, the
waypoint actions) `SPECIAL_POWER` runs at the spot, `ATTACK_MOVE` attack-moves there
with MaxShotsToFire, `STOP` idles, `DOZER_CONSTRUCT` builds the button's object there
(`buildObjectNow`; the scenario loads the objects of every button the scripts press)
and a `NEED_TARGET_POS` `FIRE_WEAPON` locks its slot temporarily and attacks the
position. Every other kind, such as EXECUTE_RAILED_TRANSPORT, does nothing, as in the
original. In the playable skirmish the default team presses Hold the Line at
frame 21773; an installed test runs the script on a Strategy Center.
TEAM_HUNT_WITH_COMMAND_BUTTON (`doTeamHuntWithCommandButton`) takes object-target
special powers, weapon and enter buttons. Each member with an AI whose current
`CommandSet` holds the button and that has a `CommandButtonHuntUpdate` idles (from the
AI), updates once and wakes every ScanRate (30 frames). Any later script or player
command ends the hunt. While idle and its ability is not running, the member scans
within ScanRange (9999) near to far for enemies (a building capture also takes neutral
buildings, never its own or allies'), skips undetected stealth, already disabled
vehicles for the vehicle hack and targets the ability refuses, weighs them like
findClosestEnemy (attack info priority, else ScanRange less the distance, less the
distance over AttackPriorityDistanceModifier, at least 1) and uses the button at the
best one through the player's readiness path; a disabled member does nothing. The
original's check for own mines near charge targets never runs (it sits under the
capture branch). A weapon hunt hunts (aiHunt) while idle with the button's weapon slot
temporarily locked. An enter hunt (the Hijacker, car bombs, saboteurs) orders an AI
enter into the closest live enemy in ScanRange with the same map status, not
undetected stealth, that its own crate-collide module would take (a hijacker: enemy
vehicles but not aircraft or drones; a car bomb also takes neutral targets). Installed
tests have a scripted Burton charge the nearer and then the farther plant, a Hijacker
steal the nearer Humvee and Jarmen Kell snipe a Humvee's driver.
TEAM_ALL_USE_COMMANDBUTTON_ON_NEAREST_OBJECTTYPE
(`doTeamUseCommandButtonOnNearestObjectType`) finds, for the team's group center, the
closest object of the named type or list (any distance, `isOffMap` excluded) among the
enemies and neutrals of the player, or the player's own objects for an ally-only button,
that the button is valid on (`isValidToUseOn`, and for special powers
`canDoSpecialPowerAtLocation`: shroud for damaging powers and paradrops, water for the
rest). Every member whose command set holds the button then uses it at that object
from the script; a button kind other than a special power at an object records a
boundary note. Installed tests have a script disguise a Bomb Truck as the nearest
listed vehicle and fire Frenzy at the nearest Battlemaster.
WAREHOUSE_SET_VALUE (`doSetWarehouseValue`) sets the named supply warehouse to
ceil(cash / BaseValuePerSupplyBox) boxes. In the playable skirmish the power
plant team presses Control Rods at tick 1023. The player command bar reuses the same
`do_command_button` dispatch when it is ported.

## Special power readiness

SKIRMISH_SPECIAL_POWER_READY (`evaluateSkirmishSpecialPowerIsReady`) scans the player's
objects that are neither under construction nor disabled for a special power module of
the power that `SpecialPowerStore::canUseSpecialPower` allows; it is true when one is
ready, otherwise the parameter keeps the next frame worth checking (at most ten seconds
on; an unknown power is never true). Module timers follow `SpecialPowerModule`: a
pre-built object starts its recharge (`ReloadTime`) at creation, a construction site
does not, `SpecialPowerCreate` restarts it on build complete, `StartsPaused` pauses it,
and `SharedSyncedTimer` powers use the player's ready frame, which starts ready on first
query. Powers with a `RequiredScience` need that science
([promotions](UPGRADES.md#generals-promotions)); firing OCL powers lives in
[AIRCRAFT](AIRCRAFT.md#payload-delivery), other module kinds are a boundary note. A
paused countdown (disabled, StartsPaused or scripted) shows the percent it had when the
first pause began (`m_pausedPercent`; a power ready when paused shows 0.99999 and is not
ready), and resuming credits the paused frames
(`objects::special_power::tests::a_paused_countdown_holds_its_percent`).

## Victory conditions

In a multiplayer (skirmish) game, `GameLogic::update` ends each frame with
`VictoryConditions::update`. With the rule `VICTORY_NOBUILDINGS` (set at game start) a
player is defeated once it has no live structure that counts for victory
(`STRUCTURE` + `MP_COUNT_FOR_VICTORY`, not effectively dead, not pending destruction).
The frame it happens `Player::killPlayer` empties the player's containers
(`Team::evacuateTeam`, removeAllContained without scattering), kills every remaining
object, empties the player's money, returns its tech buildings to the neutral player,
and stops its object-creation lists from spawning useful objects (`RequiresLivePlayer`).
It marks the player dead first, so any object later made for it joins the neutral
player (`Object::setTeam`), and the GLA structures it kills leave no rebuild holes
(`RebuildHoleExposeDie` requires `isPlayerActive`); a hole would count for victory.
A garrisoned civilian building returns to its owner as it empties, so it survives
while its occupants die outside. After the first frames the defeated player sees the
whole map for good (`revealMapForPlayerPermanently`), and the local player's defeat
forces the radar on (`Radar::forceOn`, also for an observer).
`combat::defeated_player_returns_tech_buildings_to_neutral` checks the intact
derrick's ownership after defeat and
`combat::defeat_empties_containers_and_reveals_the_map` the bunker, the riders and the
reveal. When all surviving players are mutually allied
with the first survivor, the game is effectively over. `areAllies` requires ALLIES
in both directions; every surviving player wins. Losing one's own last building
still defeats a player whose ally has buildings.
Evidence is source-derived logic plus the stock-data `combat::crusader_victory` test; no
stock executable was used. In it a Crusader destroys the enemy's only power plant (tick
1370); at the end of that frame the enemy is defeated and its Humvee is killed.

### Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Cadence | `GameLogic::update` (after `processDestroyList`), `VictoryConditions::update` | `World::update_victory` |
| Rule | `hasSinglePlayerBeenDefeated`, `Player::hasAnyBuildings(KindOfMaskType)`, `Team::hasAnyBuildings` | `single_player_defeated` |
| Defeat | `Player::killPlayer`, `Team::killTeam` (`Object::kill`), money withdrawal | `kill_player` |
| Winner | `areAllies`, `m_singleAllianceRemaining`, `m_endFrame` | `VictoryReport` |

Every skirmish lobby enables the rules (`GameLogic::startNewGame` always sets
VICTORY_NOBUILDINGS); other scenarios opt in with `"victory": true`. The players are
the owners of the scenario's objects (and of its construction setup), including lobby
start objects. `skirmish::player_defeats_the_usa_ai` relies on the lobby alone.

MultiplayerScripts.scb ends the game through script conditions and actions.
MULTIPLAYER_ALLIED_VICTORY, MULTIPLAYER_ALLIED_DEFEAT and MULTIPLAYER_PLAYER_DEFEAT
read `isLocalAlliedVictory`, `isLocalAlliedDefeat` and `isLocalDefeat` (no local player
means an observer, which sees the allied defeat once one alliance remains). VICTORY
and DEFEAT (`doVictory`, `doDefeat`) close the open window, open Victorious.wnd or
Defeat.wnd (ObserverQuit.wnd after a local defeat or for an observer), disable input
and start the end-game timer; LOCALDEFEAT opens LocalDefeat.wnd and the close-window
timer. Both run `FRAMES_TO_SHOW_WIN_LOSE_MESSAGE` (120) frames in
`ScriptEngine::update`, which runs no script while the game ends; the end timer then
sends MSG_CLEAR_GAME_DATA (`Ending::game_over`). SPEECH_PLAY queues its dialog event
for the client, and ENABLE_OBJECT_SOUND/DISABLE_OBJECT_SOUND toggle the named object's
ambient sound ([GAME](GAME.md#audio)). `skirmish::player_defeats_the_usa_ai` checks the game ends.

`cachePlayerPtrs` leaves observers (FactionObserver players, which a LAN lobby's
observer slots play) out of the participants, so a local observer has no local player
here. Not reached in a skirmish: the `hasAnyUnits`/`NOUNITS` rules (`startNewGame`
replaces the default rules with VICTORY_NOBUILDINGS). Objects die in the order
killPlayer walks the teams: the player's prototypes, each one's instances newest
first, each team's members newest first. `Team::evacuateTeam` first empties every
container; a GLA tunnel network's shared list empties at its first tunnel in that
order (the newest), where each rider then dies
(`transport::defeated_players_tunnel_riders_die_outside`).

## AI suites

`rgenerals_scenario::suite::Suite` plays stock skirmish AIs headlessly over seeds and seat
orders: each seat is an AI player with its PlayerTemplate, lobby difficulty and team;
`rotate_starts` plays each seed once per rotation of the start positions. A game ends
on the frame one alliance remains (`VictoryReport::end_frame`) or at the frame limit.
Its `GameResult` gives the winning seats, the frame, the final logic CRC and each
seat's score, and the `Report` tallies each seat's wins and the undecided games. It is
a library call for tests and tools, not a host mode (D30). Evidence:
`suite::tests::rotations_give_every_seat_every_start` (synthetic) and
`skirmish::an_ai_suite_repeats_over_seeds_and_seat_swaps`, in which Hard USA against
Hard China runs two seeds in both seat orders twice to the same report, every game
differing.

## Faction script calls

`TEAM_STOP`, `TEAM_STOP_AND_DISBAND`, `TEAM_MERGE_INTO_TEAM`, `TEAM_GARRISON_NEAREST_BUILDING`,
`TEAM_MOVE_TOWARDS_NEAREST_OBJECT_TYPE`, `SET_RANDOM_MSEC_TIMER`, `PLAYER_SELL_EVERYTHING`,
`TEAM_DESTROYED`, `PLAYER_ACQUIRED_SCIENCE` and the triggered/completed special power conditions run
as the original does; a power note is taken once read. A power triggers when its module
recharges and completes only through `SpecialPowerCompletionDie`: the dying object's owner
completes it when `DeliverPayloadNugget` made the object the first formation's transport,
or the first item of a payload type in it. `TEAM_HUNT_WITH_COMMAND_BUTTON` hunts without
the button. `MUSIC_SET_TRACK` records the track, its frame and the fade flags for the client
(`ScriptEngine` music state; the game client streams it). `MUSIC_TRACK_HAS_COMPLETED` is true
once the track has played its file length the given number of times: the scenario
loader reads each named track's MP3 length from its header (Xing/VBRI frame count, else
the CBR byte count), so the condition never waits on the audio device. `<Local Player>`
is the human player, so PlyrCivilian's skirmish playlist and music events run for them.

The stock maps' other script calls:
- **PLAY_SOUND_EFFECT** queues a logical sound for the local player, and
  **PLAY_SOUND_EFFECT_AT** the same at a waypoint.
- **HAS_FINISHED_SPEECH and HAS_FINISHED_AUDIO** follow `isSpeechComplete` /
  `isAudioComplete`. The first test starts the event's play length in whole frames.
  The frame it ends, the test is true once and forgets the event. The scenario loader
  reads each waited event's length: a dialog event's Filename under the
  StreamingFolder, else a sound event's first Sounds file, as WAVE (the `fact` count,
  PCM bytes or IMA ADPCM blocks) or MP3. An undefined event has no length and
  completes at once, as in the original. A sound's Attack and Decay files are not
  added. Local integration: `installed_finished_speech_events_have_lengths`.
- **OBJECT_CREATE_RADAR_EVENT, TEAM_CREATE_RADAR_EVENT and RADAR_CREATE_EVENT** queue
  `Radar::createEvent` at the unit, the team's first member or the coordinate.
  **SCREEN_SHAKE** shakes the view at its own position with the CameraShakeType's
  intensity. **NAMED_FLASH, TEAM_FLASH and their _WHITE forms** give each drawable
  `30 * seconds / 15` flashes of white or its indicator color, one `colorFlash`
  every 15 frames on the tint envelope. **NAMED_CUSTOM_COLOR** sets the object's
  indicator color, which the radar and the flashes use. A model whose draw module
  sets OkToChangeModelColor wears it too (`replaceIndicatorColor`); the scripts'
  custom colors join the recolored house texture layers at load.
- **DISABLE_INPUT and ENABLE_INPUT** set the same input flag as the game's end:
  mouse commands and keys other than Escape are ignored. As `doDisableInput` does,
  the game client then deselects the local player's units, leaves attack-move and
  waypoint modes, stops scrolling and rotating, and hides the cursor until
  ENABLE_INPUT (its own menus and the shell show it).
- **COMMANDBAR_REMOVE_BUTTON_OBJECTTYPE and COMMANDBAR_ADD_BUTTON_OBJECTTYPE_SLOT** set
  `GameLogic::setControlBarOverride` for the template's command set: the button's
  first slot is emptied, or a button is placed in slot 1-18. Every reader of the
  set sees the result, including the control bar and the scripts' command buttons.
- **NAMED_DISCOVERED and TEAM_DISCOVERED** are true when a unit is not held, is not
  stealthed unless detected or disguised, and has at least one footprint cell clear
  to the player.
  Evidence: `command_bar_overrides_colors_flashes_speech_and_discovery`.
- **UNIT_EXECUTE_SEQUENTIAL_SCRIPT(_LOOPING) and UNIT_STOP_SEQUENTIAL_SCRIPT** run a
  sequence on a named unit as teams' do, without idling the unit first. A step waits
  for the unit's AI to be idle; a unit without an AI never advances, and a destroyed
  unit's current script is dropped.
- **SET_ATTACK_PRIORITY_KIND_OF** sets the priority for every template of the KindOf
  in the named set, and **NAMED_APPLY_ATTACK_PRIORITY_SET** gives the set to a unit
  with an AI. **TECHTREE_MODIFY_BUILDABILITY_OBJECT** overrides a template's
  Buildable status (Yes, Ignore_Prerequisites, No, Only_By_AI) for every build check.
- **TEAM_ATTACK_TEAM and NAMED_ATTACK_TEAM** put each AI in AI_ATTACK_SQUAD against
  the victim team's members (`AIAttackSquadState`). `chooseVictim` picks a random
  live member on Easy, the closest on Normal and the first live one on Hard (a
  player's command counts as Hard); **CHOOSE_VICTIM_ALWAYS_USES_NORMAL** makes it
  use Normal.
  **NAMED_TRANSFER_OWNERSHIP_PLAYER** moves the unit to the player's default team
  and refreshes its upgrade modules. **NAMED_ENTER_NAMED** orders the unit, on its
  normal locomotor set, into the named container.
  **NAMED_SET_STEALTH_ENABLED and TEAM_SET_STEALTH_ENABLED** set
  OBJECT_STATUS_SCRIPT_UNSTEALTHED, which stops stealth.
- **SKIRMISH_PLAYER_HAS_BEEN_ATTACKED_BY_PLAYER** reads each player's attacked-by
  record, set when damage is recorded. **BUILDING_ENTERED_BY_PLAYER** reads the
  container's last rider player. OpenContain clears that mask on its next update, so
  only one script pass sees it. **ENEMY_SIGHTED and TYPE_SIGHTED** search the
  unit's VisionRange (times battle plan sight scalars) in 2-D for another live object
  of the player. The object must be visible: not stealthed unless detected or
  disguised, and on the same map status. It must also have the asked relationship or
  type. **TEAM_SOME_HAVE_OBJECT_STATUS, TEAM_ALL_HAS_OBJECT_STATUS and
  UNIT_HAS_OBJECT_STATUS** test IS_FIRING_WEAPON, IS_ATTACKING, IS_CARBOMB and
  DESTROYED. A script never sees DESTROYED, since the destroy list is processed first.
  **PLAYER_ALL_BUILDFACILITIES_DESTROYED** is true when none of the player's team
  members is a build facility. **PLAYER_DESTROYED_N_BUILDINGS_PLAYER** is always false,
  as in the original. Not ported: vision changes from crates, and statuses that no
  stock script tests.
  Evidence: `unit_sequences_sightings_statuses_ownership_and_stealth`.
- **UNIT_AFFECT_OBJECT_PANEL_FLAGS and TEAM_AFFECT_OBJECT_PANEL_FLAGS** set one of
  the object panel flags:
  - Enabled and Powered: the script disabled and underpowered states, with the power
    and spy vision edges when the object's disabledness changes.
  - Indestructible: only on an ActiveBody.
  - Unsellable, Selectable and Player Targetable.
  - AI Recruitable: only on a unit with an AI; team recruitment skips such units.
- **PLAYER_HUNT** sends every team member hunting except dozers, harvesters and
  IGNORES_SELECT_ALL units. The player's hunt states then never finish. When a unit
  finds no victim with its attack priority set, it searches again without the set.
  **PLAYER_KILL** runs `Player::killPlayer`: containers empty, the objects die
  (tech buildings turn neutral), OCLs stop spawning and the money is withdrawn.
- **NAMED_SET_ATTITUDE** sets the unit's AI attitude. **PLAYER_AFFECT_RECEIVING_EXPERIENCE**
  scales the player's later skill points by the modifier, rounded up.
  **PLAYER_HAS_N_OR_FEWER_BUILDINGS** counts the player's STRUCTURE team members, and
  the FACTION form counts only those that are also MP_COUNT_FOR_VICTORY.
- **TEAM_USE_COMMANDBUTTON_ABILITY_AT_WAYPOINT** presses the button for every group
  member at the waypoint.
- **NAMED_HIDE/SHOW_SPECIAL_POWER_DISPLAY** hide or show the unit's existing
  superweapon timers. **SET_FPS_LIMIT** sets the logic frame rate the client runs;
  0 restores the lobby's. **SOUND_ENABLE_ALL** clears every volume override.
  **SOUND_REMOVE_TYPE** stops the playing events of a name, and
  **SOUND_REMOVE_ALL_DISABLED** stops those at a volume of 0.
- The game client draws the whole terrain and culls models by their bounding spheres, so
  **OVERSIZE_TERRAIN** and **RESIZE_VIEW_GUARDBAND** have nothing to widen.
- **OBJECT_ALLOW_BONUSES** and **PLAYER_EXCLUDE_FROM_SCORE_SCREEN** keep their
  flags. A single-player game's solo difficulty bonuses and score screen side rows
  ([GAME](GAME.md#game-shell)) read them.
  Evidence: `panel_flags_building_counts_player_hunt_and_kill`.
- **NAMED_FACE_WAYPOINT, NAMED_ATTACK_AREA, NAMED_STOP and
  NAMED_GARRISON_SPECIFIC_BUILDING** put the unit on its normal locomotors and then
  order it to face, attack the area, idle or enter. A building that another player
  has entered refuses the garrison order. **EXIT_SPECIFIC_BUILDING** evacuates a
  structure that has an AI and empties the container of one that has none.
  **TEAM_WANDER_IN_PLACE** sets each member to its wander locomotors and orders it
  into AI_WANDER_IN_PLACE. **TEAM_USE_COMMANDBUTTON_ABILITY_ON_NAMED** presses the
  button for every group member at the named object.
- **TEAM_DELETE_LIVING** deletes only members that are not effectively dead.
  **TEAM_SET_STATE** names the team's state, and **TEAM_STATE_IS(_NOT)** tests it
  (false for a team that does not exist). **NAMED_DYING** is true while the unit
  exists but is effectively dead. **NAMED_TOTALLY_DEAD** is true once a name that
  existed has no object. **NAMED_CREATED** tests only that the unit exists, as the
  original does. **NAMED_SELECTED** looks in the local player's selection.
  **SKIRMISH_PLAYER_IS_OUTSIDE_AREA** negates the units-in-area test once the player
  and area exist, and shares its cache.
- **TEAM_SET_BOOBYTRAPPED** gives each member a new object of the template on the
  member's team. When the object has a StickyBombUpdate, it sticks to the member:
  - It lands on the ground at a random point of a box geometry's perimeter, rotated
    by the member's angle (the center for other shapes).
  - It booby-traps the member.
- **SCRIPTING_OVERRIDE_HULK_LIFETIME** sets the time in whole frames; a negative value
  turns it off. While it is set, a new HULK's LifetimeUpdate lasts exactly that
  long, and a dying HULK's slow death sinks at once and ends after a second, with
  no random draws.
- **NAMED_SET_TOPPLE_DIRECTION** keeps a normalized direction for the name. Trees
  and toppling structures fall that way; a structure's burst point keeps its
  original angle. **DISABLE/ENABLE_SCORING** turn the ScoreKeeper's built, lost,
  destroyed and captured counts off and on; money totals still count.
  **PLAYER_SELECT_SKILLSET** picks the one-based skill set an AI player spends its
  points on; a value out of range picks the first.
  Evidence: `named_orders_team_states_booby_traps_and_overrides` and
  `source_derived_slow_death_draw_order_and_mux_filters`.
- **NAMED_FACE_NAMED, TEAM_FACE_NAMED and TEAM_FACE_WAYPOINT** turn the unit, or
  each team member that has an AI, to the object or waypoint on normal locomotors.
  **NAMED_GUARD** guards where the unit stands. **TEAM_GUARD_OBJECT** sets each
  group member guarding the object. **NAMED_EXIT_BUILDING and
  TEAM_EXIT_ALL_BUILDINGS** order each unit out of whatever holds it, unless that
  container is subdued. **PLAYER_EXIT_ALL_BUILDINGS** evacuates every structure on
  the player's teams that has an AI.
- **UNIT_IDLE_FOR_FRAMECOUNT** idles the unit and sets its sequential script
  waiting. **TEAM_IDLE_FOR_FRAMECOUNT** shares TEAM_GUARD_FOR_FRAMECOUNT's idle.
  **SKIRMISH_WAIT_FOR_COMMANDBUTTON_AVAILABLE_PARTIAL** holds its step until any
  team member the button applies to has it ready.
- **NAMED_STOP/START_SPECIAL_POWER_COUNTDOWN** pause and resume the unit's module
  for the power (`pauseCountdown`): pauses nest, and only the last resume credits
  the paused time. **NAMED_FIRE_SPECIAL_POWER_AT_NAMED** fires the power at the
  object as the script's forced command. **PLAYER_PURCHASE_SCIENCE** tries to buy
  the science.
- **NAMED_USE_COMMANDBUTTON_ABILITY_USING_WAYPOINT_PATH** presses each matching
  CAN_USE_WAYPOINTS special power button from the path's waypoint closest to the
  unit. Other button kinds do nothing. Fired this way, the Particle Cannon's beam:
  - starts at that waypoint and drives at its fast speed toward a random link;
  - heads on to a random link of each waypoint it reaches.

  A SpecialAbilityUpdate power gets neither target nor position, so it runs as a
  no-target command (`m_noTargetCommand`).
- **ADD_TO_MSEC_TIMER and SUB_FROM_MSEC_TIMER** add or remove seconds, as frames
  rounded up. **SET_DEFAULT_ATTACK_PRIORITY** sets the set's default priority.
  **SET_BASE_CONSTRUCTION_SPEED** replaces AIData's TeamSeconds for the AI
  player's team timer.
- **TEAM_GUARD_SUPPLY_CENTER** (`AIPlayer::guardSupplyCenter`) has the team guard:
  - the AI player's supply gatherer that was damaged in the last ten frames, if
    the player was attacked then;
  - otherwise the supply center that holds the supplies.

  The guard point is moved toward the script player's skirmish enemy by 0.8 of the
  bounding circle.
  Evidence: `faces_guards_exits_timers_and_power_pauses` and
  `scripted_particle_beam_follows_its_waypoint_path`.
- **SHOW_MILITARY_CAPTION, DISPLAY_TEXT and INGAME_POPUP_MESSAGE** queue their
  InGameUI calls for the client ([GAME](GAME.md#stock-interface)).
  **DISPLAY_COUNTDOWN_TIMER, DISPLAY_COUNTER, their HIDE actions and
  ENABLE/DISABLE_COUNTDOWN_TIMER_DISPLAY** keep InGameUI's named timers in the
  engine state by counter name, so saves keep them, as the original's InGameUI xfer
  does.
- **DISPLAY_CINEMATIC_TEXT** shows the label in white at 90% of the display height,
  centered and wrapped 20 pixels inside it, over the letterbox for 30 drawn frames
  a second. Its font parse (`doDisplayCinematicText`) appends the string's rest
  after every other character of the name, so no real face matches and the
  default (sans) face is used at the size after the ':' (bold with "[Bold]").
- **MOVIE_PLAY_FULLSCREEN** plays the Video.ini movie over the whole display
  (`Display::playMovie`) and **MOVIE_PLAY_RADAR** in the radar's LeftHUD window
  instead of the radar (`InGameUI::playMovie`, `W3DLeftHUDDraw`), each to its last
  frame; HAS_FINISHED_VIDEO stays false, since the original removed the notice.
- **NAMED_SET_EMOTICON and TEAM_SET_EMOTICON** (`Drawable::setEmoticon`) clear the
  object's emoticon and set the named Anim2D for the seconds times 30 (negative:
  forever); it draws at its own size centered on the health box, standing on it,
  for dead objects too, under the icon UI's fade and DRAWICON rules.
- **OBJECT_FORCE_SELECT** takes the team's member of the template with the lowest
  ID; the client deselects everything, selects it (as a new selected group),
  plays the sound and, if asked, moves the camera there at once keeping its angle.
- **AUDIO_OVERRIDE_VOLUME_TYPE and the two restore actions** queue
  `setAudioEventVolumeOverride` calls. The game client sets the volume of matching
  playing events at once and of later ones as they are added. A restore removes
  the override, and an empty name clears them all.
- **CAMERA_FADE_ADD, SUBTRACT, SATURATE and MULTIPLY** keep the `ScriptEngine` fade
  (`setFade`, then `updateFades` each update). The game client blends a full-screen
  quad with it over the world. Under the HUD it also hides the drawables' icon UI.
- **SET_INFANTRY_LIGHTING_OVERRIDE and RESET_INFANTRY_LIGHTING_OVERRIDE** follow
  `ScriptActions::doSetInfantryLightingOverride`: set the real scale, or restore
  GameData's time-of-day scale with -1/reset. The game client applies it to infantry
  global diffuse ([MODELS](MODELS.md#usa-lighting-materials-and-textures)). The
  setting survives rgenerals save/resume; a fresh world starts without an override.
  The original process-wide GlobalData override chain can carry it between maps;
  that cross-map lifetime is not ported. Source-derived action decoding is covered
  by `scripts::tests::infantry_lighting_actions_set_and_reset_the_override`;
  `scripts::infantry_lighting_override_survives_save_and_resets` covers local
  script/save integration.
- **Scripted cameras** queue TheTacticalView calls after
  `ScriptActions` resolves their named waypoints or objects. Missing targets do
  nothing; SETUP_CAMERA resolves both waypoints before changing the view. Requests
  retain script order and logic tick in rgenerals saves; movement state stays in the
  client. The game client ports `W3DView::setupWaypointPath`,
  `moveAlongWaypointPath` and the scalar/rotation updates:

  - **MOVE_CAMERA_TO and MOVE_CAMERA_ALONG_WAYPOINT_PATH** use ParabolicEase and
    quadratic corner curves, advancing 33 ms per logic frame. Linked paths follow
    link zero, keep at most 25 points including the current position, and drop
    segments shorter than MAP_XY_FACTOR (10), pushing back a short terminal point.
    A malformed cycle of near points terminates instead of hanging. Ground blends
    from the current level to terrain at the endpoint by accumulated segment
    distance, keeping the map's camera offset fixed. Intermediate terrain heights
    do not change this blend. Script positions expand camera constraints.
    MOVE_CAMERA_TO ignores stutter, as the original sets shutter to 1; linked
    paths use whole 33 ms shutter frames. Reaching the exact duration can defer
    the endpoint write until the following update, as in the original.
  - **ZOOM_CAMERA, PITCH_CAMERA, ROTATE_CAMERA, CAMERA_LOOK_TOWARD_WAYPOINT and
    CAMERA_LOOK_TOWARD_OBJECT** use whole millisecond durations divided by 33,
    with at least one frame. Zoom and pitch advance before rotation or path
    movement and continue when movement is replaced. Waypoint rotations retain
    the reverse flag's longer arc and the raw completion angle. Object rotations
    ease repeatedly from the current angle, track through their hold period and
    keep the last position after the object disappears. FX pitch follows
    `buildCameraTransform`'s non-real-zoom branch; script zoom bypasses user limits.
  - **CAMERA_MOD_LOOK_TOWARD, CAMERA_MOD_FINAL_LOOK_TOWARD,
    CAMERA_MOD_FREEZE_ANGLE and CAMERA_MOD_SET_ROLLING_AVERAGE** change path angles.
    Final look-toward changes only the last two points; rolling average affects
    angles, not position or ground. Freeze-angle on an object rotation freezes its
    target position while interpolation continues.
  - **SETUP_CAMERA, RESET_CAMERA, CAMERA_MOD_SET_FINAL_ZOOM and
    CAMERA_MOD_SET_FINAL_PITCH** compose these movements. Final modifiers use the
    movement's remaining time, with ease ratios; final zoom is relative to
    MaxCameraHeight over terrain at the destination (or current rotation point).
    Reset restores angle zero, default zoom and FX pitch 1.
  - **CAMERA_FOLLOW_NAMED and CAMERA_TETHER_NAMED** lock an existing named object;
    missing names leave the current lock alone. Follow ramps its XY interpolation
    factor from 0.05 to 1 by 0.05 each update. Outside one partition cell, tether
    moves by `(1 - PartitionCellSize² / distance²) * 0.5`; inside it, by
    `0.01 * play`. Exactly on the threshold it holds position. Play is unclamped
    and does not change the radius. The snap flag writes the object's XY
    immediately. Both modes use object Z as ground level, retaining the fixed
    camera height offset and bypassing script bounds. Airborne follow turns a
    tenth of the shortest arc toward orientation minus PI/2 (immediately on snap),
    only with an active AIR locomotor above terrain or water; tether keeps heading.
    Both stop actions clear the same lock. Death alone keeps a lock; object removal
    releases it. Replacement retains smoothing, and a pending snap survives setters.
    An update without a lock resets smoothing. Locks cancel paths before object
    lookup and update before zoom, pitch and rotation, including on paused draws.
    Selection tracking's lookAt precedes locks and clears path/rotation movement.

  - **CAMERA_LETTERBOX_BEGIN and CAMERA_LETTERBOX_END** (`doLetterBoxMode`) first
    hide the control bar at once (`HideControlBar(TRUE)`, closing the purchase
    science screen) or slide it back in (`ShowControlBar(FALSE)`, even when already
    shown), then `enableLetterBox`: only a change restarts the fade and switches
    `m_zoomLimited` (off while letterboxed, so `setHeightAboveGround` stops
    clamping). `renderLetterBox` fades black bars of `(height - 9/16 width) / 2`
    pixels over 1000 ms of wall-clock time from the last change, restarting from
    either end; a fade-out draws only the top bar. The bars draw over the interface.
  - **CAMERA_BW_MODE_BEGIN and CAMERA_BW_MODE_END** (`doBlackWhiteMode`) set
    FT_VIEW_BW_FILTER with FM_VIEW_BW_BLACK_AND_WHITE and fade it in over the
    action's frames, or fade out an active one (END has no parameter, so 0 frames:
    off on the next drawn frame). `ScreenBWFilter::set` advances one client frame
    at a time from the value it holds, and the fade-out's last frame clears the
    filter. The view renders to a texture and `monochrome.pso` blends its
    luminance (0.3, 0.59, 0.11) over the view rectangle by the fade.
  - **CAMERA_MOTION_BLUR, CAMERA_MOTION_BLUR_JUMP and
    CAMERA_MOTION_BLUR_END_FOLLOW** take the same filter slot (ending a
    black-and-white view) with ScreenMotionBlurFilter. Its count steps 5 once a
    logic frame, from 0 up (zoom in) or 60 down (zoom out); a jump climbs to 60,
    looks at its waypoint (a missing one ends nothing) and climbs back down, and
    zoom-in alone ends at 60. Every step short of an end skips the next scene
    render, so the zoom runs over a frozen image; the image is zoomed about the
    display's center by `sqrt(1 - count / 60 * 0.9)` with up to 30 trailing copies
    (0.99 apart at alpha 0x15, or saturated 0.98 apart, additive, at 0x09 rising
    past 30 and by 60 at the peak). END_FOLLOW keeps the count and lowers it a frame
    until under 2; without a prior follow its pan has no direction, so the image
    draws unzoomed. Redraws inside a logic frame repeat its step.
  - **FREEZE_TIME, UNFREEZE_TIME and CAMERA_MOD_FREEZE_TIME** freeze time as
    `GameLogic::update` does: after the scripts run, a script freeze, or a camera
    freeze while the camera is still moving, returns before the command list and
    every object update, so the logic frame holds while timers and scripts keep
    running and player commands wait. The client keeps moving the camera, shakers
    and fades (it counts world steps, `World::steps`) but holds drawables, models
    and particles. The camera freeze clears when a path or rotation ends, not a
    zoom or pitch; set with nothing moving, it waits for the next such movement.
  - **CAMERA_MOVEMENT_FINISHED** (`isCameraMovementFinished`) is true once no
    path, rotation, zoom or pitch runs, and throughout a motion blur zoom. The
    simulation keeps these movements from the requests with the client's timing
    (`scripts::CameraMotion`): a path ends once its 33 ms steps pass its time
    (setup's at once), the frame tweens once their frame counts and a rotation's
    hold are reached, final modifiers take the remaining time, a lock cancels
    paths while its object exists, and a blur counts 12 frames (24 for a jump).
    Client-only interruptions (the player's lookAt, zoom or selection tracking, a
    rotation toward a point under the camera, a linked path of near points) and a
    path's segment walk ending a frame early are not seen.
  - **CAMERA_ADD_SHAKER_AT** adds a C3 shaker (CameraShakeSystemClass) at its
    waypoint (a missing one is skipped; the original dereferences null). Each
    client frame advances shakers 1/30 s, drops expired ones and sums, for a camera
    eye within the radius, pitch/yaw/roll sinusoids of 7.5/15/5 degrees per unit
    with random 12.5-15 turns a second slowing toward one, scaled by the degrees,
    `1 - distance / radius` and the time left, plus three half-intensity random
    jitters per axis; the original's clamp discards its result. The angles turn the
    camera after its look-at, so picking and culling follow them.

  Source-derived synthetic evidence: `script_camera::tests` (time multipliers,
  selection retargeting, default view and slave mode included),
  `camera::tests::slaved_camera_uses_the_bone_transform`, `cinematic::tests`
  (letterbox, black-and-white, motion blur, pan blur and shakers),
  `camera::tests::scripted_ground_pitch_and_bounds_use_the_native_transform` and
  `scripts::tests::camera_actions_preserve_native_time_units_and_named_targets`.
  Synthetic script/save integration:
  `scripts::camera_requests_resolve_targets_keep_order_and_survive_save`,
  `scripts::script_freeze_holds_the_logic_frame_until_unfrozen` and
  `scripts::camera_freeze_holds_time_during_a_scripted_move`.
  Local integration: `scripts::tests::installed_map_camera_actions_decode_with_explicit_boundaries`
  inventories both action branches of all installed map scripts, including groups;
  `installed_team_preparation::stock_shell_map_scripts_move_the_camera` executes
  shell-map requests headlessly. Batched client ticks preserve request order and
  time; object tracking samples the latest world position across that batch.
  Lock lifetime, tether thresholds, surface-dependent heading and paused update
  order have source-derived synthetic checks in `script_camera::tests`; the map
  inventory includes both lock modes and both stop actions.
  - **CAMERA_SET_DEFAULT** (`setDefaultView`) makes the maximum height above the
    ground MaxCameraHeight times its third parameter (at least MinCameraHeight);
    the pitch is never read and the angle is commented out. CAMERA_MOVE_HOME and
    CAMERA_SET_AUDIBLE_DISTANCE are empty in the original.
  - **SET_VISUAL_SPEED_MULTIPLIER** sets the view's time multiplier; above 1 the
    original runs the logic unlimited and draws one frame in that many, so the
    game client runs that many logic frames a drawn frame.
    **CAMERA_MOD_SET_FINAL_SPEED_MULTIPLIER** eases a rotation's multiplier from
    its start to the value, blends a path's points toward it by distance (each
    path step takes the blend at its place), or sets it with nothing moving.
  - **MOVE_CAMERA_TO_SELECTION** (`cameraModFinalMoveTo`) moves a path's later
    points by the offset from its end to the selected drawables' mean (not
    during a rotation; lengths and angles stay as set up).
  - **CAMERA_MOTION_BLUR_FOLLOW** (FM_VIEW_MB_PAN_ALPHA plus a pan factor, under
    1 meaning 30) sets the blur's copies each drawn logic frame from the view's
    screen scroll since the previous look-at (`calcDeltaScroll`): 200 times its
    length times the factor over 30, between half the factor and the factor,
    stretched about the top center; END_FOLLOW then blurs toward the last scroll.
  - **CAMERA_ENABLE_SLAVE_MODE** (`cameraEnableSlaveMode`) makes each view update
    take the named object's bone transform from its first sampled draw module as
    the camera transform, its translation the view position, until the object is
    gone or CAMERA_DISABLE_SLAVE_MODE; without the bone the built camera stays.
  The
  red/green and cross-fade view filters, drawing a camera-locked object
  unfiltered over the black-and-white view, the real-zoom projection branch,
  DisableCameraMovement and client camera save/resume (letterbox and filter
  included) or cross-map lifetime remain unported. The path's waypoint-arrival
  flag (`isCameraMovementAtWaypointAlongPath`) has no script condition.
- **TEAM_PANIC** is TEAM_WANDER with SET_PANIC and AI_PANIC
  ([MOVEMENT](MOVEMENT.md#civilian-repulsors)).
- **PLAYER_SET_RANKLEVELLIMIT** sets GameLogic's rank level limit (at least 1;
  1000 each game). Ranks and skill points stop at it.
- **NAMED_USE_COMMANDBUTTON_ABILITY_AT_WAYPOINT** presses each button of that name
  in the unit's command set at the waypoint. Special power buttons fire there,
  forced; other button kinds are boundary notes.
- **The client settings**: SOUND, SPEECH and MUSIC_SET_VOLUME set the script volumes
  that multiply the options' volumes. SOUND_DISABLE_TYPE and SOUND_ENABLE_TYPE set
  and restore an event's volume override of 0. EVA_SET_ENABLED_DISABLED switches
  EVA. DISABLE and ENABLE_SPECIAL_POWER_DISPLAY hide and show the superweapon
  timers. DISABLE and ENABLE_BORDER_SHROUD set the shroud outside the map to clear
  or shrouded. OPTIONS_SET_OCCLUSION_MODE and OPTIONS_SET_DRAWICON_UI_MODE switch the
  behind-building markers and the drawables' icons. OPTIONS_SET_PARTICLE_CAP_MODE is
  kept but has no effect, because the game client has no dynamic particle LOD.
- **TEAM_WANDER** gives each member with an AI SET_WANDER, then AI_WANDER from its
  closest waypoint on the path ([MOVEMENT](MOVEMENT.md#civilian-repulsors)). A
  member without one ends the action.
- **NAMED_SET_REPULSOR and TEAM_SET_REPULSOR** set the REPULSOR flag.
- **SET_CAVE_INDEX** does nothing on stock data, because no stock template has a
  CaveContain.
- **MAP_SWITCH_BORDER** makes another of the map's boundaries active
  (`TerrainLogic::setActiveBoundary`; out of range, zero-sized or the current one
  changes nothing). The partition grid is rebuilt over the new extent. The shroud
  keeps each player's state (`storeFoggedCells`/`restoreFoggedCells`): seen cells
  become permanently revealed, fogged cells stay fogged and new cells start
  shrouded. When the new grid is shorter, only the first player's cells are kept,
  as in the original. Every object then looks again, and the observer's map reveal
  is redone. The pathfinder keeps the largest boundary's cells. From its next
  queue frame, the new extent bounds human players' paths (processPathfindQueue's
  logical extent), so md_gla01's intro limo can drive the intro boundary. In the game client the radar terrain is rebuilt, the camera is limited to
  the new border, and the fog texture keeps the largest boundary's size.
- **NAMED_SET_UNMANNED_STATUS and TEAM_SET_UNMANNED_STATUS** make units
  DISABLED_UNMANNED, idle and deselected on the neutral player's team, as a
  neutron blast does. DELETE_ALL_UNMANNED destroys them. The script calls
  `doNamedSetUnmanned`, `doTeamSetUnmanned` and `deleteAllUnmanned`.
- **PLAYER_TRANSFER_OWNERSHIP_PLAYER** (`Player::transferAssetsFromThat`) moves
  every object of one player to another's default team, then all of its money.
  Beacons are skipped in the original; no offline object is one.
- **SET_TRAIN_HELD** holds a RailroadBehavior train at its station.
- **PLAYER_ADD_RANKLEVEL** changes the rank by its delta like PLAYER_SET_RANKLEVEL.
- **Stopping distance**: NAMED_SET_STOPPING_DISTANCE and SET_STOPPING_DISTANCE set
  the current locomotor's close-enough distance when it is at least 0.5. The team
  version stops at the first member without an AI or locomotor.
- **NAMED_SET_EVAC_LEFT_OR_RIGHT** makes a garrison's riders leave from a doorway
  pocket on that side and walk ten half-widths away.
- **Contained units**: UNIT_DESTROY_ALL_CONTAINED kills every rider.
  NAMED_GARRISON_NEAREST_BUILDING enters the nearest structure the unit may
  garrison. A hacker only enters an internet center, and nobody else does; a
  building another player entered this frame is skipped.
- **DAMAGE_MEMBERS_OF_TEAM** deals UNRESISTABLE damage to each living member, or
  kills them when the amount is negative.
- **NAMED_SET_BOOBYTRAPPED** is TEAM_SET_BOOBYTRAPPED for one unit.
- **TEAM_REMOVE_ALL_OVERRIDE_RELATIONS** clears both of the team's override maps.
- **UNIT_MOVE_TOWARDS_NEAREST_OBJECT_TYPE** sends the unit to the closest
  object of the types inside the area on its side of the map edge.
  TEAM_MOVE_TOWARDS_NEAREST_OBJECT_TYPE measures from the first (newest) member and
  gives each member its own aiMoveToObject, so they follow a moving target; it stops
  at the first member without an AI.
- **Water tables**: WATER_CHANGE_HEIGHT sets a water polygon's height at once
  (`TerrainLogic::setWaterHeight` with 999,999.9 damage).
  WATER_CHANGE_HEIGHT_OVER_TIME (`changeWaterHeightOverTime`) moves it a step per
  frame, at most 64 tables at once.
  - TerrainLogic::update runs the steps after the scripts and before the commands.
  - Heights are stored as integers, like the polygon's points.
  - A change reclassifies the pathfinder's ground cells and zones (`classifyMap`).
    Obstacles stay unpinched obstacles, and bridge-covered cells keep their kind.
  - Rising water deals WATER damage to objects it now covers within the polygon's
    bounding diagonal: on whole seconds, and always on the last step.
  - The game client moves the polygon's surface and redraws the shorelines.
  - Not ported: the water grid handle and river surfaces, which keep their
    load-time mesh. Cell occupancy also survives the reclassification instead of
    being released (`releaseInfo`).
- **Radar**: RADAR_DISABLE and RADAR_ENABLE hide and show the radar.
  REFRESH_RADAR redraws its terrain ([GAME](GAME.md)).
- **Audio**:
  - SOUND_PLAY_NAMED plays a logical sound on the unit.
  - SUSPEND_BACKGROUND_SOUNDS and RESUME_BACKGROUND_SOUNDS hold and resume the
    playing 2-D sounds (`pauseAudio`).
  - SOUND_AMBIENT_PAUSE and RESUME do nothing, as MilesAudioManager's
    `pauseAmbient` is empty. DEBUG_MESSAGE_BOX and DEBUG_STRING do nothing
    without the script debugger.
  - SHOW_WEATHER hides or shows the map's falling weather (`SnowManager::setVisible`,
    [GAME](GAME.md#weather)).
- **CAMEO_FLASH** gives the command button half-second flashes, made even. Every
  tenth client frame a shown button steps its count and toggles the Cameo_push
  overlay (`ControlBar::update`).
- **RESUME_SUPPLY_TRUCKING** makes human players' idle supply trucks want to
  gather again (`setForceWantingState`).
- **PLAYER_REPAIR_NAMED_STRUCTURE** (`AIPlayer::repairStructure`) queues a
  damaged structure with a body, once and at most two, for the AI player.
  - Once a second `updateBridgeRepair` drops deleted entries. It sends a found
    dozer to repair (`findDozer`), or trains one (`queueDozer`); a trained dozer
    then goes to the repair instead of base building (`onUnitProduced`).
  - When the dozer has no task left and the structure is pristine, the entry
    leaves. After the last one the dozer moves to the base center.
  - Only players with AI state run it: skirmish players here, because mission
    computer players have no AIPlayer yet.
- **BRIDGE_BROKEN and BRIDGE_REPAIRED** are true in a frame whose bridge damage
  states changed, when that bridge just became rubble or left it.
  TerrainLogic::update clears the frame's flag.
- **Container and power conditions**:
  - UNIT_EMPTIED is true when the previous frame's check saw riders and none
    remain. The original keeps this record in one list.
  - NAMED_HAS_FREE_CONTAINER_SLOTS compares the rider count with the maximum.
  - PLAYER_EXCESS_POWER_COMPARE_VALUE compares production minus consumption.
  - SKIRMISH_PLAYER_HAS_COMPARISON_GARRISONED counts the player's occupied
    garrisonable objects.

The mouse tooltip is not drawn during a fade (`Mouse::drawTooltip`). Evidence:
- source-derived `scripts::camera_fade_rises_holds_and_falls`
- source-derived `script_camera::tests` (game client)
- source-derived `shroud::tests::border_switch_carries_fog_and_sight_over` and
  `team_scripts::tests::map_border_switch_rebuilds_partition_and_shroud`
- source-derived `team_scripts::tests::unmanned_units_emptied_transports_and_override_relations`
- source-derived `team_scripts::tests::water_tables_rise_reclassify_and_drown`
- source-derived `team_scripts::tests::bridge_conditions_see_only_this_frames_changes`
- source-derived `economy::tests::repair_queue_takes_damaged_structures_and_the_next_dozer`
- source-derived `scene::tests::cameo_flash_steps_shown_buttons_every_tenth_frame` (game client)
- local integration `movement::team_wanders_along_a_waypoint_path`
