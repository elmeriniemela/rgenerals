# rsage: Zero Hour compatibility foundation

## Summary

Build a new Rust implementation targeting **stock Zero Hour 1.04 on Linux x86_64 first**. Preserve original gameplay, balance, controls, content, and observable bugs until compatibility is achieved. Windows, macOS, standalone Generals, improvements, and bug fixes follow later.

The first milestone delivers a headless asset and compatibility toolkit. Bring forward a live Linux scenario viewer alongside the unfinished headless combat slice, then add original stock-map terrain and cumulative interactive demos leading to full feature parity.

## Architecture and compatibility policy

- Use the original Zero Hour source as the implementation reference and a clean stock executable under Wine as the behavioral authority. Record discrepancies explicitly.
- Consult Reforged for platform integration and format handling; do not inherit its gameplay, balance, AI, or presentation changes.
- Separate asset loading, deterministic simulation, and platform/presentation code. The eventual client uses [wgpu](https://wgpu.rs/) and [winit](https://docs.rs/winit/latest/winit/).
- Expose simulation as a reusable Rust library shared by the graphical client and a headless scenario runner. Simulation must initialize and run without a window, GPU, audio device, or presentation assets. Keep gameplay data and logic dependencies explicit.
- Preserve the original 30-tick simulation, random streams, object/update ordering, integer behavior, and checksum serialization. Keep simulation single-threaded initially and independent of rendering and wall-clock time.
- Isolate compatibility-sensitive numeric operations. Verify floating-point behavior against the original precision and rounding rules rather than assuming ordinary Rust `f32` operations are sufficient.
- Make performance observable through optional instrumentation at subsystem boundaries and optimized builds usable by external profilers. Profiling must not affect simulation state, command order, random streams, or gameplay decisions.

## Implementation workflow and efficiency

- Translate original behavior before redesigning it. Preserve subsystem boundaries, names, data structures, and update order where practical; defer ECS adoption, generalized frameworks, and performance rewrites until parity. Introduce abstractions only when a working slice needs them.
- Deliver small end-to-end slices rather than completing every parser or subsystem in isolation. After the foundation, develop the headless scenarios and their graphical viewer together. Every supported scenario runs through the same loader and authoritative simulation in both hosts. Add stock-map terrain before waiting for complete combat parity; report unsupported capabilities explicitly.
- Build small, isolated C++ reference programs early for RNG, checksums, numeric conversions, and combat calculations. Store reproducible input/output vectors with source provenance; distinguish these from stock-executable evidence.
- Maintain a compact source index mapping Rust subsystems to original entry points, dependencies, formats, and relevant tests. Store paths and symbols rather than copied source excerpts; use targeted searches and reads instead of loading large source trees into context.
- Add concise `AGENTS.md` instructions for compatibility rules and verification commands, and `STATUS.md` for completed capabilities, passing checks, known mismatches, blockers, and the next concrete task. Keep the source index and architectural decision log under `docs/`. Update these at meaningful task boundaries; link to canonical details instead of duplicating them.
- Keep task specifications bounded and dependency-aware: state required behavior, reference symbols, prerequisites, acceptance tests, and exclusions. Resolve only the design decisions needed for the current slice; record settled decisions so later sessions do not reopen them without new evidence.
- Provide a fast default check and commands for individual compatibility suites. Run affected checks during development and broader suites at integration boundaries. Report the first differing tick, field, or random state, with detailed traces available on demand.
- Generate repetitive inventories, source mappings, and suitable enums or dispatch tables mechanically using reproducible scripts. Validate generated results against the source; reserve manual reasoning for behavior, integration, and ambiguous semantics.

## Headless scenarios and AI evaluation

- Provide a simulation API to initialize a world, submit commands for a specified tick, advance an exact number of ticks, and inspect state, events, and checksums. Headless execution runs as fast as possible without sleeping; both clients use the same simulation code and command processing.
- Define versioned JSON scenario files containing the map, asset-profile fingerprint, rules profile, seed, players and controllers, optional initial-state setup, tick-indexed commands, assertions, and a maximum tick count. Support small movement/combat/economy scenarios as well as full bot matches. Validate setup before the first tick; reject unsupported features rather than silently approximating them.
- Keep scenario setup separate from normal gameplay commands. Record setup and commands so failures can be reproduced without rerunning the bot. Capture complete initial random states and every accepted gameplay command, including decisions made by the stock AI; use an engine-native test trace until original replay support is available.
- Define a controller interface with deterministic tick-based callbacks, observations, and command submission. Preserve stock AI behavior and its original information access. Give new bots player-visible observations by default; privileged observations require an explicit scenario option. Experimental bots use separately seeded random streams and submit commands through the same validation as player input.
- Select controllers and rules independently. Stock rules and stock AI remain the compatibility baseline; experimental controller selection is explicit and recorded. Build the extension points now, and defer changes to stock AI behavior until after parity.
- Emit JSON results with configuration, engine/content/controller versions, seeds, termination reason, assertion failures, final checksum, and gameplay metrics such as winner, resources, production, losses, and decision ticks. Optionally emit tick checksums, events, and command traces for diagnosing the first divergence. Keep simulation outcomes and assertions independent of wall-clock performance measurements.
- Provide `rsage sim run <scenario.json> --output <dir>` and `rsage sim batch <suite.json> --output <dir>` when simulation becomes available. Batch suites specify scenarios, seeds, controller configurations, and player-seat swaps; report individual runs and aggregate win/draw rates and metrics. Parallelize independent runs with isolated state, preserving single-threaded ordering within each simulation.
- Use deterministic tick limits to terminate stalled matches and report tick-limit outcomes separately from victories. Treat external watchdog termination as an infrastructure failure. Support repeatable regression suites and paired comparisons of bot versions using the same scenarios, seeds, and seats.

## Performance profiling and benchmarks

- Provide an optimized Cargo profiling profile that inherits release optimization and compatibility-sensitive arithmetic settings while retaining debug symbols. Document a Linux sampling-profiler workflow and an optional frame-pointer build for readable call stacks; preserve the equivalent build hooks for later Windows/macOS tooling.
- Add optional named timing spans and counters around asset loading, simulation ticks, command handling, AI/controller decisions, pathfinding, scripts, combat, and later rendering. Start with coarse subsystem spans; enable detailed tracing only for selected investigations. Keep collection outside authoritative state and avoid per-object formatting or file writes in hot loops; buffer exports and report dropped trace events.
- Add `rsage sim bench <scenario.json> --warmup <ticks> --ticks <ticks> --repeats <count> --output <dir>` when the scenario runner exists. Each repetition initializes the same scenario and seed, advances the specified warmup ticks, then measures the specified tick window. Separate initialization/loading, simulation, and report-writing costs; keep batch throughput benchmarks separate from isolated single-run latency measurements.
- Emit machine-readable benchmark reports with tick-time p50/p95/p99/max, simulated ticks per second, subsystem timings, workload counters, and available peak-memory statistics. Record the scenario/content fingerprints, seed, engine revision, toolchain, build settings, hardware, and instrumentation mode. Add optional allocation profiling only when investigating memory costs, and measure instrumentation overhead against an uninstrumented run.
- Reuse deterministic scenarios as performance workloads, adding representative small matches and larger unit/AI/pathfinding stress cases as features arrive. Compare revisions using identical inputs and controlled conditions; establish numeric budgets from measured baselines. Treat shared-runner timings as advisory and enforce timing regressions only on controlled runners with explicit tolerances.
- Once rendering exists, measure CPU frame preparation and GPU execution separately from simulation. Keep GPU timing optional and asynchronous where supported so profiling does not introduce a forced synchronization point into normal frames.

## User-facing progress and demo releases

- Require a runnable Linux build at each milestone: CLI tools for the foundation/headless slices and an early live scenario viewer alongside them. Each graphical milestone retains the capabilities of earlier demos and adds a concrete step toward the original game.
- Produce a distributable Linux build with straightforward installation and launch instructions, required system packages linked from `ARCH.md`, and explicit paths to the user's game installation. Include ready-made scenario configurations and documented stock maps so users can try each release without authoring scenarios. Read game content from their installation; do not bundle proprietary game assets.
- Ship a short release checklist identifying supported, partial, and unavailable features. Update the source-linked parity checklist with the behavior added, validation evidence, and known mismatches; a runnable demo does not by itself establish compatibility.
- Provide a local bug-report bundle containing engine/build version, content fingerprints, scenario configuration and seed, relevant logs, and recorded commands when available. Keep captured initial state and command traces usable by the headless regression runner as simulation support grows.
- The immediate viewer loads the same profile and JSON scenario as `rsage sim run`, advances the same `World::step`, and exposes pause, single-step, restart and playback speed. Keep wall-clock pacing, camera, symbols and event effects outside authoritative state. Validate every tick against CLI checksums; require this agreement for future scenarios. Early combat probes use an explicitly labeled diagram until authoritative positions and terrain exist. The viewer is a live host, not a separate combat implementation or a trace-only animation.
- Use the production asset loaders and shared simulation for demos. Early presentation may be incomplete, but every implemented capability must contribute to the final engine and gain regression coverage.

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
- Require the runnable build, ready-made starting point, feature/parity checklist, and reproducibility artifacts appropriate to each milestone. For graphical demos, smoke-test their documented launch flow and previously delivered interactions on Linux.

## Subsequent milestones and release gate

2. **Headless combat slice (in progress):** users run a supplied two-unit scenario and inspect its outcome, trace, and benchmark report. Implement the minimum required stock game-definition readers, command processing, and deterministic combat with reference comparisons.
2a. **Live scenario preview (brought forward):** users watch the same CLI scenarios in a wgpu/winit window, pause, step, restart and change playback speed. Initially show diagnostic actor symbols, health, attacks and progress; preserve per-tick CLI/viewer checksum agreement. Keep this client available as simulation features grow.
3. **Linux map explorer (alongside combat work):** users open a documented stock map and pan/zoom over its terrain. Extend the early client with original map loading before full headless combat acceptance. Start with terrain geometry; add textures, water, buildings, and props incrementally using production readers, without waiting for the full renderer.
4. **Interactive combat sandbox:** users select stock units, issue movement and attack commands, and watch combat in a ready-made scenario. Add the required W3D/texture/animation support and terrain/pathfinding behavior. Run the same scenario headlessly to verify simulation agreement; introduce controller interfaces and batch evaluation as their dependencies become available.
5. **Base-building sandbox:** users start with a construction unit, collect supplies, build a base, produce units, and fight a scripted opponent. Initially support USA with a documented subset of its stock tech tree. Add economy/construction scenarios and benchmark workloads; keep the scripted opponent explicitly distinct from stock AI.
6. **First complete skirmish:** users play USA against the stock USA AI on a supported stock map, with fog of war, victory conditions, its complete stock tech tree, and the essential command bar. Validate original AI behavior and scripted systems; expand deterministic bot suites and stress benchmarks.
7. **Full skirmish roster:** users play all factions and generals with complete tech trees, upgrades, powers, and stock skirmish maps. Progressively complete original visuals, effects, UI, audio, and animation behavior, tracking remaining presentation gaps explicitly.
8. **Campaign and Challenge previews:** users first play one complete stock Zero Hour campaign mission, including objectives, scripts, briefings, and required audio/video. Expand to every Zero Hour campaign mission and Generals Challenge opponent, delivering runnable previews as each is validated.
9. **Persistence and multiplayer:** users save/resume games, watch original replays, and play LAN/direct-IP matches. Complete original save/replay reading and writing and verify interoperability with stock games, including mixed stock/rsage multiplayer.
10. **Compatibility release:** users play the complete supported Zero Hour game with original presentation and behavior. Require content coverage, replay/state comparisons, save round trips, controlled visual comparisons, and mixed stock/rsage multiplayer tests to pass, with all remaining parity gaps resolved.

Historical online-service replacements, WorldBuilder, and external utilities are deferred. Full parity remains a release objective requiring executable evidence; passing the foundation tests alone does not establish it.

## Implementation checkpoint: first milestone 2 probe

The compatibility foundation is implemented. The first milestone 2 precursor is
runnable as `sim run`/`sim bench` with `scenarios/ranger-weapon-body.json`.
It loads stock Ranger weapon/body/default armor fields, advances exact ticks, and
checks source-derived cadence/damage/reload/health results with reproducible
traces and independent host profiling. See `docs/COMBAT.md` and `STATUS.md`.

This explicitly scoped probe does not fulfill the full two-unit gameplay gate:
its test driver bypasses targeting AI, terrain/range, normal object initialization,
retail scheduling, experience and death callbacks. Full-unit scenario scope is
rejected. Complete these dependencies and their comparisons before marking
milestone 2 complete. The early scenario viewer and stock terrain preview proceed
alongside this work; their presentation does not claim completed gameplay parity. Keep the probe as a regression
fixture when the surrounding modules arrive.

The next checkpoint adds `attack_state_probe_v1` and
`scenarios/ranger-attack-states.json`: verified ordinary/sleeping state transitions
and selected aim/fire callbacks layered over the weapon/body fixture. Its stock-data
fixture reaches health zero at tick 339, independently of the weapon-only tick-303
regression. See `docs/ATTACK.md`.

The third checkpoint adds `scheduled_attack_probe_v1` with the original resident
heap, packed frame/phase priorities, registration and wake rules. Runnable attack
and duel scenarios reach health zero at tick 340; heap order determines the duel
survivor. Six source-derived scheduler cases verify priorities, indices and wake
behavior. See `docs/SCHEDULER.md`. The fixture registers only one selected attack
binding per actor and returns one-frame sleeps; full AI/module registration and
sleep calculation remain open. Next bind controlled geometry/range/LOS predicates,
then normal command/outer-AI paths and death/experience dependencies before closing
milestone 2. All three probes remain regression fixtures, not full-unit gameplay.


## Early viewer checkpoint

The user prioritizes watching the same scenarios used for CLI tests. A shared
`rsage-scenario` crate owns read-only profile verification, stock definition
projection, scenario parsing and initial-world validation. `rsage-cli` and
`rsage-viewer` depend on it and `rsage-sim`; graphics dependencies belong only to
the viewer. Live playback invokes `World::step` for each exact tick. Pause, speed,
render frequency and restart never change gameplay inputs or random states.
The first preview is a labeled combat diagram for all four shipped scenarios,
with no invented positions or retail rendering claim. Stock map/heightmap loading
and terrain pan/orbit/zoom are now a separate runnable inspection mode, alongside target geometry
and the remaining headless combat dependencies. New simulation slices must remain
launchable and comparable in both clients. See `docs/VIEWER.md`.


## Immediate visual priorities

The user wants actual maps and units as soon as possible to follow progress.
Deliver separate runnable previews in this order, alongside headless parity work:

1. Read one documented stock map from the verified VFS, decode its original
   chunks/height samples, and show an untextured 3D terrain mesh with pan/zoom.
   Expose the same map metadata through CLI checks.
2. Load one actual stock W3D unit model, including the hierarchy needed for a
   static pose, and display it on the terrain. Prioritize a recognizable model
   before terrain texturing, water, props or animation polish.
3. Use real model instances to display the existing shared-core combat scenarios,
   driven by authoritative health/attack events. Until geometry is implemented,
   label any presentation-only placement; do not imply range/LOS or movement
   parity. Require unchanged CLI/viewer per-tick checksums.
4. Add stock terrain/unit textures and the minimum idle/fire/death animation
   support, then expand real positions, targeting and movement as their original
   simulation providers are ported.

These previews use original installation assets through production readers, not
replacement art. Each adds reusable engine capability and retains earlier demos.

### Delivered stock terrain checkpoint

`rsage assets map` and `rsage-viewer --map` now share bounded CkMp container,
RefPack/zlib and height-version 2–4 readers. Tournament Desert loads from the
read-only stock VFS and displays original samples/scales with diagnostic shading,
static mesh buffers, depth and a host-only camera. CLI reports provenance,
content/sample hashes and chunk inventory. Forty-three source-derived synthetic
cases, malformed-input tests, installed-data original-routine comparisons and a
30-frame local GPU metadata agreement check accompany the runnable preview;
see `docs/TERRAIN.md`. All four combat scenarios retain every headless/viewer tick
checksum. This closes immediate visual priority 1's inspection slice; gameplay
terrain, original triangle rules and complete map semantics remain open.

For subsequent increments, ship a CLI inspection/verification route and a viewer
launch route together. Preserve earlier demos and explain the visible change and
remaining parity scope. Immediate priority 2 is one actual stock W3D unit in a
static pose on the terrain; prioritize recognition before terrain texture polish.

### Delivered stock Ranger checkpoint

`rsage assets model` and `rsage-viewer --map ... --model ...` now share bounded
W3D mesh/HLOD/hierarchy loading and original base-pose transforms. The installed
Ranger resolves its referenced skeleton through the verified VFS and draws body
and rigid muzzle geometry at original scale on Tournament Desert. Known collision
and hidden subobjects are omitted and reported. The camera starts near the unit;
placement/shading are diagnostic and clearly labeled. This completes immediate
visual priority 2's static-pose slice; textures, animation and original draw-module
condition/visibility behavior remain open.

Four original-method synthetic cases verify matrix, hierarchy and deformation
float bits. Local installed Ranger posed geometry matches extracted original
routines; CLI/viewer map/model metadata agree over 30 changing-camera GPU frames.
Malformed-input/dependency tests, earlier terrain inspection and all four combat
checksum demos remain passing. See `docs/MODELS.md` for reproducible commands and
limits. Next deliver priority 3: actual model instances following shared-core
combat events, with presentation placement labeled until authoritative geometry
is implemented; then texture/animation readers alongside the headless parity work.
