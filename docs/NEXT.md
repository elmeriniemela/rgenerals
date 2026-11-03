# Next task: skirmish AI team building

Milestone 6 step 1 is done: `scenarios/skirmish-start.json` starts both players from
their PlayerTemplates ([OBJECTS](OBJECTS.md#skirmish-start)) and every ported module is
a factory-built variant ([OBJECTS](OBJECTS.md#object-factory)). Milestone 6 step 2
([PLAN](PLAN.md#milestone-6-sequence-d32)), the stock-AI chain, is under way: the stock
USA scripts now build the AI's base. [STATUS](STATUS.md) indexes capabilities,
[PARITY](PARITY.md) owns coverage and [UAT](UAT.md) owns pending visual review.

## Outcome

The stock USA skirmish AI trains what its scripts and base building ask for (its supply
Chinook, a replacement dozer, its first teams) through the original team build queue,
with explicit boundaries for everything else, shown in `scenarios/skirmish-start.json`.

## Active contract

- Part 1 is done: `SkirmishScripts.scb` decodes through the original readers and
  `rsage assets scripts` reports the condition/action types each list uses
  ([SCRIPTS](SCRIPTS.md)).
- Part 2 is done: skirmish players and teams come from the map sides, the lobby slots
  and the script file's teams, and every object is in a team
  ([SCRIPTS](SCRIPTS.md#players-and-teams)).
- Part 3 is done: the stock USA scripts run on the ScriptEngine subset and build the
  AI's base from its SkirmishBuildList in `scenarios/skirmish-start.json`
  ([SCRIPTS](SCRIPTS.md#engine)).
- Viewer WIP is complete: strict preparation errors and static supply piles;
  [VIEWER](VIEWER.md) owns scope and [UAT](UAT.md) the review queue.
- Part 4 (next): AI team building, so the AI trains its supply Chinook, replacement
  dozers and the scripts' teams: BUILD_TEAM, TeamPrototype production data from the
  `.scb` teams, the team build queue (`queueDozer`, `queueSupplyTruck`,
  `checkQueuedTeams`/`checkReadyTeams`) and team activation.
- First unresolved question: which `.scb` team dict fields (production priority,
  units, conditions) the USA opening teams use.
- Evidence: stock-data scenario expectations run with `rsage sim run` (D34).

## First reads

- `AIPlayer.cpp` (`queueDozer`, `checkQueuedTeams`, `buildSpecificAITeam`, `startTraining`),
  `Team.cpp` and `ScriptActions.cpp` `doBuildTeam`; [SCRIPTS](SCRIPTS.md) for the ported
  engine and base building.

## Acceptance

- The stock-data scenario's expectations pass under `rsage sim run`; record any
  changed visual outcome and demo command in UAT and the commit.

## Parked

- Runway jet sorties (attack passes, return to base, landing, reload, dead-airfield
  states): open items in [AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight).
