# Command-line tools

Commands run from the repository root. Content commands read the nearest
`assets/ZeroHour` and `assets/Generals` ([README](README.md)), with the mod given by
`--mod <folder or .big>` and the INI files of `assets/Overrides` over them
([GAME](GAME.md)). `--json` gives a machine-readable report.

| Command | Purpose |
|---|---|
| `rgenerals-cli assets list [prefix]` | Effective virtual files, their winning and shadowed sources |
| `rgenerals-cli assets definitions [--object <name>]` | Load every stock INI definition; one resolved thing template |
| `rgenerals-cli assets map <map> [--world]` | Decode a map's heights and chunk inventory; `--world` emits objects, sides, teams and waypoints |
| `rgenerals-cli assets scripts [file] [--full]` | Decode the skirmish AI scripts and the condition/action types each player uses; a `.map` path emits its sides, teams and script lists as JSON |
| `rgenerals-cli assets terrain <map> [--point X Y] [--ray X Y Z X Y Z]` | Logical ground height, normal, cliffs and terrain LOS |
| `rgenerals-cli assets pathfinding <map> [--point X Y] [--cells] [--route X Y X Y]` | Ground classification and the original route search for an infantry mover |
| `rgenerals-cli assets model <w3d>` | W3D hierarchy and static base pose |
| `rgenerals-cli assets animation <clip> [--model <w3d>] [--frame F]` | Sample a raw animation's pose |
| `rgenerals-cli sim factory [--frames N]` | Create every stock template in one world; ported and stub counts per module type |
| `rgenerals-cli sim run <scenario> [--notes]` | Run a scenario (an exported game client session) to its tick limit; `--notes` lists reached unported boundaries |
| `rgenerals [scenario] [--paused] [--export <file>]` | Play a scenario (`scenarios/skirmish-play*.json`), or without one open the [game shell](GAME.md#game-shell); keeps the latest session in `--export`. User only; controls in [GAME](GAME.md) |

`cargo build --profile profiling` keeps symbols for external profilers such as `perf`
and `samply` ([Frame cost](GAME.md#frame-cost)).
