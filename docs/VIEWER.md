# Live scenario viewer

The Linux viewer runs the same scenario, stock definitions and authoritative
`World` as `rsage sim run`. The combat view adds actual textured Ranger instances
on stock terrain. It remains a scoped combat probe: old-probe placements, colors and HUD are
presentation choices. New [range probes](GEOMETRY.md) supply fixed authoritative
positions; movement and full animation-state selection remain open. Ranger textures/material
bindings are supported; original scene lighting and broader materials remain open. Health zero is not original death animation or object destruction.

## User visual verification

From the repository root, after a release build:

```bash
python3 tools/demo.py combat --paused
# Direct/package equivalent (use ./rsage-viewer in an extracted release):
./target/release/rsage-viewer --profile artifacts/stock.json \
  scenarios/ranger-scheduled-duel.json --world-view --paused \
  --animation art/w3d/airngr_sta.w3d --rifle-fire
```

Add `--build` to the Python command after changing code. Use `--scenario` to select
any shipped scenario. `--scene-map` / `--scene-model` override direct
viewer defaults; the launcher uses `--map` / `--model`. Defaults are Tournament
Desert and AIRngr_SKN. A Linux desktop and Vulkan driver are needed for manual
viewing; automated verification does not need either. Packages: [README](README.md#build-and-try-it).

The user can verify two textured Rangers with per-actor idle/rifle-fire playback, terrain,
actor-colored HUD bars, health bars,
shots/ammo, aim/fire indicators, recent damage, checksum and completion status.
Space starts the paused duel. Actor 1 reaches health zero and becomes gray; actor
2 survives at health 5 at tick 340. At tick 400 the HUD should show COMPLETE / PASS
and state `5B3A4104`. The shot-event preview selects the installed rifle loop
independently for each actor. Health zero remains gray/idle; original draw-state
and death binding remain open.
Shot events reveal the additive muzzle mesh for the diagnostic indicator period;
hits tint the model gold. Gray takes precedence at health zero.

| Control | Action |
|---|---|
| Space or Pause/Play | Pause/resume |
| Right arrow or Step | Pause and advance exactly one simulation tick |
| R or Restart | Restore initial world, RNG, command cursor and event indicators |
| Minus / Plus or Slower/Faster | 0.25x, 0.5x, 1x, 2x, 4x or 8x playback |
| WASD / right drag | Pan camera |
| Q/E / left drag | Orbit camera |
| Wheel | Zoom |
| C | Reset combat camera |
| Escape / window close | Exit |

Restart retains pause/speed settings and camera. Buttons share the diagram's
coordinates; clicking one does not begin camera dragging. Standalone inspection
retains R for camera reset. Earlier demos remain available:

```bash
python3 tools/demo.py scenario --paused   # original diagnostic diagram
python3 tools/demo.py terrain            # map explorer
python3 tools/demo.py model              # single Ranger asset inspection
```

## Host/core boundary

`rsage-scenario` shares profile verification, definitions, JSON parsing and initial
world validation between hosts. Playback schedules exact `World::step` calls;
clocks, camera, asset reads and presentation never enter authoritative state.
Stalls slow playback instead of skipping ticks; restart clones the initial world.

`presentation.rs` reads actor IDs/players, health, shots, ammo and attack snapshots.
Shot/hit flashes read damage events up to four simulation ticks old, freezing on
pause and clearing on restart. IDs are taken from the world, not hard-coded 1/2.
Both mesh instances share one immutable posed geometry buffer and use a small
per-instance GPU buffer for offset, yaw and diagnostic color, at original scale.

For these positionless probes, display anchors are exact height-grid samples
three cells either side of the map center (clamped for small maps), aligned to
minimum model Z with a 0.5-unit display clearance. Opposite display yaw faces the
models across that gap. These coordinates are never supplied to range, targeting,
RNG or checksums. The HUD explicitly labels this boundary. Asset format/pose
scope: [MODELS](MODELS.md), [TERRAIN](TERRAIN.md). Death scope: [SCHEDULER](SCHEDULER.md).

## Sandbox input

Object worlds accept commands. A left click (press and release within 4 logical
pixels; drags still orbit/pan) on one of the local player's Rangers selects it; a right
click on an enemy attacks it and on the ground moves there; X stops; P writes the
session scenario (default `artifacts/sessions/session.json`, `--export` overrides). The
local player owns the first presented actor. Picking casts the camera ray against
presented actors (8-unit radius cylinders) and then the logical terrain (2-unit march,
bisection). Each input becomes an original GameMessage queued with
`World::queue_message` on the current frame, after that frame's scripted messages,
so it runs exactly like a scenario message (D26). Single selections only: group
moves are unported. Object worlds tint models by side (local player blue, others red)
and brighten the local selection; this is presentation only.

```bash
python3 tools/demo.py combat --build --scenario scenarios/ranger-sandbox.json --paused
target/release/rsage --json sim run --profile artifacts/stock.json artifacts/sessions/session.json
```

`--input` scripts headless clicks at game XY points through the same projection and
picking (`scenarios/inputs/ranger-sandbox.json`); `check_viewer.py` replays the
exported session in the CLI and requires identical per-tick checksums.

## Automated headless verification

AI agents run only automated headless tests/scenarios. They must not launch a
window, capture screenshots or interact with the desktop. Visual verification
belongs to the user. [NEXT](NEXT.md) owns current user visual-review state.

```bash
python3 tools/verify.py --component viewer --profile artifacts/stock.json
python3 tools/check_viewer.py --profile artifacts/stock.json
# Asset serialization alone, without stepping or a GPU:
python3 tools/check_viewer.py --profile artifacts/stock.json --headless-only
# Headless viewer host/presentation preparation for one probe:
./target/release/rsage-viewer --profile artifacts/stock.json \
  scenarios/ranger-scheduled-duel.json --world-view --headless-run
```

The comparator first requires typed CLI/viewer map/model metadata agreement,
including f32 serialization and decoded texture hashes. The shared immutable
model draw plan is checked against original contiguous triangle/texture bindings. It then compares every tick checksum and final actor
counters across CLI execution, diagram preparation and terrain/model scene
preparation for all seven probes. `--scenario` narrows the check. Range probes additionally compare authoritative positions and range queries.
The headless viewer
prepares indicators, HUD geometry, model instances, camera and selected animation
poses each tick, then
emits JSON; it creates no event loop, window, adapter or GPU device. Display
environment variables are removed in the comparator. Normal viewing retains no
per-tick trace. Assertions failing in headless execution return an error.

Synthetic tests vary pacing, pause, speed, step, presentation reads and restart;
an additional mapping test uses IDs 41/42 and checks event indicators, authoritative
health/counters, paused persistence and restart. Both WGSL shaders parse and
validate through Naga without a GPU. These checks establish synthetic/stock-data
shared-core and asset agreement, not GPU execution, visual fidelity or stock
executable compatibility. Earlier GPU evidence predates the headless-only rule
and does not verify this new scene.

## Fixed-position range scenarios

The range view adds an IN/OUT OF RANGE indicator and edge-distance/effective-range
readout. Fixed authoritative XY and relative Z replace old display anchors, with
an explicitly labeled common terrain display height offset; no terrain collision
or range/LOS data comes from the map. User commands and exact expected outcomes:
[GEOMETRY](GEOMETRY.md#evidence-and-user-visual-check). Ranger texture support and
its source-derived CPU checks are documented in [MODELS](MODELS.md); raw idle playback is implemented, and attack/death presentation is next.

## Explicit idle animation preview

`tools/demo.py model` and `combat` pass `--animation art/w3d/airngr_sta.w3d`.
Combat additionally enables `--rifle-fire`; add `--idle-only` for shared-clip inspection.
Add `--base-pose` to either launcher mode to preserve the static inspection view.
The direct viewer defaults to static unless `--animation` is supplied. The chosen
raw clip and original rounded-frame sampling are shared with `assets animation`.
Original idle selection/randomness and the default condition's ONCE/reselection
behavior are not implemented by this explicit LOOP preview.

Combat animation advances from observed authoritative ticks at 30 ticks/second,
independent of redraw count or elapsed wall time. Pause retains the pose; step
advances one tick; restart returns to frame zero. Speed controls change pacing,
not the pose at a tick. Shared-clip inspection retains a common phase; default combat
uses per-actor shot-event tracks. Standalone inspection uses a host clock.
Decoded assets and poses stay outside the simulation, and animation does not
change positions, attacks, RNG, health or checksums.

The headless comparator batch-samples the idle clip through the CLI and compares
pose hashes at every tick of all seven animated combat probes, including loop
boundaries. It retains static scene inspection and all diagram/CLI comparisons.
Source-derived installed-frame checks and unsupported-format limits are in
[MODELS](MODELS.md#original-raw-idle-animation-subset).

## Per-actor firing demo

```bash
python3 tools/demo.py combat --paused
python3 tools/demo.py combat --scenario scenarios/ranger-range-boundary.json --paused
python3 tools/demo.py combat --scenario scenarios/ranger-range-outside.json --paused
python3 tools/demo.py combat --idle-only --paused
```

These are user launches only. Space starts/pauses; Right arrow steps; R restarts. In the
boundary scenario, the attacking Ranger uses its rifle loop while the target
remains idle. Outside range neither actor fires. The binding's short idle return
between bursts is diagnostic; [MODELS](MODELS.md#per-actor-rifle-fire-preview) owns
its exact timing and original-condition exclusions. The headless checker compares
21 scenario/mode runs, including per-actor clip/frame/geometry hashes and vertex
regions, without creating a graphics device.
