# Scenario viewer

There is one way to look at progress: pick a scenario. The viewer renders that
scenario's own map and units over the same authoritative `World` that
`rsage sim run` steps, and shows the scenario's review text and expectations as
they pass (D29). Scenarios without a map (the schema-1 probes) are headless-only.

## User visual verification

From the repository root (the profile defaults to `artifacts/stock.json`):

```bash
cargo run --release -p rsage-viewer -- scenarios/ranger-group-move.json --paused
# Extracted release package:
./rsage-viewer --profile <profile.json> scenarios/ranger-group-move.json --paused
```

`cargo run --release` rebuilds after code changes. A Linux desktop and Vulkan
driver are needed for viewing; automated verification needs neither. Packages:
[README](README.md#build-and-try-it).

The top panel shows the tick, state checksum, PASS/FAIL, the scenario's `review`
text and the expectations nearest the current tick (PASS green, FAIL red, upcoming
gray). The agent's headless checks evaluate exactly these expectations, so a
scenario that ends `COMPLETE / PASS` matches the command-line result; your
review judges whether what you *see* matches each `see` line. The bottom panel
lists each unit's health, shots and AI state, plus the latest "not ported" boundary.

| Control | Action |
|---|---|
| Space or Pause/Play | Pause/resume |
| Right arrow or Step | Pause and advance exactly one simulation tick |
| R or Restart | Restore initial world, RNG, command cursor, expectations and indicators |
| Minus / Plus or Slower/Faster | 0.25x, 0.5x, 1x, 2x, 4x or 8x playback |
| WASD / right drag | Pan camera |
| Q/E / left drag | Orbit camera |
| Wheel | Zoom |
| C | Reframe the units |
| G | Toggle the pathfinder classification overlay (green ground, red cliff, blue water, amber pinched, magenta structures) |
| Escape / window close | Exit |

Units are the scenario templates' W3D model at authoritative positions and facing.
Each unit's clip follows its object conditions: rifle fire while using its primary
weapon, the run clip while MOVING (speed-matched), otherwise the explicit raw idle
clip `airngr_sta` (D16; original idle selection is not ported). Gray means health
zero, gold a hit; the muzzle mesh shows on shots. All units must share one model;
mixed templates need per-template draw groups (not ported). Map objects (players
1000+) are simulated but not drawn; their structures appear in the G overlay.

## Host/core boundary

`rsage-scenario` shares profile verification, definitions, JSON parsing, initial
world validation and the expectation checker between hosts. Playback schedules exact
`World::step` calls; clocks, camera, asset reads and presentation never enter
authoritative state. Stalls slow playback instead of skipping ticks; restart clones
the initial world. Animation advances from observed ticks, independent of redraws.

## Sandbox input

Object worlds accept commands. A left click (press and release within 4 logical
pixels; drags still orbit/pan) on one of the local player's units selects it, Shift
adds it; a right click on an enemy attacks it and on the ground moves there; X stops;
P writes the session scenario (default `artifacts/sessions/session.json`, `--export`
overrides). The local player owns the first presented unit. Picking casts the camera
ray against presented units (8-unit radius cylinders) and then the logical terrain.
Each input becomes an original GameMessage queued with `World::queue_message` on the
current frame (D26). Sessions drop the source's review and expectations; replay one with
`target/release/rsage sim run --profile artifacts/stock.json artifacts/sessions/session.json`.

`--input` scripts headless clicks at game XY points through the same projection and
picking (`scenarios/inputs/*.json`); `check_viewer.py` replays the exported sessions
in the CLI and requires identical per-tick checksums.

## Automated headless verification

AI agents run only automated headless tests and scenarios; they never open a window.
Visual verification belongs to the user; [NEXT](NEXT.md) owns its current state.

```bash
target/release/rsage sim run --profile artifacts/stock.json scenarios/ranger-group-move.json
python3 tools/check_viewer.py --profile artifacts/stock.json
target/release/rsage-viewer scenarios/ranger-group-move.json --headless-run
```

`sim run` prints the review text and every expectation with PASS/FAIL and the observed
state. For every scenario with a map, the comparator runs the viewer headlessly once
and requires agreement with the CLI on every tick checksum, AI/terrain/partition/
physics trace and expectation outcome; typed map/model metadata and the model draw
plan against original texture runs; per-tick idle/fire/run pose hashes and instance
positions/yaw; and the classification overlay. The headless viewer prepares HUD,
instances, camera and poses each tick without an event loop, window or GPU. Both WGSL
shaders validate through Naga. This establishes shared-core and asset agreement, not
GPU execution, visual fidelity or stock-executable compatibility.
