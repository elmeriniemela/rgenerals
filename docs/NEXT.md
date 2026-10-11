# Next task: Ground locomotion and pathfinding (step 4 in progress)

PLAN "Gameplay-first sequence" step 4 (D22). The frame/command/outer-AI subset
is implemented; [OBJECTS](OBJECTS.md) owns its scope and checksum-v3 migration.
The logical ground terrain provider is now available; [GAMEPLAY_TERRAIN](GAMEPLAY_TERRAIN.md)
owns its scope/evidence. Position registration, deferred coverage and ordered overlap
candidates are available; [PARTITION](PARTITION.md) owns that scope.
[PHYSICS](PHYSICS.md) owns force/friction/translation; [LOCOMOTOR](LOCOMOTOR.md)
owns the infantry controller and diagnostic goals. [PATHFINDING](PATHFINDING.md)
owns static ground classification/polygon water. Pathfinder search, normal movement
orders, collision callbacks and full locomotor lifecycle remain open.

## Outcome

Next acceptance: select a stock Ranger, issue an ordinary move GameMessage, follow
an original terrain-valid route, then stop/complete through the normal AI path.
Include necessary search/route, locomotor lifecycle and collision prerequisites;
keep unsupported branches explicit. Reuse the current combat demo and diagnostics;
defer new overlays and presentation work. Then close step 4 with attack approach/chase
and the two-unit move-and-attack scenario. Keep simulation authoritative and
independent of presentation, clocks and I/O.

## Active contract

- Trace original terrain height/surface/passability and map extent inputs before
  using display terrain as gameplay data. Height/normal/cliff/extent/terrain-LOS
  queries and static polygon water/surface classification are ported; grid water,
  occupancy/layers/zones and full route passability remain open.
- Consume the implemented position/partition lifecycle. Port narrow collision
  queries/response needed by movement; preserve arithmetic, widths, order and RNG.
- Use the implemented PhysicsBehavior force path; extend explicit unsupported
  collision/fall callbacks as needed. Generate tables from original source. Port whole
  ground movement paths, not a constant-speed interpolation or fixture shortcut.
- Integrate normal locomotor creation/RNG timing and damage/status inputs.
  Connect private move commands, move-state completion/stop and attack approach
  to locomotor/pathfinder results. Keep unported branches explicit.
- Extend the shared object core; retain the seven frozen legacy probes. Document
  intentional changes to object fixtures separately from checksum schema changes.
- Keep installations and reference source read-only. Generated reports belong
  in artifacts/, build/test outputs in target/. No proprietary fixture copies.

Start with original ground Pathfinder search/route lifecycle, then connect it to
normal move orders within the active outcome. Retain explicit boundaries for object
occupancy, layers and animated grid water until their original providers are ported.

## First reads

- `python3 tools/context.py`; PLAN "Gameplay-first sequence"; D22, D24 and D25.
- [SOURCE_INDEX](SOURCE_INDEX.md): frame/command AI, scheduler and range rows.
- [GAMEPLAY_TERRAIN](GAMEPLAY_TERRAIN.md), [OBJECTS](OBJECTS.md),
  [GEOMETRY](GEOMETRY.md), [PARTITION](PARTITION.md), [PHYSICS](PHYSICS.md),
  [LOCOMOTOR](LOCOMOTOR.md), [PATHFINDING](PATHFINDING.md); inputs in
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

The user accepted the command-path HUD/AI badges, physics-force demo and
locomotor-goal demo on 2026-10-11. Terrain/partition prerequisites need no repeat
review. Terrain primary blends still await user review: `python3 tools/demo.py terrain`.

The new static classification overlay has pending user visual review. Agents must
not launch windows, GPU checks, screenshots or graphical demos; verification stays
headless. Use either map preview, or add `--pathfind-grid` to the accepted combat demo:

```bash
python3 tools/demo.py terrain --pathfind-grid
python3 tools/demo.py terrain --pathfind-grid --map 'maps/tournament island/tournament island.map'
python3 tools/demo.py combat --scenario scenarios/ranger-locomotor-goals.json --pathfind-grid --paused
```

Look for green ground, red expanded cliffs, amber pinched margins and blue polygon
water on Tournament Island. Outside the maximum pathfind extent remains textured.
The legend states polygon water only/no routes. Locomotor goals still move as in
the accepted demo; route search, collision and ordinary move orders remain unported.
Keep this overlay review pending until the user reports results.
