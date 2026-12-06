# Next: scripted camera shakers, freeze-time and motion blur

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
Port the stock maps' remaining camera actions through the active client path:
CAMERA_ADD_SHAKER_AT, CAMERA_MOD_FREEZE_TIME, CAMERA_MOTION_BLUR_JUMP and
CAMERA_MOTION_BLUR_END_FOLLOW. Trace their logic/client split in the original before
extending the renderer.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Script shakers add the original camera shake at a position with its amplitude,
  duration and radius. Freeze-time holds logic during camera movement as the original
  does. Motion blur jumps and follow-ends run the original zoom-blur filter with its
  frame timing and camera jump. Remaining unsupported filters stay explicit.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c),
  [SCRIPTS](SCRIPTS.md#faction-script-calls), [VIEWER](VIEWER.md#stock-interface)
  and [WORKFLOW](WORKFLOW.md#verification).
- Scenario action decoding, script camera requests, `viewer/cinematic` and the
  renderer's view filter pass; original `ScriptActions` (`CAMERA_ADD_SHAKER_AT`,
  `CAMERA_MOD_FREEZE_TIME`, motion blur actions), `View::Add_Camera_Shake`,
  `W3DView::isTimeFrozen` and `ScreenMotionBlurFilter` via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover shake falloff, frozen-time stepping and
  blur timing. Local integration decodes the installed maps' actions headlessly with
  no camera boundary left. Relevant exact tests, formatting and Clippy pass. No
  graphical checks or copied stock assets.
