# Next: USA skirmish presentation play-test

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Rewrite this file when
the following task changes.

## Outcome

Have the user play the USA skirmish and report differences in terrain and scenery,
model lighting, house textures, animated materials, combat effects and sound
balance. Reproduce reported differences headlessly and trace the original call
sites before changing behavior. The target remains a USA skirmish
indistinguishable from the original to a human player (D32 in
[DECISIONS](DECISIONS.md)).

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json
```

Agents keep verification headless; only the user opens the viewer. Expand map
coverage only when needed to establish the same USA rules. Other-map rendering
boundaries remain in [TERRAIN](TERRAIN.md#remaining-scope).

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#standing-water-and-map-props),
  [MODELS](MODELS.md#usa-lighting-materials-and-textures), [VIEWER audio](VIEWER.md#audio)
  and [WORKFLOW](WORKFLOW.md#verification).
- The user's play-test notes and `perf.log`, replaying its `session.json` for lag
  ([WORKFLOW](WORKFLOW.md#viewer-frame-cost)); classes via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Port source-derived fixes into the live skirmish path with focused synthetic
  tests and individual stock-data integration checks for the reported behavior.
- Verify headlessly with exact tests, formatting and Clippy. Use the documented
  windowless frame-cost benchmarks for changed GPU paths.
- Update the owning feature docs and retain explicit unsupported boundaries.
  Defer other factions and milestone 7, including linked two-turret and AltTurret
  AI, until the user redirects the work.
