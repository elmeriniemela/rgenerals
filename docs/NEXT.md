# Next task: Attack approach/chase (closing step 4)

PLAN "Gameplay-first sequence" step 4 (D22). [STATUS](STATUS.md) indexes implemented
prerequisites; [PARITY](PARITY.md) owns coverage and feature-doc links.

## Outcome

Single-unit move orders now follow original routes ([MOVEMENT](MOVEMENT.md)). Next
acceptance: a Ranger ordered to attack an out-of-range enemy approaches through the
original attack path (AIAttackState approach/chase, `requestAttackPath`/
`computeAttackPath`, `findAttackPath`), reaches range and fires; then the two-unit
stock scenario selects, moves, stops and attacks through messages. Keep simulation
authoritative and independent of presentation, clocks and I/O.

## Active contract

- Reuse `route::Pathfinder`, `motion::Motion` and the pathfind queue. Port
  `findAttackPath` (attack-distance A* branch of `examineNeighboringCells`) and
  `findClosestPath` where the attack/approach states need them, with oracle vectors
  extending `tools/reference/route.py`.
- Port the AttackStateMachine approach/chase states that replace today's
  "attack: approach/chase not ported" boundary; preserve update order, sleeps and RNG.
- Keep explicit boundaries for multi-unit/formation moves, collisions/blocked
  recovery, obstacles, layers and animated grid water.
- Extend the shared object core; retain the seven frozen legacy probes. Document
  intentional changes to object fixtures separately from checksum schema changes.

## First reads

- `python3 tools/context.py`; PLAN "Gameplay-first sequence"; D22, D24 and D25.
- [MOVEMENT](MOVEMENT.md), [PATHFINDING](PATHFINDING.md#route-search),
  [ATTACK](ATTACK.md), [OBJECTS](OBJECTS.md); `sim/src/{ai,motion,route,attack}.rs`
  under crates/rsage-*.
- Original `AIStates.cpp`: AIAttackState, AttackStateMachine approach/chase states;
  `AIUpdate.cpp`: `requestAttackPath`, `computeAttackPath`; `AIPathfind.cpp`:
  `findAttackPath`, `findClosestPath`. Resolve exact symbols/line ranges first.

## Acceptance

- Source-derived attack-path/closest-path vectors; synthetic approach tests with
  clone lockstep; existing route/movement checks unchanged.
- Stock-data two-unit scenario: select, move, stop and attack through messages;
  positions change, range changes accordingly, and approach reaches fire.
- CLI/viewer agree every tick on positions, AI, conditions and checksums.
- `python3 tools/verify.py --component combat --profile artifacts/stock.json` during
  development, then `python3 tools/verify.py --full --profile artifacts/stock.json`.

## Visual review

The user accepted the command-path HUD/AI badges, physics-force demo and
locomotor-goal demo on 2026-10-11. Terrain/partition prerequisites need no repeat
review. Still pending user review: terrain primary blends
(`python3 tools/demo.py terrain`) and the static classification overlay
(`python3 tools/demo.py terrain --pathfind-grid`, also with
`--map 'maps/tournament island/tournament island.map'`).

New, pending user review — the original-route move order (agents must not launch
windows, GPU checks, screenshots or graphical demos; verification stays headless):

```bash
python3 tools/demo.py combat --build --scenario scenarios/ranger-move-route.json --paused
python3 tools/demo.py combat --scenario scenarios/ranger-move-route.json --pathfind-grid --paused
```

Look for Ranger 1 snapping half a unit onto its cell at start, walking north-east
from 1 second, turning east at the cliff band around (1216, 1134), facing its
direction of travel, and stopping near Ranger 2 at about 55 seconds. With the grid
overlay the path should stay on green/amber cells. Walking animation is not ported
(idle pose slides). Keep these reviews pending until the user reports results.
