# Next task: Comanche air attacks

Airfields produce Comanches that fly ([AIRCRAFT](AIRCRAFT.md)), but they cannot
attack.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

A Comanche attacks ordered enemies from the air, its 20 mm cannon against infantry and its anti-tank
missiles against vehicles (the clip reloads by itself). Deliver a stock-data scenario
with expectations.

## Active contract

- Per-slot weapons: the object fires the chosen slot's weapon with its own reload,
  clip and `AutoReloadWhenIdle` state (today only the PRIMARY weapon fires).
- Air-to-ground attack: the airborne `computeAttackPath` branch
  (`Weapon::computeApproachTarget`, one-node path), the non-turning "turret" that makes
  the body aim (`AIAttackAimAtTargetState`), the missile fired from a flying launcher.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.
- Unresolved: how the TurretAI of a zero-rate turret interacts with the body aim
  (`AIAttackAimAtTargetState` fall-through) when both can fire.

## First reads

- `AIUpdateInterface::computeAttackPath` (airborne branch), `Weapon::computeApproachTarget`,
  `AIAttackAimAtTargetState::update`, `WeaponSet` slot state; [ATTACK](ATTACK.md),
  [MISSILE](MISSILE.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
