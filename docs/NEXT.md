# Next task: Structure footprints and map players (finishing step 5)

PLAN "Gameplay-first sequence" step 5 (D22). [STATUS](STATUS.md) indexes implemented
prerequisites; [PARITY](PARITY.md) owns coverage and feature-doc links.

## Outcome

Map world chunks are read and a stock map's ObjectsList spawns through
startNewGame's rules ([OBJECTS](OBJECTS.md#map-objects)). Next acceptance: spawned
structures become Pathfinder obstacles (`classifyObjectFootprint`/
`internal_classifyObjectFootprint`, obstacle cells, zone updates), so a Ranger ordered
across Tournament Desert routes around buildings; map sides/teams get original player
relationships (neutral/civilian vs scenario players) where movement and targeting
consult them. Keep simulation authoritative and independent of presentation.

## Active contract

- Port obstacle classification for immobile, non-small structures, including
  `setTypeAsObstacle`/`removeObstacle`, isObstaclePresent/fence handling in the
  ported predicates, and `updateZonesForModify`; extend the route oracle.
- Map Player relationships from sides (allies/enemies strings, neutral player) for
  the pathfinder's `Units::allies` and attack legality used by the ported subset.
- Keep explicit boundaries for scripts, bridges, map property effects and map
  object presentation (the viewer rejects map-object scenarios).
- Retain the seven frozen legacy probes and the movement scenarios.

## First reads

- `python3 tools/context.py`; PLAN "Gameplay-first sequence"; D22, D24 and D25.
- [OBJECTS](OBJECTS.md#map-objects), [PATHFINDING](PATHFINDING.md#route-search);
  `sim/src/{route,objects}.rs`, `scenario/src/map_objects.rs`, `tools/reference/route.py`.
- Original `AIPathfind.cpp`: `classifyObjectFootprint`, `internal_classifyObjectFootprint`
  (4117–4510), `PathfindCell::setTypeAsObstacle`/`removeObstacle`,
  `PathfindZoneManager::updateZonesForModify`; `Player.cpp`/`PlayerList.cpp`
  relationships. Resolve exact symbols/line ranges first.

## Acceptance

- Source-derived footprint/obstacle vectors and zone updates; synthetic tests of a
  unit routing around a structure.
- Tournament Desert with map objects: a Ranger's route avoids building footprints;
  CLI runs stay deterministic.
- `python3 tools/verify.py --component combat --profile artifacts/stock.json` during
  development, then `python3 tools/verify.py --full --profile artifacts/stock.json`.

## Visual review

The user accepted the command-path HUD/AI badges, physics-force demo and
locomotor-goal demo on 2026-10-11. Terrain/partition prerequisites need no repeat
review. Still pending user review: terrain primary blends
(`python3 tools/demo.py terrain`) and the static classification overlay
(`python3 tools/demo.py terrain --pathfind-grid`, also with
`--map 'maps/tournament island/tournament island.map'`).

Pending user review — original-route move and move/stop/attack (agents must not
launch windows, GPU checks, screenshots or graphical demos; verification stays
headless):

```bash
python3 tools/demo.py combat --build --scenario scenarios/ranger-move-route.json --paused
python3 tools/demo.py combat --scenario scenarios/ranger-move-route.json --pathfind-grid --paused
python3 tools/demo.py combat --scenario scenarios/ranger-move-attack.json --paused
```

Move route: Ranger 1 snaps half a unit onto its cell, walks north-east from 1 s,
turns east at the cliff band near (1216, 1134), faces its travel direction and stops
near Ranger 2 at about 55 s; with the overlay the path stays on green/amber cells.
Move/attack: Ranger 1 moves 1–10 s, stops, is ordered to attack at 11 s, walks to
about (1240, 950) and fires from about 18 s; Ranger 2 returns fire from 20 s and dies
at about 29.5 s. Walking animation is not ported (idle pose slides). Keep these
reviews pending until the user reports results.
