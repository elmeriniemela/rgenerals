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
| Stock Ranger textures, base pose and explicit idle-clip playback | [MODELS](docs/MODELS.md) |

Remaining gameplay dependencies: position lifecycle/movement, gameplay terrain/LOS,
normal attack commands/outer AI, full module lifecycle/sleep calculation and
original death/experience callbacks. Draw-state selection, broader materials, fire/death animation
and full map semantics remain open. See [PARITY](docs/PARITY.md) for coverage.

Next: Start with [the bounded task and acceptance contract](docs/NEXT.md); read only its linked
source/code sections. Keep temporary placement explicit and preserve every probe
checksum. AI verification is headless only. The user accepted the combat and fixed-position
range and textured views; visual verification of the new idle animation is pending. No current implementation blocker is recorded.

From the repository root:

```bash
python3 tools/demo.py combat --scenario scenarios/ranger-range-boundary.json --paused
python3 tools/verify.py --component viewer   # headless development checks
python3 tools/verify.py --full --profile artifacts/stock.json
```

Release binaries are under `target/release/`; the local content profile is
`artifacts/stock.json`. Launch/build/report details: [WORKFLOW](docs/WORKFLOW.md).
