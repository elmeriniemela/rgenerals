# Next: the options menu's scroll speed

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The options menu hides its scroll speed slider and label ([VIEWER](VIEWER.md)
boundaries). The original's `OptionsMenu.cpp` sets `TheGlobalData->m_keyboardScrollFactor`
from SliderScrollSpeed and saves it to Options.ini as `ScrollFactor`. The in-game
camera's keyboard and edge scrolling multiply by it. Fix new play-test reports first,
tracing the original call sites (D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- The options menu shows the scroll speed slider with its label. It is saved with the
  other options, and the in-game keyboard, edge and right-drag scrolling follow it as
  the original's do.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- `crates/rsage-viewer/src/scene.rs` (`options`, `Options`), the camera scrolling in
  `crates/rsage-viewer/src/terrain.rs`, and the original `OptionsMenu.cpp` and
  `LookAtXlat.cpp` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Viewer unit tests cover the slider's value mapping and the scroll distance per frame
  at two speeds. Relevant unit tests, formatting and Clippy pass headlessly.
