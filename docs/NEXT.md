# Next task: Ambulance transport and toxin cleanup

The Ambulance heals nearby friends ([HEALING](HEALING.md)), but its TransportContain
(infantry riding inside and regenerating) and its hazard-cleaning weapon are inert.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

Infantry ordered into a friendly Ambulance enter it, regenerate at
`HealthRegen%PerSec`, and leave on an evacuate order through its exit paths. Deliver a
stock-data scenario with expectations.

## Active contract

- Port `TransportContain`/`OpenContain` enter, regeneration, damage to passengers and
  exit (MSG_ENTER/MSG_EVACUATE), literally or as explicit boundaries.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `TransportContain.cpp`, `OpenContain.cpp`, AI enter/exit states; stock
  `AmericaVehicleMedic`; [HEALING](HEALING.md), [PRODUCTION](PRODUCTION.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
