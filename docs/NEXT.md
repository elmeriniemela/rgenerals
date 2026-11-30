# Next: the shell's window tooltips

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The shell's menus parse each window's `TOOLTIPTEXT` but show no tooltips
([VIEWER](VIEWER.md#game-shell)). The original's `GameWindowManager` sets the hovered
window's tooltip text (or its TOOLTIPCALLBACK) on the mouse after the window's
TOOLTIPDELAY, and `Mouse::drawTooltip` draws it as the in-game mouse tooltip does.
Fix new play-test reports first, tracing the original call sites (D32 in
[DECISIONS](DECISIONS.md)).

## Outcome

- Hovering a shell button, combo box or slider with a TOOLTIPTEXT shows its
  translated tooltip after the original delay, in the in-game tooltip's font, colors
  and sweep, and hides it when the mouse leaves or presses.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- `crates/rsage-viewer/src/shell.rs` (`hit`, `mouse_move`), the in-game mouse tooltip
  in `crates/rsage-viewer/src/ingame.rs`, and the original `GameWindowManager.cpp`
  tooltip handling and `Mouse::setCursorTooltip` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Viewer unit tests cover the tooltip's delay and which windows show one. Relevant
  unit tests, formatting and Clippy pass headlessly.
