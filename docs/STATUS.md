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
| Fixed positions and original 2D Ranger range queries | [GEOMETRY](GEOMETRY.md) |
| Live shared-core scenarios; Ranger combat view on stock terrain | [VIEWER](VIEWER.md) |
| Stock map heights, base tiles, primary blends and camera | [TERRAIN](TERRAIN.md) |
| Stock Ranger textures, base pose and per-actor idle/fire previews | [MODELS](MODELS.md) |

Remaining gameplay dependencies: position lifecycle/movement, gameplay terrain/LOS,
normal attack commands/outer AI, full module lifecycle/sleep calculation and
original death/experience callbacks. Full draw-state selection, broader materials,
death animation and full map semantics remain open. See [PARITY](PARITY.md) for coverage.

Priority (D22): gameplay breadth before presentation. Terrain/model polish is
parked; definitions load and every stock object can be created. Next is the frame loop and command path.

Next: [bounded task and user visual-review state](NEXT.md).
Start with `python3 tools/context.py`; [PARITY](PARITY.md) owns coverage.

From the repository root:

```bash
python3 tools/demo.py combat --scenario scenarios/ranger-range-boundary.json --paused
python3 tools/verify.py --component viewer   # headless development checks
python3 tools/verify.py --full --profile artifacts/stock.json
```

Release binaries are under `target/release/`; the local content profile is
`artifacts/stock.json`. Launch/build/report details: [WORKFLOW](WORKFLOW.md).
