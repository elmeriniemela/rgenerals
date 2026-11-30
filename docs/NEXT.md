# Next: the detail settings the viewer only saves

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The video panel saves several settings the viewer does not yet draw by
([VIEWER](VIEWER.md#detail-options)): the display gamma ramp (`W3DDisplay::setGamma`),
the tank track lengths and fade (MaxTankTrackEdges, MaxTankTrackOpaqueEdges,
MaxTankTrackFadeDelay), build-up scaffolds (`m_useDrawModuleLOD`), smooth water edges
(`setShoreLineDetail`), heat effects and props (the next game's shrubbery and
client-side fluff, `GameLogic::startNewGame`). Fix new play-test reports first,
tracing the original call sites (D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Each saved detail setting changes what the viewer draws as the original's does, or
  stays listed as a boundary with the reason.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- `crates/rsage-viewer/src/display.rs`, `tracks.rs` and `render.rs`, and the original
  `GameLOD.cpp`, `W3DDisplay.cpp`, `TerrainTracks.cpp` and `GameLogic.cpp` via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Viewer unit tests cover each wired setting's effect. Relevant unit tests,
  formatting and Clippy pass headlessly.
