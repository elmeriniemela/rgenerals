# Next task: Player/Team and ScriptEngine core

Milestone 6 step 1 is done: `scenarios/skirmish-start.json` starts both players from
their PlayerTemplates ([OBJECTS](OBJECTS.md#skirmish-start)), every ported module is a
factory-built variant ([OBJECTS](OBJECTS.md#object-factory)), and the scripted opponent
builds a base and plays ten minutes ([CONTROLLER](CONTROLLER.md)). Next is milestone 6
step 2 ([PLAN](PLAN.md#milestone-6-sequence-d32)), the start of the stock-AI chain.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

Load the stock skirmish scripts and run the condition/action subset that the USA
`AISkirmishPlayer` start uses (build list, first structures), on Player/Team objects,
with explicit boundaries for everything else. Deliver it as a stock-data scenario with
expectations from a skirmish start.

## Active contract

- Part 1 is done: `SkirmishScripts.scb` decodes through the original readers and
  `rsage assets scripts` reports the condition/action types each list uses
  ([SCRIPTS](SCRIPTS.md)).
- Part 2 is done: skirmish players and teams come from the map sides, the lobby slots
  and the script file's teams, and every object is in a team
  ([SCRIPTS](SCRIPTS.md#players-and-teams)).
- Part 3: the ScriptEngine frame loop with counters, flags and timers and the USA
  opening's conditions/actions; then the AI player's build list. Unported conditions and
  actions are explicit boundaries, never silently true or false.
- Evidence: stock-data scenarios with replay determinism and CLI/viewer agreement.

## First reads

- `Player.cpp`, `PlayerList.cpp`, `Team.cpp` and `SidesList.cpp` (`prepareForMP_or_Skirmish`)
  in the original source; [SCRIPTS](SCRIPTS.md) and [VICTORY](VICTORY.md) for the
  ported player/team subset.

## Acceptance

- Replay determinism and the stock-data scenario; CLI/viewer agreement; record any
  changed visual outcome and demo command in UAT and the commit.

## Parked

- Runway jet sorties (attack passes, return to base, landing, reload, dead-airfield
  states): open items in [AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight).
