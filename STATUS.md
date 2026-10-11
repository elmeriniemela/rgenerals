# Current state highlevel overview

Target: stock Zero Hour 1.04 behavior, Rust/Linux first. Milestone 1's foundation
and milestone 2's scoped combat probes are available; full two-unit gameplay is
still incomplete. No stock executable has been run as an oracle.

| Available capability | Canonical scope and evidence |
|---|---|
| Verified VFS/BIG/INI, RNG/numeric/CRC primitives | [FOUNDATION](docs/FOUNDATION.md) |
| Weapon/body, attack-state and scheduled attack/duel probes | [COMBAT](docs/COMBAT.md), [ATTACK](docs/ATTACK.md), [SCHEDULER](docs/SCHEDULER.md) |
| Fixed positions and original 2D Ranger range queries | [GEOMETRY](docs/GEOMETRY.md) |
| Live shared-core scenarios; Ranger combat view on stock terrain | [VIEWER](docs/VIEWER.md) |
| Stock map heights and camera; untextured terrain | [TERRAIN](docs/TERRAIN.md) |
| Stock Ranger textures, base pose and per-actor idle/fire previews | [MODELS](docs/MODELS.md) |

Remaining gameplay dependencies: position lifecycle/movement, gameplay terrain/LOS,
normal attack commands/outer AI, full module lifecycle/sleep calculation and
original death/experience callbacks. Full draw-state selection, broader materials,
death animation and full map semantics remain open. See [PARITY](docs/PARITY.md) for coverage.

Next: [bounded task and user visual-review state](docs/NEXT.md).
Start with `python3 tools/context.py`; [PARITY](docs/PARITY.md) owns coverage.

From the repository root:

```bash
python3 tools/demo.py combat --scenario scenarios/ranger-range-boundary.json --paused
python3 tools/verify.py --component viewer   # headless development checks
python3 tools/verify.py --full --profile artifacts/stock.json
```

Release binaries are under `target/release/`; the local content profile is
`artifacts/stock.json`. Launch/build/report details: [WORKFLOW](docs/WORKFLOW.md).
