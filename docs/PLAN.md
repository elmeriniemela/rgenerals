# rsage: plan

## Summary

A new Rust implementation of **stock Zero Hour 1.04, Linux x86_64 first**, that plays
the same to a human player: original gameplay, balance, controls, content and
player-noticeable quirks. Executable-level agreement (random streams, x87 rounding,
CRCs, original replay/save formats, mixed stock/rsage play) is not a goal (D32).
Windows, macOS, standalone Generals, improvements and bug fixes come later.
[STATUS](STATUS.md) says where the work stands; [NEXT](NEXT.md) holds the current task.

## Architecture

- **Reference:** the original Zero Hour source for rules, formulas, timings, update
  order and AI decisions; the stock game, by user play-testing, for look and feel.
  Known gameplay differences are recorded in the owning feature doc.
- **One authoritative core.** `rsage-sim` is the deterministic simulation: the
  original 30 Hz logic frame, object/module update order and sleepy-update heap,
  single-threaded, with no window, GPU, audio, clock, network or file I/O. It
  depends only on `rsage-compat` and Serde/JSON. It must be deterministic with
  itself (same setup and commands give the same state across runs, builds and rsage
  clients) for rsage replays and multiplayer; no platform libm in authoritative state.
- **Crates:** `rsage-compat` (RNG, CRC, numeric primitives), `rsage-assets` (profiles,
  BIG/VFS, INI, maps, scripts, W3D), `rsage-sim`, `rsage-scenario` (stock definitions
  into the object world, scenario loading, the host world facade), and the hosts
  `rsage-cli` (`rsage`) and `rsage-viewer`. Only the viewer links wgpu/winit, audio
  and a playback clock.
- **Stock data, literally interpreted:** INI FieldParse tables, module registries,
  enums and script templates are generated from the original source (D23); every
  stock template's modules are constructed, unported ones as explicit stubs (D24).
  Player and AI orders enter as GameMessages through the outer AI (D25).
- **Content:** the user's own installations, pinned by an explicit hashed profile
  (D2); no proprietary bytes in the repository, fixtures or releases.
- **Evidence:** stock-data gameplay tests in `rsage-scenario` (D35), source-derived
  vectors from extracted original routines, and synthetic tests; checks assert
  behavior, not checksum values (D28). `cargo test` is the only harness (D30).
  Profiling must never change simulation state or decisions.
- **Order of work:** gameplay breadth before presentation fidelity (D22), as whole
  subsystems through the active command path.

## Command-line tools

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

## Milestones

Each milestone is a runnable Linux build over the user's installation; [STATUS](STATUS.md)
says which is active and what remains of it.

1. **Compatibility foundation:** profiles, BIG/VFS, INI, RNG/CRC/numeric primitives
   and the `rsage` CLI.
2. **Headless combat:** stock definitions, the object factory, the command path and
   combat between stock units.
3. **Stock map terrain:** a stock map's terrain with its original tiles, blends,
   cliffs, lighting, water and props.
4. **Interactive combat sandbox:** select stock units, move them and fight.
5. **Base-building sandbox:** a construction unit, supplies, a base, production and
   an opponent.
6. **First complete skirmish:** USA against the stock USA AI on a supported stock map,
   with fog of war, victory conditions, its complete stock tech tree and the essential
   command bar.
7. **Full skirmish roster:** all factions and generals with complete tech trees,
   upgrades, powers and stock skirmish maps, plus the original visuals, effects, UI,
   audio and animation selection.
8. **Campaign and Challenge:** one complete Zero Hour campaign mission first
   (objectives, scripts, briefings, required audio/video), then every Zero Hour
   mission and Generals Challenge opponent.
9. **Persistence and multiplayer:** save/resume, rsage replays, and LAN/direct-IP
   matches between rsage clients. Requires a recorded setup and command stream that
   reproduces the same state across runs, builds and clients, and a deterministic
   controller interface for batch AI suites (seeds, seat swaps, aggregate results).
   Original save/replay formats and mixed stock/rsage multiplayer are out of scope (D32).
10. **Complete release:** the complete Zero Hour game with original presentation and
    gameplay: content coverage, rsage replay/save round trips, determinism across
    rsage clients, controlled visual comparisons and user play-testing against the
    stock game, with remaining gameplay differences resolved or documented.

Online-service replacements, WorldBuilder and external utilities are deferred. The
release goal is gameplay a human player cannot tell apart from the original, judged by
play-testing alongside the stock game rather than executable state comparison.

