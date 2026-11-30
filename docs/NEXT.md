# Next: the control bar's OCL timer

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
Selecting a structure with an OCLUpdate (the USA Supply Drop Zone, the Reinforcement
Pad tech building) shows its command set in the viewer ([VIEWER](VIEWER.md)). The
original switches to CB_CONTEXT_OCL_TIMER instead. That shows the time to the next
drop as text and a progress bar, with a sell button (a rally point button on an
AUTO_RALLYPOINT tech building). Fix new play-test reports first, tracing the original
call sites (D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- A selected Supply Drop Zone or Reinforcement Pad shows the original's OCL timer
  window, counting down to its next delivery.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- The control bar contexts in [VIEWER](VIEWER.md), `context` in
  `crates/rsage-viewer/src/scene.rs`, the sim's OCLUpdate, and the original
  `ControlBarOCLTimer.cpp`, `ControlBar::evaluateContextUI` and `OCLUpdate.cpp` via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- A viewer unit test covers each behavior. Relevant unit tests, formatting and
  Clippy pass headlessly.
