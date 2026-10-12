# Current state highlevel overview

Target: stock Zero Hour 1.04 behavior, Rust/Linux first. Milestone 1's foundation
and milestone 2's scoped combat probes are available; full two-unit gameplay is
still incomplete. No stock executable has been run as an oracle.

| Available capability | Canonical scope and evidence |
|---|---|
| Verified VFS/BIG/INI, RNG/numeric/CRC primitives | [FOUNDATION](FOUNDATION.md) |
| Weapon/body, attack-state and scheduled attack/duel probes | [COMBAT](COMBAT.md), [ATTACK](ATTACK.md), [SCHEDULER](SCHEDULER.md) |
| All stock INI definitions via generated original tables | [DEFINITIONS](DEFINITIONS.md) |
| Object factory for every stock template; module world with condition inputs | [OBJECTS](OBJECTS.md) |
| GameMessages, selections and idle/move/attack/dead AI subset | [OBJECTS](OBJECTS.md), [ATTACK](ATTACK.md) |
| Authoritative positions, partition coverage and original 2D Ranger range queries | [PARTITION](PARTITION.md), [GEOMETRY](GEOMETRY.md) |
| Ground force/friction/translation physics and visible force demo | [PHYSICS](PHYSICS.md) |
| Infantry turning/acceleration/braking controller and goal demo | [LOCOMOTOR](LOCOMOTOR.md) |
| Static ground classification, original route search, occupancy and structure obstacles | [PATHFINDING](PATHFINDING.md) |
| Single-unit move orders and attack approach along original routes | [MOVEMENT](MOVEMENT.md), [ATTACK](ATTACK.md) |
| Live shared-core scenarios; Ranger combat view; sandbox click commands | [VIEWER](VIEWER.md) |
| Logical ground height/normal/cliff/extent and terrain LOS provider | [GAMEPLAY_TERRAIN](GAMEPLAY_TERRAIN.md) |
| Stock map heights, base tiles, primary blends and camera | [TERRAIN](TERRAIN.md) |
| Stock Ranger textures, base pose and per-actor idle/fire previews | [MODELS](MODELS.md) |

Remaining gameplay dependencies: vehicle formations, collision response, grid water,
full targeting/outer AI, module lifecycle/sleep calculation and
original death/experience callbacks. Full draw-state selection, broader materials,
death animation and full map semantics remain open. See [PARITY](PARITY.md) for coverage.

Priority (D22): gameplay breadth before presentation. Terrain/model polish is
parked; definitions, object creation and the command path are available.
Step 5 closed: stock map objects spawn and their structures block routes. Milestone
4's sandbox has click commands with replayable sessions; idle infantry acquire enemies and return fire; infantry group moves are ported. Next: infantry death.

Next: [bounded task and user visual-review state](NEXT.md).
Executive overview: [project progress](progress.html).
Start with `python3 tools/context.py`; [PARITY](PARITY.md) owns coverage.

From the repository root:

```bash
python3 tools/demo.py combat --scenario scenarios/ranger-range-boundary.json --paused
python3 tools/verify.py --component viewer   # headless development checks
python3 tools/verify.py --full --profile artifacts/stock.json
```

Release binaries are under `target/release/`; the local content profile is
`artifacts/stock.json`. Launch/build/report details: [WORKFLOW](WORKFLOW.md).
