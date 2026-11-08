# rsage: Zero Hour compatibility foundation

## Summary

Build a new Rust implementation targeting **stock Zero Hour 1.04 on Linux x86_64 first**. Reproduce original gameplay, balance, controls, content and player-noticeable quirks so it plays the same to a human player. Exact executable-level agreement (random streams, CRCs, original replay/save formats, mixed stock/rsage play) is not a goal (D32). Windows, macOS, standalone Generals, improvements, and bug fixes follow later.

The first milestone delivers a headless asset and compatibility toolkit. Bring forward a live Linux scenario viewer alongside the unfinished headless combat slice, then add original stock-map terrain and cumulative interactive demos leading to full feature parity.

## Architecture and compatibility policy

- Use the original Zero Hour source as the implementation reference. The stock game is the reference for how the game looks and feels, compared by user play-testing, not an exact-state oracle. Record known gameplay differences explicitly.
- Separate asset loading, deterministic simulation, and platform/presentation code. The eventual client uses [wgpu](https://wgpu.rs/) and [winit](https://docs.rs/winit/latest/winit/).
- Expose simulation as a reusable Rust library shared by the graphical client and a headless scenario runner. Simulation must initialize and run without a window, GPU, audio device, or presentation assets. Keep gameplay data and logic dependencies explicit.
- Keep the original 30-tick simulation and object/update ordering. rsage must be deterministic with itself (same setup and commands give the same state across runs, builds and rsage clients) so rsage replays and rsage-only multiplayer work; matching the original's random streams, integer quirks and checksum format is not required. Keep simulation single-threaded initially and independent of rendering and wall-clock time.
- Use ordinary Rust floating point unless a difference would be noticeable to players. Keep simulation math deterministic across supported platforms (no platform libm in authoritative state).
- Make performance observable through optional instrumentation at subsystem boundaries and optimized builds usable by external profilers. Profiling must not affect simulation state, command order, random streams, or gameplay decisions.
- Crate dependency direction: `rsage-cli` uses assets, compat, scenario and sim; `rsage-viewer` shares scenario and sim and alone links wgpu/winit, a window, GPU and playback clock. `rsage-sim` depends only on compat and Serde/JSON; no library below the hosts performs window, GPU, audio, clock or network work.

## Headless scenarios and AI evaluation

- Versioned JSON scenarios (map, content fingerprint, seed, players, tick-indexed commands, assertions, tick limit) run headlessly and in the viewer through the same `World::step`; unsupported features are rejected, not approximated.
- Record setup and every accepted command so failures replay without rerunning bots. Later: a deterministic controller interface (player-visible observations by default), batch suites with seeds/seat swaps and aggregate results. Stock AI stays the compatibility baseline.

## Performance profiling and benchmarks

- Optional coarse timing spans and `sim bench` repeats stay outside authoritative state. Add detailed tracing, percentile reports and GPU timing only when an investigation needs them.

## User-facing progress and demo releases

- Each milestone ships a runnable Linux build that reads the user's installation (never bundled content), ready-made scenarios and a supported/partial/unavailable list in [STATUS](STATUS.md). Demos use production loaders and the shared simulation; the viewer is a live host checked per tick against the CLI, not a separate implementation.

## Milestone 1: compatibility foundation

**Workspace and tooling**

- Create a pinned Rust workspace with `rsage-assets`, `rsage-compat`, and a headless `rsage` CLI. Commit the dependency lockfile.
- Add Linux CI, setup instructions, architectural notes, and a compatibility checklist linking implemented behavior to reference source and evidence.
- Establish the implementation instructions, status file, source index, and decision log described above, plus the first headless scenario's acceptance contract.
- Establish the optimized profiling build and document the instrumentation boundaries and Linux sampling workflow. Add timing spans incrementally as subsystems are implemented; simulation benchmarks arrive with the first scenario runner.
- Document the simulation/controller boundaries and the minimum scenario/result contracts needed for the first slice. Extend the versioned contracts as later capabilities become available; executable scenario running arrives with the simulation milestone.
- Document Rust and Wine setup, using the installed dependencies and a pinned project toolchain.

**Asset access and baseline**

- Implement bounded, read-only BIGF archive indexing and entry access, including the format's mixed byte order.
- Implement a virtual filesystem with original case-insensitive lookup, slash handling, archive ordering, loose-file precedence, and Zero Hour/Generals fallback behavior.
- Add explicit installation profiles listing permitted archives and loose files. Reproduce precedence within the selected profile; exclude unlisted mod files from stock comparisons.
- Inventory the supplied clean installations without changing them; record their provenance and hashes before using them as the reference. A local hash inventory alone does not establish stock authenticity.
- Return asset provenance with lookups so overridden files and their winning sources are inspectable.

**INI and deterministic primitives**

- Implement original INI line processing and tokenization, with source locations, comments, delimiters, and numeric conversions verified against reference routines. Defer complete game-definition schemas.
- Translate the original random generator, seed initialization, independent logic/client/audio streams, range behavior, CRC routines, and snapshot checksum accumulator using explicit integer widths and wrapping.
- Establish numeric reference vectors for random floating-point results and float-to-integer conversions. Resolve mismatches before using these operations in simulation.
- Label test evidence as synthetic, source-derived, or stock-executable verified. Production engine code remains Rust; isolated C++ reference programs are test tools only.

**CLI interfaces**

- `rsage assets audit --generals <dir> --zero-hour <dir>`: report archives, hashes, overrides, missing data, and baseline verification status.
- `rsage assets list|read --profile <manifest> ...`: inspect effective virtual files and their provenance.
- `rsage compat verify`: run primitive reference-vector comparisons and report the first mismatch.
- Support human-readable and JSON reports. Generated manifests and reports use explicit output locations outside the game installations.

## Verification and acceptance

- Test archive bounds, truncated directories, invalid offsets, duplicate paths, and conflicting filenames using synthetic fixtures.
- Verify virtual filesystem ordering, case handling, loose overrides, and Zero Hour fallback against source-derived expectations.
- Compare INI tokenization, random sequences, seed states, integer overflow, and checksum byte handling with independent reference programs.
- Require identical primitive results in debug and release builds, including independence between random streams.
- Run local integration checks against both supplied installation roots; keep proprietary game files out of new fixtures and CI artifacts.
- Milestone acceptance requires a working Linux CLI, passing automated checks, useful installation diagnostics, and explicit reporting of every unverified compatibility claim.
- For the first headless gameplay slice, load two stock unit definitions and the required weapon/armor data, place the units on a controlled scenario terrain, issue an attack through normal command processing, and advance a fixed tick count. Verify firing cadence, damage, health, and death against reference expectations; rerun the recorded setup and commands to reproduce the same state/checksums. Identify any synthetic setup and unimplemented behavior explicitly.
- As simulation capabilities arrive, require identical checksums for the same initial state and recorded commands across repeated runs, debug/release builds, and serial/parallel batches. Once the graphical client exists, require agreement between graphical and headless runs. Verify that diagnostics and rendering do not change simulation random states or outcomes.
- Add scenario tests for movement, targeting, combat, resource collection, construction, fog-of-war observations, invalid commands, victory, and tick-limit termination as those systems become available. Verify that a captured bot match can be reproduced from its initial state and recorded commands, and that experimental controller runs cannot be mistaken for stock compatibility evidence.
- Verify that enabling profiling preserves command traces, random states, and simulation checksums, and that profiling/release builds agree. Check benchmark repeatability and report completeness; keep timing thresholds separate from functional correctness tests.
- Require the runnable build, ready-made starting point, feature/parity checklist, and reproducibility artifacts appropriate to each milestone. For graphical demos, agents verify code/data headlessly and provide Linux launch/interaction commands for the user. User visual verification remains a separate, explicitly pending step.

## Subsequent milestones and release gate

2. **Headless combat slice (in progress):** users run a supplied two-unit scenario and inspect its outcome, trace, and benchmark report. Implement the minimum required stock game-definition readers, command processing, and deterministic combat with reference comparisons. It closes on stock-data scenarios whose firing cadence, damage and death follow the original data and rules; no executable oracle is required (D32).
2a. **Live scenario preview (brought forward):** users watch the same CLI scenarios in a wgpu/winit window, pause, step, restart and change playback speed. Initially show diagnostic actor symbols, health, attacks and progress; preserve per-tick CLI/viewer checksum agreement. Keep this client available as simulation features grow.
3. **Linux map explorer (alongside combat work):** users open a documented stock map and pan/zoom over its terrain. Extend the early client with original map loading before full headless combat acceptance. Start with terrain geometry; add textures, water, buildings, and props incrementally using production readers, without waiting for the full renderer.
4. **Interactive combat sandbox (delivered for the documented USA subset):** users select stock units, issue movement and attack commands, and watch combat in a ready-made scenario. Add the required W3D/texture/animation support and terrain/pathfinding behavior. Run the same scenario headlessly to verify simulation agreement; introduce controller interfaces and batch evaluation as their dependencies become available.
5. **Base-building sandbox (delivered for the documented USA subset):** users start with a construction unit, collect supplies, build a base, produce units, and fight an opponent. Initially support USA with a documented subset of its stock tech tree. Add economy/construction scenarios and benchmark workloads; keep the scripted opponent explicitly distinct from stock AI.
6. **First complete skirmish:** users play USA against the stock USA AI on a supported stock map, with fog of war, victory conditions, its complete stock tech tree, and the essential command bar. Validate original AI behavior and scripted systems; expand deterministic bot suites and stress benchmarks.
7. **Full skirmish roster:** users play all factions and generals with complete tech trees, upgrades, powers, and stock skirmish maps. Progressively complete original visuals, effects, UI, audio, and animation behavior, tracking remaining presentation gaps explicitly.
8. **Campaign and Challenge previews:** users first play one complete stock Zero Hour campaign mission, including objectives, scripts, briefings, and required audio/video. Expand to every Zero Hour campaign mission and Generals Challenge opponent, delivering runnable previews as each is validated.
9. **Persistence and multiplayer:** users save/resume games, watch rsage replays, and play LAN/direct-IP matches between rsage clients. Original save/replay formats and mixed stock/rsage multiplayer are out of scope (D32).
10. **Complete release:** users play the complete Zero Hour game with original presentation and gameplay. Require content coverage, rsage replay/save round trips, determinism across rsage clients, controlled visual comparisons and user play-testing against the stock game, with remaining gameplay differences resolved or documented.

Historical online-service replacements, WorldBuilder, and external utilities are deferred. The release goal is gameplay a human player cannot tell apart from the original, judged by play-testing alongside the stock game rather than executable state comparison; passing the foundation tests alone does not establish it.

## Gameplay-first sequence (D22)

Milestone 2 closes with the following ordered steps. Each one is a whole
subsystem task, not a single field:

1. Stock definition catalog: INI block dispatch, `FieldParse` tables,
   `Object` inheritance/reskin/module overrides and audit CLI.
2. Module data tables and a `ThingFactory`/`ModuleFactory` object factory with
   explicit inert stubs. The general object world gets the `Object`/`Module`
   lifecycle and a word-CRC checksum.
3. `GameLogic::update` loop and the `GameMessage` -> AI command path for move,
   attack and stop.
4. Gameplay terrain queries, `PartitionManager`, `Locomotor`/`PhysicsBehavior`
   and `Pathfinder`. Then the two-unit move-and-attack acceptance scenario.
5. Map `ObjectsList`, waypoints, sides and teams spawning stock objects.

After that, milestone 4's sandbox. It pulls in the parked presentation work
(terrain diagonals/edges/cliffs/water, draw-condition animation) only as far
as the sandbox needs.

## Milestone 6 sequence (D32)

The D22 steps are closed. Milestone 6 follows this order; each step is a whole
subsystem task:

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
   fog acceptance. User play-testing of USA vs. the USA AI against the stock game
   is deferred follow-up work and does not block this implementation exit. Keep
   visual reviews pending in [UAT](UAT.md); headless completion does not establish
   user-verified gameplay parity.
