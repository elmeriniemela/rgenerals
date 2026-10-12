# Next task: contact response between vehicles and a tank duel

The Crusader's shell gun now stops on contact with victims and structures; scope and
evidence live in [PROJECTILE](PROJECTILE.md). [STATUS](STATUS.md) indexes capabilities,
[PARITY](PARITY.md) owns coverage and [UAT](UAT.md) owns pending visual review.

## Outcome

Port the rest of the partition contact path for ground objects:
`PhysicsBehavior::onCollide` (pushes, overlap/crush checks, `m_lastCollidee`),
`AIUpdateInterface::processCollision`, and the physics force that a stopped shell
or a passing unit applies. Deliver a stock-data scenario in which two Crusaders (one
moving) fight, with expectations, and clear the physics-response boundary notes of
the shell path.

## Active contract

- Process every pair of the contact list in order, not only shell pairs; keep earlier
  scenarios (Ranger, Humvee, Crusader vs Rangers/structures) bit-stable unless the
  original behavior differs, in which case record the change.
- Preserve the exact order: `obj->onCollide`, destroyed checks, second `onCollide`,
  re-dirtying of mobile survivors.
- Evidence: extract the physics-collision arithmetic into the oracle; synthetic
  and stock-data checks, no stock-executable claims.

## First reads

- `PhysicsUpdate.cpp::onCollide` (1165–1450), `AIUpdate.cpp::processCollision`,
  `PartitionManager.cpp::processContactList` (2428–2540).
- `objects/projectile.rs::process_contacts`, [PARTITION](PARTITION.md),
  [PHYSICS](PHYSICS.md).

## Acceptance

- Source-derived collision-response cases bit for bit; the duel scenario with replay
  determinism; unchanged earlier scenarios; headless CLI/viewer agreement.
- Record the changed visual outcome and demo command in UAT and the commit.
