# Next: port the remaining stock-map object updates

Milestone 7b ([PLAN](PLAN.md#milestones)) is measured by `skirmish::map_backlogs`
([TERRAIN](TERRAIN.md#remaining-scope)). Prioritize the most-reached remaining
object modules: `OCLUpdate`'s unported part, `FloatUpdate`, `RailroadBehavior` and
`BridgeBehavior`. Milestone 7a still waits on the user's per-faction play-test
sign-off. Fix new play-test reports first, tracing the original call sites (D32
in [DECISIONS](DECISIONS.md)).

## Outcome

- Port the remaining `OCLUpdate` behavior and floating objects, including their
  original activation, timing, creation and removal rules.
- Follow with railroad behavior and landmark bridge damage, destruction and repair.
- Integrate each into stock map loading and gameplay, preserving explicit boundaries
  for the remaining modules and scripts. Shrink the `map_backlogs` table accordingly.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7b) and
  [WORKFLOW](WORKFLOW.md#verification).
- [OBJECTS](OBJECTS.md), [TERRAIN](TERRAIN.md#bridges) and the original modules via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Exact-name stock-data gameplay tests exercise the ported lifecycle and effects.
- `skirmish::map_backlogs`, relevant exact-name unit tests, formatting and Clippy pass
  headlessly.
