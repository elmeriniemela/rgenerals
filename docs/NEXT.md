# Next task: Crusader projectile gun (turret, shell flight, splash)

The stock Humvee turret gun path is complete: scope and source trace live in
[ATTACK](ATTACK.md#turreted-vehicle-lifecycle-source-trace); [STATUS](STATUS.md) indexes
capabilities, [PARITY](PARITY.md) owns coverage and [UAT](UAT.md) owns pending visual review.

## Outcome

Pick the next gameplay-first vehicle-combat subsystem from PLAN milestones 5/6 and D22
(for example projectile weapons with a tank or the Humvee missile upgrade), trace its
lifecycle per [WORKFLOW](WORKFLOW.md) and deliver it through a stock-data scenario with
expectations. Reuse the turret, weapon-set, damage-type and armor code; no second combat path.

## Active contract

- Port original behavior literally: arithmetic, update order, yaw and random draw counts.
- Resolve unsupported weapons/targets explicitly. Passenger fire, veterancy and tread
  locomotion stay deferred until their prerequisites are connected.
- Keep Ranger and Humvee-gun behavior and replay determinism unchanged.

## First reads

- PLAN milestones 5/6 and D22; [ATTACK](ATTACK.md), `crates/rsage-sim/src/turret.rs`
  and `weapon_set.rs`; weapon rows in [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived and stock-data evidence only, never stock-executable parity claims.
- Shared headless CLI/viewer state agreement; record visual outcomes in UAT.
