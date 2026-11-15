# Decisions

- **D1 — Rust, stock Zero Hour 1.04, Linux x86_64 first.** Original executable is
  the runtime authority; published source guides implementation.

- **D2 — Explicit content allowlists.** Profiles pin captured files by SHA-256 and
  expose lookup provenance. User-supplied clean data is recorded as such, without
  automatically certifying version or authenticity. Content writes target separate
  locations and never overwrite existing files.

- **D3 — Preserve source quirks.** RNG ADC aliasing, per-call XferCRC padding, endian
  handling, and separate logic/client/audio streams are deliberate compatibility
  behavior. CRC here is rotating-add, not CRC32. Keep a 30 Hz authoritative clock.

- **D4 — Scoped numeric evidence.** Pinned primitive values (first recorded from the
  original routines under GCC/x87 24-bit) cover selected finite RNG ranges, scalar
  parsing, and named conversions. x87 extended
  exponent behavior, Windows CRT edge cases, transcendental math, and retail
  executable agreement remain open. Bit-based WWMath shift behavior explicitly
  models x86 shift counts; it is not assumed to be portable C++ semantics.

- **D5 — Minimal dependencies and reproducible checks.** Serde/JSON for reports and
  profiles, SHA-256 for content identities, Clap for the CLI. Pinned toolchain and
  committed lockfile; synthetic tests in CI, proprietary content only in local
  integration checks.

- **D8 — Resident heap order is authoritative.** Port packed phase/frame ordering
  and wake quirks without adding stable-ID ties. The scheduled fixture declares
  module registration in actor-list order and always returns one-frame sleeps;
  full Behavior registration/AI sleep providers remain open. Hash registration
  order and heap state, and retain previous fixture scopes/checksums.

- **D16 — Explicit raw idle clip.** Preserve Generals' raw-animation dispatch to the
  specialized HTree overload: nearest-even whole frames, no interpolation and literal
  base/translation/quaternion composition. The viewer plays one explicit stock idle clip
  with the original LOOP wrap; original ONCE/random idle reselection is not ported.

- **D22 — Gameplay breadth before presentation fidelity.** Rendering polish has
  been ahead of the simulation, so new tasks follow PLAN's milestone sequence,
  gameplay first. Park the terrain index order, custom blend edges, extra blends,
  cliff UV, water rendering, props and further animation/material work until
  milestone 7c, a gameplay task that needs them, or the user asks. Bridges, grid
  water and railroads are gameplay (pathfinding layers, map objects) and belong to
  milestone 7b, not to this parked list. Port whole subsystems per task. Generate
  repetitive tables (INI fields, module registry, enums) from the source. Stock-data loading and
  spot values are enough evidence for parse tables. Keep existing demos running
  and their checksums unchanged.

- **D23 — Generate INI tables; interpret them literally.** Regenerate FieldParse,
  block, module-registry and name-list tables from the source rather than writing
  per-unit readers. One `initFromINIMulti` interpreter serves every block. Typed
  values come only from ported parsers; others keep tokens until a consumer
  needs them. Field and block errors follow the original throws. ThingTemplate
  semantics live in `data::objects`, not in the scenario projection.
  [DEFINITIONS](DEFINITIONS.md) owns scope and evidence.

- **D24 — Construct every module; stub what is not ported.** The factory creates
  each stock object's full original behavior array. Unported modules are inert
  stubs, but their constructor effects on shared state (wake frames with the
  constructor-time phase, logic/client random draws) are ported literally,
  because skipping them would change RNG streams and heap order for everything.
  A stub's update sleeps forever, and the stub records a boundary once it would
  act, so an unported module is never silent. Object-world checksums are binary (schema v2).
  [OBJECTS](OBJECTS.md) owns the boundary.

- **D25 — Route object commands through the outer AI.** Recorded GameMessages
  dispatch before the update heap through player selections/AIGroups and private
  AI commands. Idle/move/attack/dead states own the child attack machine; missing
  movement, acquisition and death callbacks are explicit boundaries. Schema v3
  includes message/group/selection and outer AI state; legacy probe CRCs stay
  frozen. [OBJECTS](OBJECTS.md) owns scope and migration evidence.

