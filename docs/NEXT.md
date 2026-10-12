# Next task: Tomahawk missiles (MissileAIUpdate)

Tanks fire shells and infantry fire bullets, but guided missiles do not exist yet.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

Port `MissileAIUpdate` and the projectile launch of missile weapons: the prelaunch, launch,
ignition, attack (guidance toward the victim, turn rate, fuel) and kill states, detonation
with the weapon's damage, and the Tomahawk launcher's weapon (`TomahawkMissileWeapon`
range, damage and reload). Deliver a scenario where a produced Tomahawk launcher destroys
an enemy structure from long range, with expectations.

## Active contract

- Port the original update order, locomotor use and random draws of the missile; unsupported
  parts (countermeasures, jamming, exhaust FX) are explicit boundaries, never silent skips.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `MissileAIUpdate.cpp` (whole), `Weapon.cpp` projectile launch, stock `TomahawkMissile`
  object and weapon definitions; [PROJECTILE](PROJECTILE.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
