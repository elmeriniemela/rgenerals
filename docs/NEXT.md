# Next task: runway jets (Raptor sorties)

Raptors park, take off and fly ([AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight)),
but cannot attack, return to base or land.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

A Raptor ordered to attack takes off, fires its four missiles in passes, returns to its
airfield when out of ammunition, lands, taxis back to its space and reloads. Deliver a
stock-data scenario with expectations.

## Active contract

- Port the jet attack (WINGS approach, `SneakyOffsetWhenAttacking`, attack locomotor
  sets), returning for landing, landing, taxi from landing, the out-of-ammo and
  return-to-base triggers, parked healing and the dead-airfield states literally or as
  explicit boundaries.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `JetAIUpdate.cpp` jet states, `ParkingPlaceBehavior.cpp`, `Locomotor.cpp` WINGS;
  `AmericaJetRaptor` in `data/ini/object/americaair.ini`; [AIRCRAFT](AIRCRAFT.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
