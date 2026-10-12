# Next task: Infantry death lifecycle (milestone 4)

Milestone 4's sandbox has click commands, replayable sessions, idle acquisition and
infantry group moves ([MOVEMENT](MOVEMENT.md#infantry-group-orders)). [STATUS](STATUS.md)
indexes prerequisites; [PARITY](PARITY.md) owns coverage.

## Outcome

Killed Rangers die as in the original instead of lingering at health zero: the
body's death notification runs the template's die modules (the stock Ranger's
SlowDeathBehavior/death types, DYING model condition, sink/destroy timing) and the
object is destroyed, leaving selections, groups, pathfinder occupancy and attack
targets consistently. The viewer shows the DYING clip until removal.

## Active contract

- Port ActiveBody death notification, onDie dispatch with DieMuxData filtering,
  and the die/update modules the stock Ranger uses; other die modules stay explicit
  boundaries. Keep update order and RNG draws literal.
- Destruction goes through the existing destroy path (partition, pathfinder,
  scheduler) at the original frame.
- Retain frozen legacy probes; checks assert behavior, not checksum values (D28).

## First reads

- `python3 tools/context.py`; PLAN milestone 4; D22, D24, D25, D28.
- [SCHEDULER](SCHEDULER.md), [OBJECTS](OBJECTS.md); `sim/src/objects.rs` destroy and
  death handling; the Ranger's Body/Die/Update modules via
  `rsage assets definitions --object AmericaInfantryRanger`.
- Original `ActiveBody.cpp` (death), `Object.cpp` onDie, `SlowDeathBehavior.cpp`,
  `DieModule.cpp`; resolve symbols first.

## Acceptance

- Source-derived timing/RNG vectors for the ported die/update modules; synthetic
  death/destruction tests; sandbox and duel scenarios remove the dead.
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
python3 tools/demo.py combat --scenario scenarios/ranger-group-move.json --paused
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
user review. Group move: three Rangers gather at 1 s, march in columns from 10 s around the
cliff band and stop near (1900, 1600) at about 68 s; in the sandbox Shift-left-click
adds to the selection. Keep these reviews pending until the user reports results.
