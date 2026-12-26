# Command-line tools

Commands run from the repository root. Content commands read the nearest
`assets/ZeroHour` and `assets/Generals` ([README](README.md)). `--json` gives a
machine-readable report.

| Command | Purpose |
|---|---|
| `rgenerals assets list [prefix]` | Effective virtual files, their winning and shadowed sources |
| `rgenerals assets definitions [--object <name>]` | Load every stock INI definition; one resolved thing template |
| `rgenerals assets map <map> [--world]` | Decode a map's heights and chunk inventory; `--world` emits objects, sides, teams and waypoints |
| `rgenerals assets scripts [file] [--full]` | Decode the skirmish AI scripts and the condition/action types each player uses; a `.map` path emits its sides, teams and script lists as JSON |
| `rgenerals assets terrain <map> [--point X Y] [--ray X Y Z X Y Z]` | Logical ground height, normal, cliffs and terrain LOS |
| `rgenerals assets pathfinding <map> [--point X Y] [--cells] [--route X Y X Y]` | Ground classification and the original route search for an infantry mover |
| `rgenerals assets model <w3d>` | W3D hierarchy and static base pose |
| `rgenerals assets animation <clip> [--model <w3d>] [--frame F]` | Sample a raw animation's pose |
| `rgenerals sim factory [--frames N]` | Create every stock template in one world; ported and stub counts per module type |
| `rgenerals sim run <scenario> [--notes]` | Run a scenario (an exported viewer session) to its tick limit; `--notes` lists reached unported boundaries |
| `rgenerals-viewer [scenario] [--paused] [--export <file>]` | Play a scenario (`scenarios/skirmish-play*.json`), or without one open the [game shell](VIEWER.md#game-shell); keeps the latest session in `--export`. User only; controls in [VIEWER](VIEWER.md) |

`cargo build --profile profiling` keeps symbols for external profilers such as `perf`
and `samply` ([Frame cost](VIEWER.md#frame-cost)).
