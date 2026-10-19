# Next task: anti-air fire and helicopter deaths

Comanches fly and attack ([AIRCRAFT](AIRCRAFT.md)), but nothing shoots at aircraft and a
destroyed helicopter has no death behavior.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

A Patriot battery shoots down an attacking Comanche with its anti-air weapon slot; the
Comanche spirals down (`HelicopterSlowDeathBehavior`), crashes and is removed. Deliver
a stock-data scenario with expectations.

## Active contract

- Anti-air targeting and fire at airborne victims: anti masks for airborne targets,
  `isAirborneTarget`/`AirborneTargetingHeight`, Patriot SECONDARY weapon range and
  pitch against a hovering target.
- Port `HelicopterSlowDeathBehavior` (spiral orbit, self-spin, fall, ground hit,
  destruction) literally or as explicit boundaries.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `HelicopterSlowDeathBehavior.cpp`, `Object::isAirborneTarget`,
  `PartitionFilterPossibleToAttack`; [BASE_DEFENSE](BASE_DEFENSE.md),
  [TARGETING](TARGETING.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
