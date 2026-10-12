# Next task: shell collisions with victims and structures

The Crusader's projectile gun is complete for ground bursts and infantry splash;
scope and evidence live in [PROJECTILE](PROJECTILE.md). [STATUS](STATUS.md) indexes
capabilities, [PARITY](PARITY.md) owns coverage and [UAT](UAT.md) owns pending visual review.

## Outcome

Port the projectile-versus-object collision path so Crusader shells hit their
intended victim and enemy structures at the original contact frame and position:
the partition contact list, narrow-phase `collidesWith` for sphere shells against
box/cylinder/sphere geometry, `PhysicsBehavior::onCollide` →
`DumbProjectileBehavior::projectileHandleCollision` and
`WeaponTemplate::shouldProjectileCollideWith`. Deliver a stock-data scenario with a
Crusader destroying an enemy power plant and a vehicle, with expectations.

## Active contract

- Preserve the exact update order of module updates, physics and partition contact
  processing at the end of the frame; keep Ranger, Humvee and shell-vs-infantry
  results unchanged (the existing scenarios are regressions).
- Replace the structure-collision boundary note in `launch_projectile` once collisions
  exist; keep unsupported geometry combinations as explicit boundaries.
- Evidence: extract the collide-test routines into the projectile oracle.

## First reads

- `PartitionManager.cpp` contact list (2362–2530) and `collideTest_*` (135–770);
  `Weapon.cpp::shouldProjectileCollideWith` (666); `PhysicsUpdate.cpp::onCollide` (1165).
- `Partition::update` (`possible_contacts`), `objects/projectile.rs`, [PARTITION](PARTITION.md).

## Acceptance

- Source-derived collide cases bit for bit; stock Crusader vs power plant and vehicle
  scenario with replay determinism; unchanged earlier scenarios.
- Record the changed visual outcome and demo command in UAT and the commit.
