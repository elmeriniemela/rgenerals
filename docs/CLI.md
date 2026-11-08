# Command-line tools

Commands run from the repository root. Content commands use `--profile <file>`, else
the nearest `artifacts/stock.json` ([README](README.md) creates it). `--json` gives a
machine-readable report.

| Command | Purpose |
|---|---|
| `rsage assets audit --generals <dir> --zero-hour <dir> [--output <new file>]` | Inventory and hash both installations; `--output` writes a new content profile |
| `rsage assets list [prefix]` | Effective virtual files, their winning and shadowed sources |
| `rsage assets definitions [--object <name>]` | Load every stock INI definition; one resolved thing template |
| `rsage assets map <map> [--world]` | Decode a map's heights and chunk inventory; `--world` emits objects, sides, teams and waypoints |
| `rsage assets scripts [file] [--full]` | Decode the skirmish AI scripts and the condition/action types each player uses |
| `rsage assets terrain <map> [--point X Y] [--ray X Y Z X Y Z]` | Logical ground height, normal, cliffs and terrain LOS |
| `rsage assets pathfinding <map> [--point X Y] [--cells] [--route X Y X Y]` | Ground classification and the original route search for an infantry mover |
| `rsage assets model <w3d>` | W3D hierarchy and static base pose |
| `rsage assets animation <clip> [--model <w3d>] [--frame F]` | Sample a raw animation's pose |
| `rsage sim factory [--frames N]` | Create every stock template in one world; ported and stub counts per module type |
| `rsage sim run <scenario> [--notes]` | Run a scenario (an exported viewer session) to its tick limit; `--notes` lists reached unported boundaries |
| `rsage-viewer <scenario> [--paused] [--export <file>]` | Play a scenario (`scenarios/skirmish-play*.json`); P exports the session. User only; controls in [VIEWER](VIEWER.md) |
| `python3 tools/ini_tables.py`, `script_tables.py`, `damage_types.py` | Regenerate the committed Rust tables from the original source (`--check` on the first two fails if stale) |
| `python3 tools/<name>.py --check` | Build an extracted original routine into `target/reference/` and compare it with its committed vectors under `tools/` (`generate.py` covers the RNG/CRC/INI primitives) |

`cargo build --profile profiling` keeps symbols for external profilers such as `perf`.
