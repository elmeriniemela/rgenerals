# Next task: airfield aircraft (Comanche)

Infantry garrison buildings ([GARRISON](GARRISON.md)), but USA aircraft cannot be
produced or fly sorties.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

An Airfield produces a Comanche, which takes off from its parking space, attacks an
ordered ground target with its gun, and returns to the airfield to reload when out of
ammunition. Deliver a stock-data scenario with expectations.

## Active contract

- Port `ParkingPlaceBehavior` (spaces, runways, production exit, reload) and
  `JetAIUpdate` (taxi, take off, attack, return and land; helicopter variant) literally
  or as explicit boundaries, reusing hover locomotion and production exits.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `JetAIUpdate.cpp`, `ParkingPlaceBehavior.cpp`; `AmericaVehicleComanche` and
  `AmericaAirfield` in `data/ini/object/americaair.ini`; [PRODUCTION](PRODUCTION.md),
  [LOCOMOTOR](LOCOMOTOR.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
