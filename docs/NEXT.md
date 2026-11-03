# Next task: unified skirmish world

Parts 1 to 3 are done: every terrain scenario runs every ported system
([OBJECTS](OBJECTS.md#one-world)), `scenarios/skirmish-start.json` places each player's
PlayerTemplate start ([OBJECTS](OBJECTS.md#skirmish-start)), and every ported module is
a factory-built variant counted by `rsage sim factory`. Still open: no opponent plays
from a skirmish start. Milestone 6 step 1
([PLAN](PLAN.md#milestone-6-sequence-d32)).
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

A Tournament Desert skirmish start: each player gets its `PlayerTemplate` starting
building, starting units and money as `placeNetworkBuildingsForPlayer` places them, and
the scripted opponent plays for 10 minutes with every ported system active for every
object it applies to. Deliver it as a stock-data scenario with expectations.

## Active contract

- Part 4: the scripted opponent ([CONTROLLER](CONTROLLER.md)) plays 10 minutes from
  `skirmish-start.json`'s player 2 start, with every ported system active.
- Earlier scenarios keep their outcomes or are re-baselined with the reason recorded;
  unported modules stay explicit stubs.
- Evidence: the skirmish scenario with replay determinism and CLI/viewer agreement.

## First reads

- `crates/rsage-scenario/src/controller.rs`, [CONTROLLER](CONTROLLER.md) and the
  skirmish start in `crates/rsage-sim/src/objects/start.rs`.

## Acceptance

- Replay determinism and the stock-data skirmish scenario; CLI/viewer agreement;
  record the changed visual outcome and demo command in UAT and the commit.

## Parked

- Runway jet sorties (attack passes, return to base, landing, reload, dead-airfield
  states): open items in [AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight).
