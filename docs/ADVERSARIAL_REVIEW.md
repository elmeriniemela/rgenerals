# Adversarial review: viewer, demos and visual review

Review date 2026-10-12, against the working tree after the workflow-review fixes.
The previous review's findings are implemented, except the trace-size finding,
which is carried over below (row 6). No graphical launch was made; evidence comes
from code, scenarios, docs, check scripts and saved reports. Savings figures are estimates.

## Target

There should be one way to look at progress. You pick a scenario, and the viewer
always shows that scenario's map with its rendered units. The scenario file says
what the headless checks assert and what to watch. Agents run the scenario from the
command line and read text reports. You run the same file in the viewer and judge
it visually.

## Findings

| Impact | Kind | Target | Cost today | Evidence | Action |
|---|---|---|---|---|---|
| High | Delete | Diagram view | It shows panels and text instead of the game, and is still the default whenever `--world-view` is missing. You reported it as useless. | `scene::draw` and its panel helpers (`crates/rsage-viewer/src/scene.rs:30-404`); `demo.py scenario`; the "diagram" mode in `check_viewer.py`; diagram draws in `playback.rs` tests. | Delete the diagram. The viewer always renders the world. |
| High | Simplify | Launch modes and flags | 4 demo modes, 12 launcher flags and 15 viewer flags. Presentation choices are made at launch, not by the scenario, so the same scenario looks different depending on flags. | `tools/demo.py:13-24` (`combat`/`scenario`/`model`/`terrain`, `--idle-only`, `--base-pose`, `--animation`, `--map`, `--model`); viewer `Args` (`--world-view`, `--scene-map`, `--scene-model`, `--animation`, `--rifle-fire`, `--map`, `--model`, `--inspect-scene`). | The only input is the scenario path, plus `--paused`. Animation comes from object conditions. Overlays (pathfinding grid) become in-viewer key toggles. |
| High | Process | Scenario ↔ check link | You can't see what the agent verified. 11 of 12 schema-2 scenarios have `"assertions": []`; expectations live in 147 Python asserts and in NEXT prose. | `tools/check_combat.py` (333 lines, per-scenario blocks); `scenarios/*.json` assertions; the earlier NEXT visual-review narration. The `Assertion` enum has only `Health`/`DeathTick`/`Shots` (`crates/rsage-sim/src/probe.rs:94`). | Each scenario carries a short `review` text and tick-anchored expectations: AI state, position near, health, death, shots. `rsage sim run` evaluates them and writes a text report. The viewer HUD shows the same list with pass/fail as ticks pass. Python per-scenario asserts move into the files. |
| High | Simplify | Map and models come from flags, not the scenario | Map-less scenarios get made-up grid placement; mixed-template scenarios can't be viewed at all. | Hardcoded `--scene-map`/`--scene-model` defaults (`main.rs` `Args`); "display-only grid samples"; "viewer requires one shared model" error; three-faction only works in diagram mode. | The viewer loads the scenario's own map and each template's draw model. Scenarios without a map are headless-only. |
| Medium | Delete | Separate map/model inspection path | A second entry path with its own camera/reset rules and docs, duplicating what any map scenario shows. | The `args.map` branch in `main.rs::execute`; `terrain::View.inspect`/`combat` flags; `demo.py terrain/model`; `--inspect-scene` in `check_viewer.py`; README "Stock map preview"/"Stock Ranger preview". | Terrain blends, the classification overlay and idle animation are reviewed via a map scenario (`tournament-desert-map.json` already exists). Delete the inspection path. |
| Medium | Merge | Per-tick traces collected twice | Two copies of the same trace loop, then a large JSON comparison between them (installed-viewer 86 s). A 9000-tick sandbox trace is about 96 MB, 54 MB of it scheduler heaps. | `crates/rsage-cli/src/simulation.rs:112-203` and `crates/rsage-viewer/src/main.rs:622-760`; run `20261012T080358Z-146b6c29`. | Build one trace/report in `rsage-scenario` that both hosts call, and emit the scheduler heap only when it changes. The viewer check then compares per-tick checksums and presentation preparation (poses, instances). |
| Medium | Delete | Legacy presentation variants | Code paths that exist only for map-less schema-1 probes. | Shot-event rifle preview and "display-only" placement (`rifle.rs`, `animation_binding` strings in `main.rs`); `widen_for_force_demo`; explicit-clip mode (`--animation`, `animation.rs`). | Once schema-1 probes are headless-only (D19 keeps them as algorithm regressions), delete these variants. |
| Medium | Process | Visual-review list | Review items are demo flag combinations, not scenarios, so they don't map to any agent check. | NEXT "Visual review" (`--pathfind-grid`, `--map`, `terrain`); VIEWER "Earlier demos", "Explicit idle animation preview", "Per-actor firing demo". | Make the review list a list of scenario files, each with its `review` text. The scenario file is the review record. |
| Low | Simplify | World-view HUD | The world view carries the diagram's diagnostic panels (command feed, "not ported" notes, probe labels). | `scene::draw_combat` (`scene.rs:405-627`): "LIVE RANGER COMBAT PROBE", "COMMANDS / FORCE+LOCO = PROBES". | A small HUD: tick and state, expectation pass/fail, selected unit, boundaries reached. |

## Delete list

- **Viewer code:** `scene::draw`, the diagram panel helpers and the diagram branches in `main.rs` (live, `--headless-run`). The `playback.rs` tests that draw the diagram switch to the world HUD.
- **Viewer flags:** `--world-view`, `--map`, `--model`, `--animation`, `--rifle-fire`, `--scene-map`, `--scene-model`, `--inspect-scene`. `check_viewer.py` and `test_workflow.py` stop using them.
- **Map/model inspection:** the `execute` branch, plus `terrain::View.inspect`/`combat` once there is one camera mode.
- **Schema-1-only presentation:** the shot-event preview in `rifle.rs`, display-only placement and `widen_for_force_demo`.
- **Launcher:** `tools/demo.py` modes `scenario`/`model`/`terrain` and all presentation flags. The launcher becomes `demo.py <scenario> [--paused] [--build]`, or is deleted if the viewer defaults the profile.
- **Docs:** VIEWER "Earlier demos", "Explicit idle animation preview" and "Per-actor firing demo"; README "Stock map preview" and "Stock Ranger preview"; demo command blocks in TERRAIN/MODELS.
- **Scenarios that go headless-only:** the 7 schema-1 probes and the map-less `ranger-object-world`, `ranger-command-path` and `three-faction-objects`. Delete any whose coverage a map scenario already exercises; check `rg -l <name> tools crates` first.

## Biggest cost sink

The viewer grew one demo per subsystem: diagram, terrain explorer, model preview,
idle clip, shot-event rifle, force/locomotor widening. Each has its own flags,
docs, checks and review items. Meanwhile, what the agents verify lives in Python
asserts that neither the scenario nor the viewer shows. You're reviewing flag
combinations, not behaviour, and agents keep presentation variants alive just
to keep their checks passing.

## Highest-leverage change

Make the scenario file the single contract. It names a map, objects, commands,
tick-anchored expectations and a short review text. `rsage sim run` checks the
expectations and writes a text report; `rsage-viewer <scenario>` renders the same
world and shows the same expectations passing live. Then delete the diagram,
inspection modes and presentation flags, and share one trace builder between the
CLI and the viewer.
