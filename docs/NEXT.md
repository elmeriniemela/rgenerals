# Next task: firing passengers and transport losses

Infantry ride transports ([TRANSPORT](TRANSPORT.md)), but cannot fire from inside, and
riders of a destroyed transport are not handled.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

Rangers riding a USA Humvee (`PassengersAllowedToFire`) acquire and shoot enemies from
inside it, and when the Humvee dies its riders take the container's damage share and
scatter out (or die). Deliver a stock-data scenario with expectations.

## Active contract

- Port `isPassengerAllowedToFire`, passenger targeting/firing positions and
  `OpenContain::onDie` (`processDamageToContained`, `killRidersWhoAreNotFreeToExit`,
  `removeAllContained`, `scatterToNearbyPosition` draws) literally or as explicit
  boundaries.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `OpenContain.cpp` (`onDie`, `processDamageToContained`, `isPassengerAllowedToFire`),
  `TransportContain.cpp`; stock `AmericaVehicleHumvee` contain; [TRANSPORT](TRANSPORT.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
