# Live scenario viewer

The first Linux graphical preview is available now. It runs the same scenario
JSON, content profile, stock definition projection and authoritative `World` as
`rsage sim run`. It does not play a previously generated trace or implement a
second combat model. The user brought this preview forward alongside unfinished
headless combat work so simulation progress stays visible.

Build both executables and launch the supplied duel from the repository root:

```bash
RUSTUP_TOOLCHAIN=stable cargo build --release --locked
./target/release/rsage-viewer --profile artifacts/stock.json \
  scenarios/ranger-scheduled-duel.json
```

The release package also includes `rsage-viewer`; use `./rsage-viewer` after
extracting it. The same arguments work for each of the four supplied scenarios.
Add `--paused` to inspect the initial state before advancing. Required system
packages are in [ARCH.md](../ARCH.md). The initial client uses Vulkan and supports
Linux Wayland/X11; Windows/macOS clients remain later work. A graphical desktop
and working Vulkan driver are required to launch the window. The CLI remains
usable without either (`cargo build -p rsage-cli --release --locked`).

The window displays live health, shots, ammo, aim/fire state, readiness, recent
damage, tick progress, assertion outcome and state checksum. In the supplied duel,
actor 2 survives at health 5 at tick 340; the scenario continues to its declared
400-tick limit before showing COMPLETE / PASS. Completion stays visible until
you restart or close the window.

| Control | Action |
|---|---|
| Space or Pause/Play button | Pause/resume |
| Right arrow or Step button | Pause and advance exactly one simulation tick |
| R or Restart button | Restore the initial world, RNG and command cursor |
| Minus / Plus or Slower/Faster | Select 0.25x, 0.5x, 1x, 2x, 4x or 8x playback |
| Escape or window close | Exit |

Restart retains the current pause and speed settings. Window resizing preserves
the diagram's aspect ratio and button coordinates. Controls affect playback only;
there is no interactive unit selection, movement or command authoring yet.

## Presentation and parity boundary

Actors currently appear as original diagnostic symbols in a fixed diagram. These
probes have no authoritative positions, range providers, map or terrain. The diagram
is labeled accordingly and introduces no gameplay coordinates. Colors, flashes,
UI glyphs and layout are presentation choices, not stock graphics. This scenario mode is not yet
a playable combat sandbox. A separate stock terrain inspection mode is available;
see [TERRAIN.md](TERRAIN.md). Health zero is still distinct from
complete original death behavior; see [SCHEDULER.md](SCHEDULER.md).

`rsage-scenario` centralizes read-only profile verification, definition loading,
JSON parsing and initial-world validation for both hosts. The viewer's host-only
playback layer schedules exact `World::step` calls; clocks, render frames, speed,
pausing and event history never enter authoritative state. Wall-time stalls slow
playback rather than skipping simulation ticks. Restart clones the same initial
world. Existing scenario scopes and checksums stay unchanged.

Synthetic tests compare every tick against headless execution while varying frame
pacing, pause, single-step, speed, presentation reads and restart. Fast checks
compile the renderer and run these tests without requiring a display or GPU.
Local graphical integration additionally renders each stock-data fixture and
compares every tick checksum with CLI trace output:

```bash
python3 tools/check_viewer.py --profile artifacts/stock.json \
  > artifacts/viewer-parity.json
```

This command requires a display and Vulkan GPU and opens four short-lived windows.
Use `--scenario scenarios/ranger-scheduled-duel.json` to check just the duel.
The viewer's `--smoke-test` mode runs at 8x, exits after the tick limit and emits a
JSON verification report with per-tick checksums and rendered-frame count.
It fails if assertions fail or the window closes before completion. This mode
collects verification data; normal viewing does not retain per-tick traces.

Local checks passed for all four scenarios on Intel Graphics (MTL), with identical
400-tick checksum sequences and final checksums. This is local GPU/window and
shared-core agreement, not original-executable or retail visual verification.

## Stock maps and next visible increment

The separate `--map` mode now loads actual stock heights and shows an untextured
3D terrain with pan/orbit/zoom. See [launch, controls and CLI/GPU checks](TERRAIN.md).
Map inspection and combat diagrams remain separate until scenarios have real
authoritative positions and terrain queries. A separate `--model` option now adds the actual Ranger mesh and skeleton in
a static base pose; see [MODELS.md](MODELS.md). Next drive model instances from
existing shared-core combat events, labeling any temporary
presentation placement. Every simulation slice remains comparable through both
hosts at every tick.
