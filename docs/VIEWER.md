# Scenario viewer

There is one way to look at progress: pick a scenario. The viewer renders that
scenario's own map and units over the same authoritative `World` that
`rsage sim run` steps, and shows the scenario's review text and expectations as
they pass (D29). Scenarios without a map are headless-only.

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
| Left click | Select your unit or structure (Shift adds; double click takes every on-screen unit of that type); empty ground deselects |
| Left drag | Box-select your units |
| Right click | Context command: attack an enemy; move; rally point for a selected producer; Dozer on your structure resumes or repairs; truck on supplies docks; unit on a transport or building enters |
| Ctrl / Alt plus right click | Attack-move / guard the ground point |
| Command bar buttons or their letter | The selected object's stock command set (below) |
| Ctrl+digit, digit | Assign, recall a control group |
| Minimap click | Look there |
| Mouse at the window edge, WASD, right drag | Pan (a command letter wins over WASD while its button shows) |
| Q/E, middle drag / wheel | Orbit / zoom |
| C | Back to your units |
| F | Spectate: drop the fog (no gameplay effect) |
| G | Toggle the pathfinder classification overlay (green ground, red cliff, blue water, amber pinched, magenta structures) |
| X / Delete | Stop / sell the selection |
| Space or Pause/Play | Pause/resume |
| Right arrow or Step | Pause and advance exactly one simulation tick |
| F5 or Restart | Restore initial world, RNG, command cursor, expectations and indicators |
| Minus / Plus or Slower/Faster | 0.25x, 0.5x, 1x, 2x, 4x or 8x playback |
| P | Save the session scenario |
| Escape | Cancel the armed command, else exit |

The top bar shows the time, money and power; the bottom panel the minimap, selection and
production queue (click a row to cancel it), the command grid and playback controls.
Scenarios with expectations add their review text and checks under the top bar.

## Playing

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play.json
```

You are USA (north) against the stock USA AI on Tournament Desert. The command grid
(`ControlBar::getCommandAvailability`, `processCommandUI`) shows the selection's stock
`CommandSet` slots with their `generals.csf` labels and hotkeys, odd slots on the top row;
gray buttons are restricted, green ones done or in progress. Dozer buttons arm a placement:
a ghost follows the cursor, green when `isLocationLegalToBuild` passes; press to anchor,
drag to rotate, release to build, right click to cancel. Attack-move, guard and rally
buttons arm the next ground click. A group shows OK_FOR_MULTI_SELECT buttons only.
Boundaries: labels instead of the original button art, no tooltips' description text,
special powers, sciences and other unported commands stay gray, a rising model stands in
for the construction clip plane, the fog is multiplied into terrain, and a fogged enemy
structure shows its current state (ghost objects are not ported). Models follow the body's
REALLYDAMAGED and RUBBLE states; dotted lines mark recent shots until weapon FX are ported. Fog draws only the local
player's view: hidden objects are not drawn or pickable.

Units are the scenario templates' W3D model at authoritative positions and facing.
Each unit's clip follows its object conditions: rifle fire while using its primary
weapon, the run clip while MOVING (speed-matched), otherwise the explicit raw idle
clip `airngr_sta` (D16; original idle selection is not ported). Gray means health
zero, gold a hit; the muzzle mesh shows on shots. Only the Ranger skin
(`AIRngr_SKN`) animates: every loaded template with the Ranger's draw data, including
units first produced during play. Other templates draw as static bind poses. Presented templates without a supported
draw module, and loaded templates whose model fails to load, stop preparation with
an error naming the template (and model for load failures). Supply piles use
W3DSupplyDraw as a static full pile; depletion box hiding is not ported. Map ObjectsList objects with
a model draw too (trees use W3DTreeDraw, which is not ported).

## Host/core boundary

`rsage-scenario` shares profile verification, definitions, JSON parsing, initial
world validation and the expectation checker between hosts. Playback schedules exact
`World::step` calls; clocks, camera, asset reads and presentation never enter
authoritative state. Stalls slow playback instead of skipping ticks; restart clones
the initial world. Animation advances from observed ticks, independent of redraws.
Map scenarios specify absolute world Z for initial actors. Authors can obtain it
with `rsage assets terrain --profile artifacts/stock.json --point X Y`. The viewer keeps the authoritative Z instead of silently adjusting a
misplaced actor.

## Input path

Each input becomes an original GameMessage queued with `World::queue_message` on the
current frame (D26); picking casts the camera ray against visible selectable or structure
objects (their geometry, at least 8 units) and then the logical terrain. The local player
owns the first non-map object. P writes the session scenario (default
`artifacts/sessions/session.json`, `--export` overrides); it drops the source's review and
expectations; replay one with
`target/release/rsage sim run --profile artifacts/stock.json artifacts/sessions/session.json`.

## Automated headless verification

AI agents run only automated headless tests and scenarios; they never open a window.
Visual verification belongs to the user; [UAT](UAT.md) owns its current state.

```bash
target/release/rsage sim run --profile artifacts/stock.json scenarios/ranger-group-move.json
```

`sim run` prints the review text and every expectation with PASS/FAIL and the observed
state. No test runs scenarios (D34). The viewer's own tests prepare HUD, playback,
poses and draw data without an event loop, window or GPU, and both WGSL shaders
validate through Naga; this is not GPU execution, visual fidelity or
stock-executable compatibility.

## Animation

Each template with `SKL.ANIM` clips animates per actor from its conditions (DYING, then
USING_WEAPON_A, then MOVING, else the first default idle clip); other models stay static. Random
idle selection, transitions and vehicle turrets are not ported.
