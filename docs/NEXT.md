# Next task: unified skirmish world

Ported systems only run when a scenario switches them on (`World::enable_*` from
scenario flags), and several are dispatched by matching stub module names, so no world
runs everything at once and `rsage sim factory` reports them as stubs. Milestone 6
step 1 ([PLAN](PLAN.md#milestone-6-sequence-d32)).
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

A Tournament Desert skirmish start: each player gets its `PlayerTemplate` starting
building, starting units and money as `placeNetworkBuildingsForPlayer` places them, and
the scripted opponent plays for 10 minutes with every ported system active for every
object it applies to. Deliver it as a stock-data scenario with expectations.

## Active contract

- Every ported module (physics, production, docks, healing, transports, projectiles,
  missiles, lifetime, firing tracker, …) is a factory-built `ModuleData` variant;
  remove the scenario feature flags and stub-name dispatch, so `rsage sim factory`
  counts become the porting metric.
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
