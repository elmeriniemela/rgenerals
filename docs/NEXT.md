# Next: camera follow and tether

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
Port the related W3DView camera-lock behaviors used by stock scripts: named-object
follow, tether and their stop actions. Trace lock acquisition, snapping, tracking
and release before extending the active client path.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- CAMERA_FOLLOW_NAMED and CAMERA_TETHER_NAMED retain the original snap flag,
  follow smoothing, tether distance, terrain handling and update order alongside
  scripted paths. Stop, target removal and replacement release or replace locks
  as the original does. Keep camera state outside simulation and remaining
  unsupported actions explicit.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c),
  [SCRIPTS](SCRIPTS.md#faction-script-calls), [VIEWER](VIEWER.md#input-path)
  and [WORKFLOW](WORKFLOW.md#verification).
- `crates/rsage-viewer/src/script_camera.rs`, viewer camera request consumption,
  scenario action decoding and the original `ScriptActions::doCameraFollowNamed`,
  `doCameraTetherNamed`, `View::snapToCameraLock`, `W3DView::setCameraLock`,
  `setSnapMode` and lock updates via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover snap versus smooth follow, tether
  distance, target removal, stop/replacement and path interaction; local integration
  decodes the installed maps' follow/tether actions headlessly.
  Relevant exact tests, formatting and Clippy pass. No graphical checks or copied
  stock assets.
