# Next: USA terrain rendering parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Complete the terrain presentation used by Tournament Desert: trace its custom
blend edges, water and placed props through the original terrain draw path, then
port the visible gaps listed in [TERRAIN](TERRAIN.md#remaining-scope). Keep the
logical ground provider independent of rendering. Expand map coverage only when
needed to establish the same USA rules.

Have the user play the USA skirmish and report differences in model lighting,
house textures, animated materials, combat effects and sound balance. Reproduce
reported differences headlessly and trace the original call sites before changing
behavior. The target remains a USA skirmish indistinguishable from the original
to a human player (D32 in [DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope),
  [MODELS](MODELS.md#usa-lighting-materials-and-textures) and
  [WORKFLOW](WORKFLOW.md#verification).
- Original terrain, water and prop classes via [SOURCE_INDEX](SOURCE_INDEX.md),
  plus the user's play-test notes and `artifacts/sessions/perf.log` when available.
  Keep reference content read-only.

## Acceptance

- Integrate source-derived behavior into the live skirmish path, with focused
  synthetic tests and individual stock-data integration checks for the changes.
- Verify headlessly with exact tests, formatting and Clippy. Use the documented
  windowless frame-cost benchmarks for changed GPU paths; never launch a window.
- Update the owning feature docs and retain explicit unsupported boundaries.
  Defer other factions and milestone 7, including linked two-turret and AltTurret
  AI, until the user redirects the work.
