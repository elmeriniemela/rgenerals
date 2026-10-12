# Next task: Group move commands (milestone 4)

PLAN milestone 4's sandbox has its command path: viewer clicks become original
GameMessages and sessions replay headlessly ([VIEWER](VIEWER.md#sandbox-input)).
[STATUS](STATUS.md) indexes prerequisites; [PARITY](PARITY.md) owns coverage.

## Outcome

Complete multi-unit ground move orders in the existing sandbox. Idle infantry
acquisition/return fire is connected; [ATTACK](ATTACK.md#idle-acquisition-and-return-fire)
owns timing, target choice, evidence and remaining targeting boundaries.

## Active contract

- Port AIGroup groupMoveToPosition for supported infantry groups, including
  per-member destinations, group path/column thresholds and gather/tighten rules.
- Keep original cell occupancy, update order and RNG; expose unsupported vehicle
  formations, bridges and collision response explicitly.
- Retain frozen legacy probes and the sandbox session/replay command path.

## First reads

- PLAN milestone 4, D22/D25/D26; MOVEMENT and SOURCE_INDEX ground move orders.
- Original AIGroup.cpp groupMoveToPosition, computeIndividualDestination,
  groupTightenToPosition and friend_computeGroundPath; resolve symbols first.
- `objects.rs` group_move_to_position and route/motion occupancy services.

## Acceptance

- Synthetic/source-derived group destination/order tests and stock sandbox group
  orders; CLI/viewer per-tick agreement and saved-session replay.
- `python3 tools/verify.py --full --profile artifacts/stock.json`.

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
python3 tools/demo.py combat --scenario scenarios/ranger-sandbox.json --paused
```

Move route: Ranger 1 snaps half a unit onto its cell, walks north-east from 1 s,
turns east at the cliff band near (1216, 1134), faces its travel direction and stops
near Ranger 2 at about 55 s, then both fire; with the overlay the path stays on green/amber cells.
Move/attack: Ranger 1 moves 1–10 s, stops, is ordered to attack at 11 s, walks to
about (1240, 950) and fires from about 18 s; Ranger 2 acquires Ranger 1 automatically and dies
at about 29.5 s. Map structures: buildings are not drawn, but their footprints show as
magenta cells; Ranger 1 heads north around both buildings from 1 s, turns down to its
goal past the second and stops at about 17 s. Moving Rangers now play the run clip
(speed-matched); still pending review. Sandbox: left-click a blue Ranger to select it, right-click ground to move
or an enemy to attack, X stops, P saves `artifacts/sessions/session.json` (replay with
`target/release/rsage --json sim run --profile artifacts/stock.json
artifacts/sessions/session.json`). At 15 s both enemies walk over and attack Ranger 1;
idle Rangers now acquire enemies in weapon range and return fire automatically.
Autonomous combat in the sandbox, route, force and locomotor scenarios is pending
user review. Keep these reviews pending until the user reports results.
