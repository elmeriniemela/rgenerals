# Next: the build tooltip's wait and animation

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals. The
control bar's build tooltip (ControlBarPopupDescription, [VIEWER](VIEWER.md)) appears
as soon as a button is hovered. The original waits for the button's tooltip delay
(`showBuildTooltipLayout`) and animates the layout in and out with its
AnimateWindowManager. Fix new play-test reports first, tracing the original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Hovering command, queue, promotion and shortcut buttons shows and hides the build
  tooltip with the original's timing and animation.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- The ControlBarPopupDescription row and the boundaries in [VIEWER](VIEWER.md),
  `build_tooltip` in `crates/rsage-viewer/src/scene.rs`, and the original
  `ControlBarPopupDescription.cpp` (`showBuildTooltipLayout`,
  `ControlBarPopupDescriptionUpdateFunc`) and `AnimateWindowManager.cpp` via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- A viewer unit test covers each behavior. Relevant unit tests, formatting and
  Clippy pass headlessly.
