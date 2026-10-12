# Next task: Interactive sandbox commands (milestone 4)

PLAN "Gameplay-first sequence" step 5 is closed (D22): stock map objects spawn and
their structures block routes ([OBJECTS](OBJECTS.md#map-objects)). [STATUS](STATUS.md)
indexes implemented prerequisites; [PARITY](PARITY.md) owns coverage and feature-doc
links.

## Outcome

Milestone 4's sandbox: the user selects scenario Rangers in the viewer and issues move,
attack and stop orders with the mouse/keyboard. Each input becomes an original
GameMessage (create/select group, `do_move_to`, `do_attack_object`, `do_stop`) appended
to the world's message stream at the current tick, so the shared core runs it exactly
as a scripted scenario message. The session's messages are saved as a scenario that
`rsage sim run` replays to the same per-tick checksums. Keep simulation authoritative
and independent of presentation.

## Active contract

- Viewer input: picking (screen ray to terrain/actor), selection, right-click
  move/attack, a stop key; inputs are queued to the next tick boundary, never applied
  mid-step. Map objects stay unpresented and unselectable.
- Recording: a session export writes the scenario plus recorded messages; CLI replay
  must match the viewer's checksums.
- Multi-unit selections need `groupMoveToPosition` formation/column paths; until they
  are ported, multi-unit orders are rejected with an explicit boundary.
- Retain the frozen legacy probes and movement/map scenarios.

## First reads

- `python3 tools/context.py`; PLAN milestone 4 and "Gameplay-first sequence"; D22.
- [VIEWER](VIEWER.md), [MOVEMENT](MOVEMENT.md), [OBJECTS](OBJECTS.md);
  `viewer/src/{main,playback,scene}.rs`, `sim/src/objects.rs` (messages).
- Original `GameMessage` creation in `CommandXlat.cpp`/`SelectionXlat.cpp` for the
  message shapes the ported dispatcher accepts. Resolve exact symbols first.

## Acceptance

- Headless scripted-input runs (`--headless-run` with an input script) produce the
  same messages and checksums as the exported scenario under `rsage sim run`.
- `python3 tools/verify.py --component viewer --profile artifacts/stock.json`, then
  `python3 tools/verify.py --full --profile artifacts/stock.json`.

## Visual review

The user accepted the command-path HUD/AI badges, physics-force demo and
locomotor-goal demo on 2026-10-11. Still pending user review: terrain primary blends
(`python3 tools/demo.py terrain`) and the static classification overlay
(`python3 tools/demo.py terrain --pathfind-grid`, also with
`--map 'maps/tournament island/tournament island.map'`).

Pending user review — original routes, move/stop/attack and routing around map
structures (agents must not launch windows, GPU checks, screenshots or graphical
demos; verification stays headless):

```bash
python3 tools/demo.py combat --build --scenario scenarios/ranger-move-route.json --paused
python3 tools/demo.py combat --scenario scenarios/ranger-move-route.json --pathfind-grid --paused
python3 tools/demo.py combat --scenario scenarios/ranger-move-attack.json --paused
python3 tools/demo.py combat --scenario scenarios/ranger-move-map.json --pathfind-grid --paused
```

Move route: Ranger 1 snaps half a unit onto its cell, walks north-east from 1 s,
turns east at the cliff band near (1216, 1134), faces its travel direction and stops
near Ranger 2 at about 55 s; with the overlay the path stays on green/amber cells.
Move/attack: Ranger 1 moves 1–10 s, stops, is ordered to attack at 11 s, walks to
about (1240, 950) and fires from about 18 s; Ranger 2 returns fire from 20 s and dies
at about 29.5 s. Map structures: buildings are not drawn, but their footprints show as
magenta cells; Ranger 1 heads north around both buildings from 1 s, turns down to its
goal past the second and stops at about 17 s. Walking animation is not ported (idle pose
slides). Keep these reviews pending until the user reports results.