- **D26 — GameMessages are inputs, not identity.** The object-world configuration
  CRC hashes the scenario without its message list, so a viewer session's
  interactive commands, exported as a scenario, replay under the same identity and
  per-tick checksums. Fixture CRCs changed once for this; legacy probes stay frozen.
  [VIEWER](VIEWER.md#sandbox-input) owns the input path.

- **D27 — BaseType fast conversions are not ceil/floor.** `REAL_TO_INT_CEIL`/
  `REAL_TO_INT_FLOOR`/`FAST_REAL_FLOOR` add or subtract `almost1` (1 − 2⁻²⁴) and
  bit-truncate. Under setFPMode (PC_24, RC_NEAR) exact integers n ≥ 1 ceil to n + 1
  and exact negative integers floor to n − 1. `rsage-compat::numeric` ports them;
  ported code never substitutes `ceilf`/`floorf`. [FOUNDATION](DEFINITIONS.md#compatibility-foundation-evidence) owns the pinned values.

- **D28 — Checks assert behavior, not checksum values.** Without a stock-executable
  oracle a pinned checksum proves only "nothing changed" and fails on harmless state
  additions. Checks compare checksums between runs (viewer per tick, replay) and
  assert events, states, positions and outcomes.

- **D29 — One viewer; the scenario chooses the view.** At the user's request the viewer
  has a single world view chosen only by the scenario: its own map, its units' model and
  condition-driven clips, without standalone inspections or launch flags (the D16 idle
  clip stays explicit). [VIEWER](VIEWER.md) owns the controls.

- **D31 — Dock state lives in a `RefCell` hub on the world.** AI callbacks see a
  read-only world view, but docks reserve slots, grant entry and release them
  synchronously inside those callbacks (a later state in the same update reads the
  earlier state's write). The supply hub therefore uses interior mutability, borrowed
  briefly and never across another AI callback; money and destruction requests leave
  through `Effects` and apply after the update, as the original defers
  `destroyObject`. [SUPPLY](PRODUCTION.md#usa-supply-gathering)

- **D30 — `cargo test` is the only verification harness.** At the user's request,
  the Python runner, check scripts and host batch modes are gone. Installed-content
  checks are Rust tests that skip without `artifacts/stock.json`; they call the
  libraries in-process. Python remains only for the table generators (D37). Tests run in the `checked` profile (release speed,
  debug assertions and overflow checks on). Agents run `cargo fmt`, `cargo clippy` and
  `cargo test` directly on the crates selected with `-p` (CI alone runs the whole
  workspace, without game data); there is no wrapper script.

- **D32 — Same game to a player, not bit-for-bit.** At the user's request the goal is
  gameplay a human player cannot tell apart from the original, not executable-level
  agreement. Ports still follow the source closely (rules, formulas, timings, update
  order, AI decisions), because that is the cheapest way to the same feel. Exact
  random draw counts, x87 rounding, the original CRC/xfer format, original
  replay/save formats and mixed stock/rsage multiplayer are not goals, and no
  end-to-end executable oracle is built. rsage stays deterministic with itself
  for its own replays and multiplayer. Supersedes D1's executable authority and the
  exactness requirements of D3, D4, D24 and D27; existing exact ports stay but need no
  extension.

- **D33 — Probe world removed.** At the user's request the schema-1 probe world
  (`rsage_sim::World`, its scopes and fixture commands) and its scenarios are deleted;
  every scenario is a schema-2 object world, and the loader rejects schema 1. Scenarios another
  scenario already covers are deleted too: one scenario per mechanic.

- **D35 — Gameplay checks are installed tests.** At the user's request every scenario
  except the playable skirmishes (`scenarios/skirmish-play*.json`) is ported into
  `rsage-scenario`'s installed tests and deleted. `common::play` builds the stock-data
  world inline on Tournament Desert, runs it to its last expectation and fails with the
  observed state of each expectation that does not hold; the gameplay modules group the
  tests by subsystem and pin only fully ported outcomes that later ports will not move
([WORKFLOW](WORKFLOW.md#compact-diagnostics-and-gameplay-tests)). The viewer opens only
the playable skirmishes; neither its HUD nor `rsage sim run` checks expectations. No test
  loads `scenarios/*.json`, apart from the viewer's skirmish preparation test.

- **D36 — Commit messages are the change log.** At the user's request the UAT review
  queue is deleted. Each commit message says what now plays differently, and NEXT is
  rewritten in every commit for the following task, holding no finished work. The user
  plays the playable skirmishes and reports problems as tasks; no document tracks
  review state.

- **D37 — No C++ oracles; rsage pins its own determinism.** At the user's request,
  following D32, the extracted-routine oracles, their generators, the recorded
  `tools/*_vectors.json` and the tests that compared against them are deleted;
  `tools/` keeps only the table generators (INI tables, script tables, damage types).
  Simulation transcendental math goes through `rsage-compat::numeric` (binary64 libm
  rounded once), and clippy forbids the host methods outside the viewer, so every
  host computes the same state. `rsage-compat`'s pinned values (RNG streams, CRC and
  XferCRC, x87 conversions, INI scanning, trig bits) fix the primitives replays depend
  on, and `skirmish::skirmish_is_deterministic_across_runs_and_clones` checks that a
  stock AI match repeats and resumes from a clone; whole-world checksum values stay
  unpinned (D28). Gameplay evidence is the installed `play` tests (D35) and porting by
  reading the source.
