# Next: the generals' promotion panel

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals. The
generals' promotion panel ([VIEWER](VIEWER.md)) still differs from the original's. The
general button does not flash while science points are unspent. Science buttons do
not hide when their root prerequisites are missing, and they omit science costs. Fix
new play-test reports first, tracing the original call sites (D32 in
[DECISIONS](DECISIONS.md)).

## Outcome

- The promotion panel and its button flash, hide and price sciences as the original
  `ControlBar` does.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- The control bar boundaries in [VIEWER](VIEWER.md), `purchase_slots` in
  `crates/rsage-viewer/src/input.rs`, and the original `ControlBar.cpp`
  (`populatePurchaseScience`, `updateSpecialPowerShortcut`, the general button flash)
  via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- A viewer unit test covers each behavior. Relevant unit tests, formatting and
  Clippy pass headlessly.
