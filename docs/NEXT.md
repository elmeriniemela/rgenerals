# Next task: Ground locomotion and pathfinding (step 4 in progress)

PLAN "Gameplay-first sequence" step 4 (D22). The frame/command/outer-AI subset
is implemented; [OBJECTS](OBJECTS.md) owns its scope and checksum-v3 migration.
The logical ground terrain provider is now available; [GAMEPLAY_TERRAIN](GAMEPLAY_TERRAIN.md)
owns its scope/evidence. Position registration, deferred coverage and ordered overlap
candidates are available; [PARTITION](PARTITION.md) owns that scope. Locomotion,
collision callbacks and Pathfinder remain open.

## Outcome

Port the original ground movement subsystem using the logical terrain provider:
Locomotor/PhysicsBehavior, collision response and Pathfinder,
then connect AI_MOVE_TO and attack approach/chase. Deliver the two-unit
move-and-attack acceptance scenario through the existing GameMessage path.
Keep simulation authoritative and independent of presentation, clocks and I/O.

## Active contract

- Trace original terrain height/surface/passability and map extent inputs before
  using display terrain as gameplay data. Height/normal/cliff/extent/terrain-LOS
  queries are ported; water, surface types and full passability remain open.
- Consume the implemented position/partition lifecycle. Port narrow collision
  queries/response needed by movement; preserve arithmetic, widths, order and RNG.
- Generate repetitive locomotor/physics tables from original source. Port whole
  ground movement paths, not a constant-speed interpolation or fixture shortcut.
- Connect private move commands, move-state completion/stop and attack approach
  to locomotor/pathfinder results. Keep unported branches explicit.
- Extend the shared object core; retain the seven frozen legacy probes. Document
  intentional changes to object fixtures separately from checksum schema changes.
- Keep installations and reference source read-only. Generated reports belong
  in artifacts/, build/test outputs in target/. No proprietary fixture copies.

## First reads

- `python3 tools/context.py`; PLAN "Gameplay-first sequence"; D22, D24 and D25.
- [SOURCE_INDEX](SOURCE_INDEX.md): frame/command AI, scheduler and range rows.
- [GAMEPLAY_TERRAIN](GAMEPLAY_TERRAIN.md), [OBJECTS](OBJECTS.md),
  [GEOMETRY](GEOMETRY.md), [PARTITION](PARTITION.md), relevant gameplay inputs in
  [TERRAIN](TERRAIN.md); `sim/src/{ai,objects,scheduler}.rs` and
  `scenario/src/{factory,world}.rs` under crates/rsage-*.
- Original `AIUpdate.cpp`: `privateMoveToPosition`, `doLocomotor`, path/goal and
  final-position methods; `AIStates.cpp`: `AIMoveToState`, internal move and
  attack approach/chase states. Resolve exact symbols/line ranges before reading.
- Locate original PartitionManager, Locomotor, PhysicsBehavior, AIPathfind and
  TerrainLogic implementations through targeted source searches; add source-index
  anchors only when implemented scope establishes durable facts.

## Acceptance

- Synthetic/source-derived checks cover terrain inputs, position lifecycle,
  path/collision rules, acceleration/turn/stop/completion and sleep ordering.
  Use C++ oracles where arithmetic must match exactly.
- Stock-data two-unit scenario selects, moves, stops and attacks through messages;
  positions actually change, range changes accordingly, and approach reaches fire.
- CLI/viewer agree every tick on authoritative positions, AI, conditions and
  checksums; compare presentation preparation headlessly. Extend command-path
  regression expectations for intentional movement behavior changes.
- Use `python3 tools/verify.py --component combat --profile artifacts/stock.json`
  during development, then full acceptance once changes settle:
  `python3 tools/verify.py --full --profile artifacts/stock.json`.
- Update NEXT and PARITY; label evidence synthetic/source-derived/local integration.
  No stock executable oracle has run. Do not claim complete gameplay/runtime parity.

## Visual review

The user accepted the command-path HUD and AI badges on 2026-10-11. Agents must
not launch windows, GPU checks, screenshots or graphical demos. To revisit:

```bash
python3 tools/demo.py scenario --scenario scenarios/ranger-command-path.json --paused
python3 tools/demo.py combat --scenario scenarios/ranger-command-path.json --paused
```

Check the command list, selected tags, attack/move (holding)/idle/dead badges and
NOT PORTED YET notes. Movement currently holds at its explicit boundary.
Terrain primary blends also await user review: `python3 tools/demo.py terrain`.
Terrain/partition attachment adds no new visible behavior; no repeat visual review
is needed for these prerequisites. Commands still hold at the movement boundary.

For movement, provide its new manual demo only after headless checks pass;
keep that review pending until the user reports results.
