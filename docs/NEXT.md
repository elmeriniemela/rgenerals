# Next: the mouse tooltip's delay and sweep

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals. The
viewer's mouse tooltips ([VIEWER](VIEWER.md)) appear at once and draw without the
original's highlight sweep. The original waits out the tooltip delay before showing
one, then sweeps a highlight across the text as it appears. Fix new play-test reports
first, tracing the original call sites (D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Object and button tooltips wait, appear and sweep as the original `Mouse` draws
  them.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- The tooltip rows and boundaries in [VIEWER](VIEWER.md), `cursor_tooltip` and
  `build_tooltip` in `crates/rsage-viewer/src/scene.rs`, and the original `Mouse.cpp`
  (`setCursorTooltip`, `drawTooltip`) and `InGameUI.cpp` via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- A viewer unit test covers each behavior. Relevant unit tests, formatting and
  Clippy pass headlessly.
