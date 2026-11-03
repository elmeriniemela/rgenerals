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

- Refine at task start: trace the skirmish script load and the first frames of the USA
  AI player in the original source and record the lifecycle trace (WORKFLOW).
- Player/Team state the scripts read; unported conditions and actions are explicit
  boundaries, never silently true or false.
- Evidence: the stock-data scenario with replay determinism and CLI/viewer agreement.

## First reads

- `ScriptEngine.cpp`, `Player.cpp`, `Team.cpp`, `AIPlayer.cpp` and
  `AISkirmishPlayer.cpp` in the original source; [VICTORY](VICTORY.md) for the ported
  player/team subset.

## Acceptance

- Replay determinism and the stock-data scenario; CLI/viewer agreement; record any
  changed visual outcome and demo command in UAT and the commit.

## Parked

- Runway jet sorties (attack passes, return to base, landing, reload, dead-airfield
  states): open items in [AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight).
