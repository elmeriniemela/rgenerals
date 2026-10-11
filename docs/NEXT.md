# Next task: Map objects, waypoints, sides and teams (step 5)

PLAN "Gameplay-first sequence" step 5 (D22). [STATUS](STATUS.md) indexes implemented
prerequisites; [PARITY](PARITY.md) owns coverage and feature-doc links.

## Outcome

Step 4 closed: single-unit move orders follow original routes and attack orders
approach through `findAttackPath` ([MOVEMENT](MOVEMENT.md), [ATTACK](ATTACK.md)).
Next acceptance: load a stock map's `ObjectsList`, `SidesList` (players/teams) and
waypoints, and spawn its objects through the existing ThingFactory/object world in
the original GameLogic::startNewGame order, so a stock skirmish map starts with its
placed props/structures/units on the right teams. Keep simulation authoritative and
independent of presentation, clocks and I/O.

## Active contract

- Port the map-file readers for ObjectsList (MapObject dicts), SidesList (players,
  build lists, teams) and waypoint links as bounded readers like PolygonTriggers.
- Port startNewGame's object-creation loop order (bridges first, then other map
  objects), team assignment and object property application needed for placement;
  register obstacles only as far as the pathfinder needs (structure footprints may
  stay an explicit boundary if unported).
- Keep explicit boundaries for scripts, build lists, AI players and unported modules.
- Extend the shared object core; retain the seven frozen legacy probes and the
  movement scenarios.

## First reads

- `python3 tools/context.py`; PLAN "Gameplay-first sequence"; D22, D24 and D25.
- [OBJECTS](OBJECTS.md), [TERRAIN](TERRAIN.md), [PATHFINDING](PATHFINDING.md);
  `crates/rsage-assets/src/map{.rs,/polygons.rs}`, `rsage-scenario/src/{factory,lib}.rs`.
- Original `GameLogic.cpp::startNewGame`, `Common/MapObject.cpp`, `SidesList.cpp`,
  `WorldHeightMap.cpp` chunk parsers. Resolve exact symbols/line ranges first.

## Acceptance

- Synthetic map-chunk reader tests (versions, truncation, dict types) and installed
  stock-map inventories (object/side/team/waypoint counts and hashes).
- A stock skirmish map spawns its map objects in the original order; CLI/viewer
  agree every tick on positions and checksums.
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
