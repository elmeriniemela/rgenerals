# rsage: plan

## Summary

Build a new Rust implementation targeting **stock Zero Hour 1.04 on Linux x86_64 first**. Reproduce original gameplay, balance, controls, content and player-noticeable quirks so it plays the same to a human player. Exact executable-level agreement (random streams, CRCs, original replay/save formats, mixed stock/rsage play) is not a goal (D32). Windows, macOS, standalone Generals, improvements, and bug fixes follow later.

## Architecture and compatibility policy

- Use the original Zero Hour source as the implementation reference. The stock game is the reference for how the game looks and feels, compared by user play-testing, not an exact-state oracle. Record known gameplay differences explicitly.
- Separate asset loading, deterministic simulation, and platform/presentation code. The client uses [wgpu](https://wgpu.rs/) and [winit](https://docs.rs/winit/latest/winit/).
- Expose simulation as a reusable Rust library shared by the graphical client and headless tests. Simulation must initialize and run without a window, GPU, audio device, or presentation assets. Keep gameplay data and logic dependencies explicit.
- Keep the original 30-tick simulation and object/update ordering. rsage must be deterministic with itself (same setup and commands give the same state across runs, builds and rsage clients) so rsage replays and rsage-only multiplayer work; matching the original's random streams, integer quirks and checksum format is not required. Keep simulation single-threaded initially and independent of rendering and wall-clock time.
- Use ordinary Rust floating point unless a difference would be noticeable to players. Keep simulation math deterministic across supported platforms (no platform libm in authoritative state).
- Optional instrumentation and profiling must not affect simulation state, command order, random streams, or gameplay decisions.
- Crate dependency direction: `rsage-cli` uses assets, compat, scenario and sim; `rsage-viewer` shares scenario and sim and alone links wgpu/winit, a window, GPU and playback clock. `rsage-sim` depends only on compat and Serde/JSON; no library below the hosts performs window, GPU, audio, clock or network work.
- Later: a deterministic controller interface (player-visible observations by default) and batch AI suites with seeds/seat swaps. Stock AI stays the compatibility baseline.
- Each milestone ships a runnable Linux build that reads the user's installation (never bundled content), the playable scenarios and a supported/partial/unavailable list in [STATUS](STATUS.md).

## Milestones

1. **Compatibility foundation** (done): workspace, BIG/VFS/profiles, INI, RNG and CRC primitives, CLI.
2. **Headless combat slice** (done): stock definitions, object factory, command path and combat (D22).
3. **Linux map explorer** (done for terrain heights, base tiles and primary blends).
4. **Interactive combat sandbox** (done for the documented USA subset).
5. **Base-building sandbox** (done for the documented USA subset).
6. **First complete skirmish** (active): users play USA against the stock USA AI on a supported stock map, with fog of war, victory conditions, its complete stock tech tree, and the essential command bar.
7. **Full skirmish roster:** users play all factions and generals with complete tech trees, upgrades, powers, and stock skirmish maps. Progressively complete original visuals, effects, UI, audio, and animation behavior, tracking remaining presentation gaps explicitly.
8. **Campaign and Challenge previews:** users first play one complete stock Zero Hour campaign mission, including objectives, scripts, briefings, and required audio/video. Expand to every Zero Hour campaign mission and Generals Challenge opponent.
9. **Persistence and multiplayer:** users save/resume games, watch rsage replays, and play LAN/direct-IP matches between rsage clients. Original save/replay formats and mixed stock/rsage multiplayer are out of scope (D32).
10. **Complete release:** users play the complete Zero Hour game with original presentation and gameplay. Require content coverage, rsage replay/save round trips, determinism across rsage clients, controlled visual comparisons and user play-testing against the stock game, with remaining gameplay differences resolved or documented.

Historical online-service replacements, WorldBuilder, and external utilities are deferred. The release goal is gameplay a human player cannot tell apart from the original, judged by play-testing alongside the stock game rather than executable state comparison.

## Milestone 6 sequence (D32)

Each step is a whole subsystem task:

1. Unified skirmish world: `PlayerTemplate` starting buildings/units and money, every
   ported module built by the factory and always running, no scenario feature flags.
2. Player/Team and ScriptEngine core for the stock skirmish scripts. It closes when
   the scripts the stock USA opening reaches run; later script types go to the step
   that owns their system.
3. Fog of war and shroud.
4. `AISkirmishPlayer` build lists and the USA stock AI.
5. Damage lifecycle and collision: status/subdual damage, the object helper modules,
   flammability, transition damage states and `SquishCollide`.
6. Command set shared by the AI and the player, then special powers (done).
7. The remaining USA tech tree (including runway jet sorties). Other factions' rosters
   belong to milestone 7.
8. Implementation exit: no reached stock-AI boundaries on Tournament Desert under
   active opposition, whole-skirmish player-victory and defeat tests, and headless
   fog acceptance. User play-testing against the stock game is follow-up work and
   does not block this exit; headless completion does not establish user-verified
   gameplay parity.
