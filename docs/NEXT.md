# Next task: runway jets (Raptor sorties)

Helicopters fly from the Airfield's helipad ([AIRCRAFT](AIRCRAFT.md)), but runway jets
cannot be produced: parking spaces, runways and the jet states are not ported.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

An Airfield produces a Raptor into a parking space; ordered to attack, it taxis, takes
off down a runway, fires its missiles, returns, lands, taxis back and reloads. Deliver a
stock-data scenario with expectations.

## Active contract

- Port `ParkingPlaceBehavior` spaces, runways, door reservation and reload/heal, and
  `JetAIStateMachine` (taxi, await runway, takeoff/landing paths, return for landing,
  reload, dead-airfield circling) literally or as explicit boundaries.
- WINGS locomotion for the Raptor's `RaptorJetLocomotor` and `BasicJetTaxiLocomotor`.
- Airfield door animations (per space) in production.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `JetAIUpdate.cpp` jet states, `ParkingPlaceBehavior.cpp`, `Locomotor.cpp` WINGS;
  `AmericaJetRaptor` in `data/ini/object/americaair.ini`; [AIRCRAFT](AIRCRAFT.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
