# Next: script captions, countdown timers and popup messages

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The in-game interface does not draw what map scripts show the player
([VIEWER](VIEWER.md) boundaries): SHOW_MILITARY_CAPTION's typed military subtitle,
DISPLAY_COUNTDOWN_TIMER's and DISPLAY_COUNTER's named timers, and popup messages
(`InGameUI::militarySubtitle`, `InGameUI::addNamedTimer`, `InGameUI::popupMessage`).
Fix new play-test reports first, tracing the original call sites (D32 in
[DECISIONS](DECISIONS.md)).

## Outcome

- Script actions show military subtitles typed out letter by letter with their
  sound and cursor, named countdown timers and counters at
  NamedTimerCountdownPosition with the flash before zero, and popup message boxes
  that pause as the original's do.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- The script action executor in `rsage-sim`, `crates/rsage-viewer/src/ingame.rs`, and
  the original `InGameUI.cpp` and `ScriptActions.cpp` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Viewer unit tests cover the subtitle's typing and lifetime, the timer text and flash,
  and the popup's pause. Relevant unit tests, formatting and Clippy pass headlessly.
