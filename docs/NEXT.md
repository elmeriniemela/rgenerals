# Next: scripted camera presentation

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
Complete a related batch of W3DView scripted camera behavior, starting with the
missing ground-height interpolation along waypoint paths. Inventory stock camera
actions and trace their original dispatch before extending the active client path.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Scripted camera moves retain the original terrain height, timing and path
  behavior. Port related stock camera modifiers as one coherent batch, keeping
  unsupported actions explicit and camera state outside simulation.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c),
  [SCRIPTS](SCRIPTS.md#faction-script-calls), [VIEWER](VIEWER.md#input-path)
  and [WORKFLOW](WORKFLOW.md#verification).
- `crates/rsage-viewer/src/script_camera.rs`, viewer camera request consumption,
  scenario action decoding and the original `W3DView::setupWaypointPath`,
  `moveAlongWaypointPath` and `ScriptActions` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover height interpolation, modifier timing
  and interruption; local integration exercises stock camera requests headlessly.
  Relevant exact tests, formatting and Clippy pass. No graphical checks or copied
  stock assets.
