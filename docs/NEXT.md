# Next: the options menu's video panel

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The options menu hides its video panel, combo boxes and the remaining check boxes
([VIEWER](VIEWER.md) boundaries). The original's `OptionsMenu.cpp` sets the
resolution, the detail level (`TheGameLODManager`'s static and dynamic LOD presets),
gamma, and the advanced display options (texture reduction, particle cap, shadows,
building occlusion, props, extra animations, heat effects, smooth water), saving them
to Options.ini. Fix new play-test reports first, tracing the original call sites (D32
in [DECISIONS](DECISIONS.md)).

## Outcome

- The options menu shows the video panel as the original lays it out. Its settings
  are saved with the other options and change what the viewer draws, where the
  viewer has the matching feature; settings without one stay listed as boundaries.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- `crates/rsage-viewer/src/scene.rs` (`options`, `Options`, `options_shown`), and the
  original `OptionsMenu.cpp`, `GameLOD.cpp` and `GameLOD.ini` via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Viewer unit tests cover the combo box and check box mappings and the LOD presets'
  effect on the drawn settings. Relevant unit tests, formatting and Clippy pass
  headlessly.
