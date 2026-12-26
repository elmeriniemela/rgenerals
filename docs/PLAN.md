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
  order, AI decisions and look and feel; stock data for content.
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
- **Content:** the user's own installations in `assets/ZeroHour` and
  `assets/Generals`; no proprietary bytes in the repository, fixtures or releases.
- **Evidence:** stock-data gameplay tests in `rsage-scenario` (D35), synthetic tests
  and rsage's own pinned determinism (D37); checks assert behavior, not checksum
  values (D28). `cargo test` is the only harness (D30).
  Profiling must never change simulation state or decisions.
- **Order of work:** gameplay breadth before presentation fidelity, then depth inside
  ported modules (D22), through the active command path.

## Milestones

Each milestone is a runnable Linux build over the user's installation; [STATUS](STATUS.md)
says which is active and what remains of it. A milestone closes only when its
installed tests reach no unlisted boundary.

1. **Compatibility foundation:** profiles, BIG/VFS, INI, RNG/CRC/numeric primitives
   and the `rsage` CLI.
2. **Headless combat:** stock definitions, the object factory, the command path and
   combat between stock units.
3. **Stock map terrain:** folded into 7c, whose presentation-gap inventory owns the
   remaining terrain rendering.
4. **Interactive combat sandbox:** select stock units, move them and fight.
5. **Base-building sandbox:** a construction unit, supplies, a base, production and
   an opponent.
6. **First complete skirmish:** USA against the stock USA AI on a supported stock map,
   with fog of war, victory conditions, its complete stock tech tree and the essential
   command bar. The tech tree requires every FactionAmerica command-set button
   (build, train, upgrade, science, power) to work without a stub-backed or boundary
   path; gameplay tests must also cover behavior and lifecycle limits recorded in the
   owning feature docs.
   Closed. Gaps left for other maps and the shell move on:
   bridge destruction and repair ([TERRAIN](TERRAIN.md#bridges)), other maps'
   BoneFX ([VIEWER](VIEWER.md#particles)) and rendering
   ([TERRAIN](TERRAIN.md#remaining-scope)) to 7b; the shell map, tooltips, chat and
   user maps ([VIEWER](VIEWER.md#game-shell)) to 7c.
7. **Full skirmish roster**, in three parts:
   - **7a, gameplay:** all factions and generals with complete tech trees, upgrades,
     powers and their stock AI on Tournament Desert. `skirmish::faction_tech_tree_backlogs`
     lists each faction's reachable unported modules and definitions, most-reached
     first; a faction is done when its list is empty and installed tests pin its stock
     AI's landmarks (first structures, first team, first attack wave) in tick windows
     derived from its scripts, `AIData.ini` and build list, not from rsage's own
     runs. Entry criterion: combat
     definitions (weapon sets, turrets, bodies) come from the original modules, with
     no template-name special cases and load failures reported as boundaries.
     From 7a on, world state serializes and a recorded command stream replays to the
     same state in a fresh process (brought forward from milestone 9).
   - **7b, maps:** bridges, grid water, railroads and the stock skirmish map list.
     Done when the installed `skirmish::map_backlogs` (what loading each stock map
     reaches unported) and `skirmish::map_match_backlogs` (two stock AIs playing each
     official map) lists are empty.
   - **7c, presentation:** the original visuals, effects, UI, audio and animation
     selection, including the stock map terrain of milestone 3. An installed inventory
     lists the client modules, FX, particle features, W3D chunk kinds and WND gadgets
     that stock content reaches without a port, ranked by how many templates, FX
     lists, particle systems, models and layouts reach each; 7c is done when the list
     is empty.
8. **Campaign and Challenge:** one complete Zero Hour campaign mission first
   (objectives, scripts, briefings, required audio/video), then every Zero Hour
   mission and Generals Challenge opponent. A mission is complete when its line in
   the installed `mission_backlogs` list is empty: loading it with its own sides
   reaches no unported script, module or boundary.
9. **Persistence and multiplayer:** save/resume and rsage replays (done), and
   LAN/direct-IP matches between rsage clients. The lockstep network core is done
   ([NETWORK](NETWORK.md)): rsage peers exchange frame-delayed GameMessages and
   compare per-frame checksums, checked headlessly by installed tests. Builds on 7a's state serialization and
   cross-process replay check; requires a recorded setup and command stream that
   reproduces the same state across runs, builds and clients, and a deterministic
   controller interface for batch AI suites (seeds, seat swaps, aggregate results).
   Original save/replay formats and mixed stock/rsage multiplayer are out of scope (D32).
10. **Complete release:** the complete Zero Hour game with original presentation and
    gameplay. The reach inventories of 7a to 8 only show that stock content touches no
    unported module; milestone 10 measures depth inside ported modules. The installed
    `module_field_backlogs` inventory lists the INI fields stock data sets that no port
    reads, ranked by how many templates set them; it builds the object factory only and
    runs no simulation. Milestone 10 is done when that list is empty, apart from fields
    the original source never reads (each exempt entry cites the source), and the user
    has compared the viewer against the original game on a checklist of screens and
    effects ([VIEWER](VIEWER.md#user-visual-verification)).

Online-service replacements, WorldBuilder and external utilities are deferred. The
release goal is gameplay a human player cannot tell apart from the original, judged
against the original source's rules and stock data rather than executable state
comparison.
