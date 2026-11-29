# Next: port landmark bridge damage, destruction and repair

Milestone 7b ([PLAN](PLAN.md#milestones)) is measured by `skirmish::map_backlogs`
([TERRAIN](TERRAIN.md#remaining-scope)). Port the bridge family as one subsystem:
`BridgeBehavior`, `BridgeTowerBehavior` and `BridgeScaffoldBehavior`. Then port the
rest of the backlog: `FireWeaponWhenDamagedBehavior`, `ObjectRepulsorHelper` and the
map script kinds. Milestone 7a still waits on the user's per-faction play-test
sign-off. Fix new play-test reports first, tracing the original call sites (D32
in [DECISIONS](DECISIONS.md)).

## Outcome

- Landmark bridges and their towers take damage. A destroyed span drops its layer and
  what stands on it, then pathfinding changes. Dozers repair the bridge through its
  scaffold, as in the original.
- Integrate the remaining backlog modules and script kinds into stock map gameplay,
  keeping explicit boundaries for whatever is still unported. Shrink the
  `map_backlogs` table accordingly.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7b) and
  [WORKFLOW](WORKFLOW.md#verification).
- [TERRAIN](TERRAIN.md#bridges), [PATHFINDING](PATHFINDING.md) and the original
  modules via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Exact-name stock-data gameplay tests exercise bridge damage, destruction and repair.
- `skirmish::map_backlogs`, relevant exact-name unit tests, formatting and Clippy pass
  headlessly.
