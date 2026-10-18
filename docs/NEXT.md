# Next task: Patriot battery base defense

Tomahawk missiles fly ([MISSILE](MISSILE.md)), but no USA base defense guards a base yet.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

A dozer builds an `AmericaPatriotBattery`; once powered and complete it acquires enemy
vehicles (and aircraft) in range on its own and destroys them with its missiles, while
unpowered it stays idle. Deliver a stock-data scenario with expectations.

## Active contract

- Port the structure's turret/weapon set selection (ground and air weapons), the
  `POWERED` disable path, `AssistedTargetingUpdate` and base-defense idle acquisition;
  reuse `MissileAIUpdate`. Unsupported parts (stealth detection, laser guidance FX,
  assisted targeting requests from other units) are explicit boundaries.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- Stock `AmericaPatriotBattery` object, its weapons and missile objects;
  `AssistedTargetingUpdate.cpp`; `Object::isDisabled` power paths; [MISSILE](MISSILE.md),
  [TARGETING](TARGETING.md), [CONSTRUCTION](CONSTRUCTION.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
