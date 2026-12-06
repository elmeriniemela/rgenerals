# Next: script time freezing and camera movement conditions

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
Port the cinematic timing calls the installed maps still lack: FREEZE_TIME,
UNFREEZE_TIME, CAMERA_MOD_FREEZE_TIME and the CAMERA_MOVEMENT_FINISHED condition.
The original reads these from the tactical view inside `GameLogic::update`; trace
`W3DView::isCameraMovementFinished`, `m_freezeTimeForCameraMovement` and the early
return before object updates, and give the simulation a deterministic movement
record built from the script camera requests instead of client state.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Frozen frames run scripts but no object, terrain or production updates, and do not
  advance the logic frame, as in the original; client effects (camera movement,
  shakers, filters) keep running. CAMERA_MOVEMENT_FINISHED follows path, rotation,
  pitch and zoom completion and the motion blur exception. Client-side camera
  interruptions that the simulation cannot see stay explicit boundaries.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones), [SCRIPTS](SCRIPTS.md#faction-script-calls)
  and [WORKFLOW](WORKFLOW.md#verification).
- `objects/scripts`, `sim/scripts` camera requests, `viewer/script_camera` timing and
  the world step; original `GameLogic::update`, `ScriptEngine::doFreezeTime`,
  `W3DView::cameraModFreezeTime`, `isCameraMovementFinished`, `moveAlongWaypointPath`
  and `rotateCameraOneFrame` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover frozen steps, unfreezing and movement
  completion against the viewer's timing. Local integration decodes the installed
  maps' actions and conditions headlessly with no camera boundary left. Saves keep
  the frozen state. Relevant exact tests, formatting and Clippy pass.
