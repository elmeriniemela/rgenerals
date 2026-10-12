# Next task: Idle auto-acquire and return fire (milestone 4)

PLAN milestone 4's sandbox has its command path: viewer clicks become original
GameMessages and sessions replay headlessly ([VIEWER](VIEWER.md#sandbox-input)).
[STATUS](STATUS.md) indexes prerequisites; [PARITY](PARITY.md) owns coverage.

## Outcome

Units fight back. Idle (and attacked) units acquire enemies the way the original
does: AIIdleState's periodic enemy scan, `AIUpdateInterface::getNextMoodTarget`/mood
timers, `PartitionManager` closest-enemy iteration within vision/weapon range, and
the retaliation path when damaged, entering AI_ATTACK_OBJECT with CMD_FROM_AI. In
`scenarios/ranger-sandbox.json` the user's Rangers return fire when the scripted
enemies attack. Keep RNG draws (mood delays) and update order literal.

## Active contract

- Port the idle-state auto-acquire scan and its timing/RNG, the target choice
  (closest/priority subset needed by Rangers) and damage retaliation.
- Explicit boundaries for stealth, garrisons, guard/hunt states and attack priority
  tables beyond the ported unit subset.
- Retain the frozen legacy probes; update pinned fixture CRCs only with evidence.

## First reads

- `python3 tools/context.py`; PLAN milestone 4; D22, D25 and D26.
- [ATTACK](ATTACK.md), [OBJECTS](OBJECTS.md), [PARTITION](PARTITION.md);
  `sim/src/{ai,objects,partition}.rs`.
- Original `AIStates.cpp` AIIdleState, `AIUpdate.cpp` mood/auto-acquire,
  `PartitionManager::getClosestObject*`, `ActiveBody`/`AIUpdate` damage notification.
  Resolve exact symbols first.

## Acceptance

- Source-derived oracle or synthetic vectors for target choice and timing; synthetic
  tests of an idle unit acquiring and retaliating.
- Sandbox: without user input both sides fight; CLI/viewer agreement and replay hold.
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
near Ranger 2 at about 55 s; with the overlay the path stays on green/amber cells.
Move/attack: Ranger 1 moves 1–10 s, stops, is ordered to attack at 11 s, walks to
about (1240, 950) and fires from about 18 s; Ranger 2 returns fire from 20 s and dies
at about 29.5 s. Map structures: buildings are not drawn, but their footprints show as
magenta cells; Ranger 1 heads north around both buildings from 1 s, turns down to its
goal past the second and stops at about 17 s. Walking animation is not ported (idle pose
slides). Sandbox: left-click a blue Ranger to select it, right-click ground to move
or an enemy to attack, X stops, P saves `artifacts/sessions/session.json` (replay with
`target/release/rsage --json sim run --profile artifacts/stock.json
artifacts/sessions/session.json`). At 15 s both enemies walk over and attack Ranger 1;
your Rangers do not return fire unless ordered (auto-acquire is the next task). Keep
these reviews pending until the user reports results.
