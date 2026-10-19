# Next task: runway jets (Raptor sorties)

Raptors are produced into parking spaces and taxi out of their hangars
([AIRCRAFT](AIRCRAFT.md#runway-jets-parking)), but cannot take off or fly.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

An Airfield produces a Raptor into a parking space; ordered to attack, it taxis, takes
off down a runway, fires its missiles, returns, lands, taxis back and reloads. Deliver a
stock-data scenario with expectations.

## Active contract

- Port the remaining `JetAIStateMachine` states (await runway, taxi to takeoff, pause,
  takeoff/landing paths, return for landing, taxi from landing, dead-airfield
  circling), runway reservations and parked healing literally or as explicit
  boundaries.
- WINGS locomotion for `RaptorJetLocomotor` (minimum speed, circling maintain, lift).
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `JetAIUpdate.cpp` jet states, `ParkingPlaceBehavior.cpp`, `Locomotor.cpp` WINGS;
  `AmericaJetRaptor` in `data/ini/object/americaair.ini`; [AIRCRAFT](AIRCRAFT.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
