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
- Iterate with `python3 tools/verify.py --component combat --profile artifacts/stock.json`;
  run `python3 tools/verify.py --full --profile artifacts/stock.json` once before commit.

## Visual review

Accepted by the user on 2026-10-11: command-path HUD/AI badges, physics-force demo,
locomotor-goal demo. Pending user review (agents never launch these):

```bash
python3 tools/demo.py terrain                    # primary blends
python3 tools/demo.py terrain --pathfind-grid    # classification; also --map 'maps/tournament island/tournament island.map'
python3 tools/demo.py combat --build --scenario scenarios/ranger-move-route.json --paused  # route around cliffs, run clip
python3 tools/demo.py combat --scenario scenarios/ranger-move-route.json --pathfind-grid --paused
python3 tools/demo.py combat --scenario scenarios/ranger-move-attack.json --paused  # move, stop, approach and fire
python3 tools/demo.py combat --scenario scenarios/ranger-move-map.json --pathfind-grid --paused  # route around magenta footprints
python3 tools/demo.py combat --scenario scenarios/ranger-sandbox.json --paused  # clicks, X stops, P saves a session
python3 tools/demo.py combat --scenario scenarios/ranger-group-move.json --paused  # three Rangers march in columns
```

Also pending: autonomous return fire in the sandbox, route, force and locomotor
scenarios. Sandbox controls and session replay are in [VIEWER](VIEWER.md); expected
behaviour per scenario is in [MOVEMENT](MOVEMENT.md) and [ATTACK](ATTACK.md).
