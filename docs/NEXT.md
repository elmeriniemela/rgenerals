# Next task: show shared-core combat with actual Ranger models

## Outcome

Watch the existing Ranger attack/duel scenarios on stock terrain with real model
instances following authoritative health and attack events. Run/verify the same
scenarios headlessly and retain identical per-tick checksums. Deliver this as one
visible gameplay increment; do not expand unrelated asset formats or polish.

## Existing dependencies and first reads

- `crates/rsage-viewer/src/main.rs`: separate scenario/inspection modes, input,
  smoke reports. Preserve typed asset serialization (f32 JSON must match CLI).
- `crates/rsage-viewer/src/playback.rs`: exact World stepping and restart;
  `scene.rs`: current health/attack diagnostics and controls.
- `crates/rsage-viewer/src/terrain.rs`, `render.rs`: static terrain/model buffers,
  camera/depth pass and asset inspection. Extend presentation to multiple instances.
- `crates/rsage-assets/src/w3d.rs`: shared original base-pose geometry and metadata.
- `crates/rsage-scenario/src/lib.rs`: shared loading/initial world;
  `crates/rsage-sim/src/`: retrieve actor/event/checksum APIs by symbol search.
- `tools/check_viewer.py`: every-tick CLI/viewer comparator;
  `tools/check_model.py`: original static-pose and asset-metadata comparison.
- Scope details only as needed: [VIEWER](VIEWER.md), [MODELS](MODELS.md),
  [SCHEDULER](SCHEDULER.md). Original symbols: relevant rows in
  [SOURCE_INDEX](SOURCE_INDEX.md); settled host/core separation: decision D9/D11.

The asset formats and static pose are already ported; new original source research
is needed only for behavior actually added. Do not reopen settled arithmetic or
architecture choices without evidence.

## Required behavior

1. Add a documented scenario launch/demo option with terrain and Ranger instances;
   retain diagnostic diagrams and standalone map/model inspection.
2. Load presentation assets through the existing verified VFS. Maintain original
   model scale; explicitly label temporary display placement. No invented positions
   may enter simulation, RNG, attack legality or checksums.
3. Drive displayed health/attack indicators from the current World/events. A
   health-zero indicator is not an original death animation or object destruction.
4. Preserve pause, step, speed, camera, restart and scenario assertions. Rendering
   frequency/asset reads must never alter authoritative stepping.

## Acceptance

- Compare CLI/viewer asset report serialization headlessly before GPU integration;
  reuse the original model/terrain checks. Add meaningful tests for new mapping
  or restart logic, rather than tests that duplicate drawing implementation.
- `python3 tools/verify.py --full --profile artifacts/stock.json --viewer` passes;
  extend its checks to exercise the new graphical mode across shipped probes.
- Every scenario tick matches the headless trace. Keep old scenarios/probe scopes
  unchanged; prior demos remain launchable.
- Inspect the documented demo visually. Record new scope/evidence in the canonical
  feature doc and parity row; replace this brief with the next bounded task.

## Exclusions and follow-up

No stock material/animation fidelity, object creation, movement or terrain/range/
LOS parity is implied. Next pair minimal original materials/animation with the
headless controlled-geometry/attack-legality track. Source entry points for that
track are indexed in SOURCE_INDEX; full-unit acceptance stays open.
