# Next task: unified skirmish world

Part 1 is done: scenarios carry no system switches and every terrain scenario runs
every ported system ([OBJECTS](OBJECTS.md#one-world)). Still open: several ported
modules are dispatched by matching stub names, so `rsage sim factory` reports them as
stubs, and there is no skirmish start. Milestone 6 step 1
([PLAN](PLAN.md#milestone-6-sequence-d32)).
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

A Tournament Desert skirmish start: each player gets its `PlayerTemplate` starting
building, starting units and money as `placeNetworkBuildingsForPlayer` places them, and
the scripted opponent plays for 10 minutes with every ported system active for every
object it applies to. Deliver it as a stock-data scenario with expectations.

## Active contract

- Part 2, skirmish start: `PlayerTemplate` starting building at `Player_N_Start`, starting
  units through `findPositionAround` (rally waypoint or building), lobby start money.
- Part 3: every ported module (physics, production, docks, lifetime, firing tracker, …)
  is a factory-built `ModuleData` variant with no stub-name dispatch, so `rsage sim
  factory` counts become the porting metric.
- Earlier scenarios keep their outcomes or are re-baselined with the reason recorded;
  unported modules stay explicit stubs.
- Evidence: the skirmish scenario with replay determinism and CLI/viewer agreement;
  factory counts before and after in the commit.

## First reads

- `GameLogic.cpp` `placeNetworkBuildingsForPlayer` (548) and its `startNewGame` call
  (1996); `Common/RTS/PlayerTemplate.cpp` field table.
- `crates/rsage-scenario/src/lib.rs` `load` (the `enable_*` calls) and the `Stub`
  update dispatch in `crates/rsage-sim/src/objects.rs`; [OBJECTS](OBJECTS.md).

## Acceptance

- Replay determinism and the stock-data skirmish scenario; CLI/viewer agreement;
  record the changed visual outcome and demo command in UAT and the commit.

## Parked

- Runway jet sorties (attack passes, return to base, landing, reload, dead-airfield
  states): open items in [AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight).
