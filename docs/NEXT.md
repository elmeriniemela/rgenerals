# Next task: turning to aim (locomotor angle goals)

Units fire without turning toward their targets: body aiming uses the scenario's
explicit angle inputs ([ATTACK](ATTACK.md)). Helicopters, tanks and infantry all aim
with their bodies when no turret can.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

Attacking units rotate in place (or steer, without turn-in-place) until the target is
within their aim delta, then fire, as in `AIAttackAimAtTargetState`; the Comanche turns
to face its victims. Existing scenarios are re-baselined only where aiming adds the
original delay. Deliver stock-data scenarios with expectations.

## Active contract

- Port `setLocomotorGoalOrientation` and `locoUpdate_moveTowardsAngle` for the ported
  appearances (legs, wheels, treads, hover), `getRelativeAngle2D` and the AIM state's
  turn-in-place/explicit-position choice literally or as explicit boundaries.
- Replace the scenario `aim_inputs` for movers with the computed relative angle.
- Evidence: stock-data scenarios with replay determinism; oracle checks where the
  angle arithmetic must match exactly.

## First reads

- `AIAttackAimAtTargetState` (AIStates.cpp 5006), `Locomotor::locoUpdate_moveTowardsAngle`,
  `PartitionManager::getRelativeAngle2D`; [ATTACK](ATTACK.md), [LOCOMOTOR](LOCOMOTOR.md).

## Acceptance

- Replay determinism and stock-data scenarios; CLI/viewer agreement; record the changed
  visual outcomes and demo commands in UAT and the commit.
