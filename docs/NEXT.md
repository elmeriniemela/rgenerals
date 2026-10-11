# Next task: Gameplay terrain and movement

PLAN "Gameplay-first sequence" step 4 (D22). The frame/command/outer-AI subset
is implemented; [OBJECTS](OBJECTS.md) owns its scope and checksum-v3 migration.
Full headless acceptance passed; evidence is linked from OBJECTS.

## Outcome

Port the original ground movement subsystem: gameplay terrain queries,
PartitionManager position lifecycle, Locomotor/PhysicsBehavior and Pathfinder,
then connect AI_MOVE_TO and attack approach/chase. Deliver the two-unit
move-and-attack acceptance scenario through the existing GameMessage path.
Keep simulation authoritative and independent of presentation, clocks and I/O.

## Active contract

- Trace original terrain height/surface/passability and map extent inputs before
  using display terrain as gameplay data. Decode only required stock map semantics.
- Port position registration/update/removal and collision/partition queries;
  preserve original arithmetic, widths, update order and RNG consumption.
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
- [OBJECTS](OBJECTS.md), [GEOMETRY](GEOMETRY.md), relevant gameplay inputs in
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

Pending user review of the command-path HUD and AI badges. Agents must not launch
windows, GPU checks, screenshots or graphical demos. After headless acceptance,
the user can run:

```bash
python3 tools/demo.py scenario --scenario scenarios/ranger-command-path.json --paused
python3 tools/demo.py combat --scenario scenarios/ranger-command-path.json --paused
```

Check the command list, selected tags, attack/move (holding)/idle/dead badges and
NOT PORTED YET notes. Movement currently holds at its explicit boundary.
Terrain primary blends also await user review: `python3 tools/demo.py terrain`.
Keep review pending until the user reports results. For the movement task, provide
its new manual demo command only after implementation and headless checks pass.
