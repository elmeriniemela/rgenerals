# Next: port BoneFX

Milestone 7b ([PLAN](PLAN.md#milestones)) still lists other maps' BoneFX
([VIEWER](VIEWER.md#particles)). `BoneFXUpdate` and `BoneFXDamage` load as
client-only modules unless an update has OCLs. They are used by the Mogadishu towers,
StanWatchTowerTall, GLAVictoryStatue_Topple and the toxin, cleanup and Dragon Tank
flame stream projectiles. Milestone 7a still waits on the user's per-faction
play-test sign-off. Fix new play-test reports first, tracing the original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- `BoneFXUpdate` fires its FX lists, OCLs and particle systems at model bones on the
  random per-damage-state delays of the original. `BoneFXDamage` switches its damage
  state, and the update stops on death (`stopAllBoneFX`).
- The viewer draws the bone particle systems; logic owns the OCLs.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7b) and
  [WORKFLOW](WORKFLOW.md#verification).
- [VIEWER](VIEWER.md#particles), [OBJECTS](OBJECTS.md) and the original
  `BoneFXUpdate.cpp`/`BoneFXDamage.cpp` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- An exact-name stock-data gameplay test damages a Mogadishu tower and checks its
  bone OCLs. Relevant unit tests, formatting and Clippy pass headlessly.
