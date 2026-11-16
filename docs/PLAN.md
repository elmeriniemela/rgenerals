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
  clients) for rsage replays and multiplayer; no platform libm in authoritative state:
  transcendental functions (`sin`, `cos`, `atan2`, `acos`, `asin`) come from
  `rsage-compat::numeric`, never the std `f32`/`f64` methods.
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
- **Evidence:** stock-data gameplay tests in `rsage-scenario` (D35), synthetic tests
  and rsage's own pinned determinism (D37); checks assert behavior, not checksum
  values (D28). `cargo test` is the only harness (D30).
  Profiling must never change simulation state or decisions.
- **Order of work:** gameplay breadth before presentation fidelity (D22), through
  the active command path.

## Milestones

Each milestone is a runnable Linux build over the user's installation; [STATUS](STATUS.md)
says which is active and what remains of it. A milestone closes only when its
installed tests reach no unlisted boundary.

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
   command bar. The tech tree requires every FactionAmerica command-set button
   (build, train, upgrade, science, power) to work without a stub-backed or boundary
   path. `skirmish::usa_tech_tree_unported_modules` checks the reachable module
   inventory; gameplay tests must also cover behavior and lifecycle limits recorded
   in the owning feature docs.
   **Active priority:** stay with USA versus the stock USA AI on Tournament Desert
   and close its remaining presentation checklist in [NEXT](NEXT.md): upgrade
   sub-object visibility, animation power/disabled pauses, frozen fog poses,
   transport/parachute/freefall draw conditions, skirmish difficulty and lobby
   alliances, plus differences the user reports from play-testing (D32). The
   milestone closes when that list is empty and the user signs off after
   play-testing; milestone 7a starts then.
7. **Full skirmish roster**, in three parts:
   - **7a, gameplay:** all factions and generals with complete tech trees, upgrades,
     powers and their stock AI on Tournament Desert. Entry criterion: combat
     definitions (weapon sets, turrets, bodies) come from the original modules, with
     no template-name special cases and load failures reported as boundaries.
     From 7a on, world state serializes and a recorded command stream replays to the
     same state in a fresh process (brought forward from milestone 9).
   - **7b, maps:** bridges, grid water, railroads and the stock skirmish map list.
   - **7c, presentation:** the original visuals, effects, UI, audio and animation
     selection.
8. **Campaign and Challenge:** one complete Zero Hour campaign mission first
   (objectives, scripts, briefings, required audio/video), then every Zero Hour
   mission and Generals Challenge opponent.
9. **Persistence and multiplayer:** save/resume, rsage replays, and LAN/direct-IP
   matches between rsage clients. Builds on 7a's state serialization and
   cross-process replay check; requires a recorded setup and command stream that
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
