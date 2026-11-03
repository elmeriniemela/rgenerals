# Decisions

- CI initializes only the pinned original-source submodule for C++ vector
  regeneration.
- **D1 — Rust, stock Zero Hour 1.04, Linux x86_64 first.** Original executable is
  the runtime authority; published source guides implementation.
- **D2 — Explicit content allowlists.** Profiles pin captured files by SHA-256 and
  expose lookup provenance. User-supplied clean data is recorded as such, without
  automatically certifying version or authenticity. Content writes target separate
  locations and never overwrite existing files.
- **D3 — Preserve source quirks.** RNG ADC aliasing, per-call XferCRC padding, endian
  handling, and separate logic/client/audio streams are deliberate compatibility
  behavior. CRC here is rotating-add, not CRC32. Keep a 30 Hz authoritative clock.
- **D4 — Scoped numeric evidence.** Source-derived GCC/x87 24-bit vectors cover
  selected finite RNG ranges, scalar parsing, and named conversions. x87 extended
  exponent behavior, Windows CRT edge cases, transcendental math, and retail
  executable agreement remain open. Bit-based WWMath shift behavior explicitly
  models x86 shift counts; it is not assumed to be portable C++ semantics.
- **D5 — Minimal dependencies and reproducible checks.** Serde/JSON for reports and
  profiles, SHA-256 for content identities, Clap for the CLI. Pinned toolchain and
  committed lockfile; synthetic tests in CI, proprietary content only in local
  integration checks. Generated oracle code stays in target; reviewed vectors are
  committed with source hashes and compiler flags.

- **D6 — Isolated probe precedes full-unit combat.** `weapon_body_probe_v1`
  explicitly projects Ranger weapon/body fields with fixture-loaded ammo and a
  repeated-fire test driver. It lists excluded behavior modules and never claims
  to implement original attack messages, AI scheduling, terrain or death callbacks.
  Unsupported full-unit scope fails validation. Keep milestone 2 open until those
  dependencies and its original acceptance contract are fulfilled.

- **D7 — Port attack timing before binding geometry.** The separate
  `attack_state_probe_v1` fixture composes source-derived aim/fire transitions with
  the existing weapon math. Keep weapon-only and attack-state traces independently
  verified; their cadence differs by design. New state-machine bindings explicitly
  exclude reentrancy/locks/goals. Port real update-heap order and targeting predicates
  before promoting a full-unit scenario; stable-ID fixture order is not retail order.

- **D8 — Resident heap order is authoritative.** Port packed phase/frame ordering
  and wake quirks without adding stable-ID ties. The scheduled fixture declares
  module registration in actor-list order and always returns one-frame sleeps;
  full Behavior registration/AI sleep providers remain open. Hash registration
  order and heap state, and retain previous fixture scopes/checksums. Use the
  original preserved index child-rebalance branch for the C++ oracle, avoiding
  its pointer alternative's out-of-bounds pointer formation on modern hosts.

- **D9 — Bring live scenario viewing forward.** The user wants to follow the same
  scenarios exercised from the CLI. Share profile/definition/scenario preparation
  in `rsage-scenario`, and authoritative stepping in `rsage-sim`. The wgpu/winit
  host owns playback pacing, controls and diagnostic drawing only. Early probes
  have no positions, so use labeled diagram symbols. Add stock terrain before
  complete headless combat acceptance; keep the full-unit parity gate intact.
  Per-tick CLI/viewer agreement is required as scenarios evolve.

- **D10 — Share original map data before gameplay terrain.** CLI and viewer use
  one bounded asset decoder; validate compression and heights against extracted
  original routines before GPU presentation. Use static GPU mesh buffers and a
  host-only camera. Preview fixed diagonals, normals and shading are diagnostic;
  blend/cliff topology and gameplay queries require their own literal ports.
  Skip/inventory unimplemented chunks without interpreting their contents. Keep
  stock bytes out of committed fixtures, and retain scenario/terrain mode boundaries
  until real geometry providers exist. Next prioritize a static W3D unit model.

- **D11 — Verify W3D base pose before animation.** Resolve HLOD hierarchy assets
  through the verified VFS and retain single-bone influences, root-local transform
  quirks, parent order and original quaternion/matrix arithmetic. Share inspection
  and pose building in assets; keep GPU uploads/camera/diagnostic shading outside
  simulation. Report omitted collision/hidden subobjects and reject unresolved
  model dependencies. Preview placement aligns to a grid sample without adding a
  gameplay terrain provider. Preserve original scale and label static base-pose
  rendering; do not confuse it with idle animation or original material fidelity.

- **D12 — Display combat before authoritative positions.** Reuse the verified
  stock terrain and Ranger base pose for two shared-core actor instances. Fixed
  grid-sample anchors, yaw and colors belong to the viewer only, with an explicit
  placement label; no coordinate affects simulation or attack legality. This
  brings combined presentation forward from D9/D10 without claiming gameplay
  terrain. Retain diagrams and standalone inspections.

- **D13 — Agent verification is headless only.** At the user's instruction, remove
  automated graphical launches from verification. Agents run tests, source oracles
  and CLI/headless scenarios, including viewer presentation preparation and shader
  validation without a device. Give visual launch commands to the user only when
  ready; keep visual verification pending until the user reports it. Historical
  GPU evidence remains historical and cannot verify new graphical changes.

- **D14 — Query parity before approach/LOS integration.** Add immutable positions
  under `positioned_weapon_range_probe_v1`, never to old positionless scopes.
  Port original 2D circle-edge arithmetic and rationalized maximum/minimum ranges
  with neutral bonuses. Use these as an explicit weapon-probe attempt gate; full
  original attack transitions require obstacle/approach providers and remain open.
  Hash validated positions as f32 bits. Viewer XY/relative Z comes from the core;
  a common display height offset never feeds back into geometry.

- **D15 — Original Ranger materials before animation.** Decode stock texture assets
  through the verified VFS with DDS preference, original UV `1 - V`, original TGA
  DX8 row normalization and original DXT1 CPU fallback arithmetic. Reject other
  material/texture branches rather than silently approximating them. Report
  source, wire/UV/pixel hashes without pixel arrays; retain existing pose hashes.
  Upload each texture once for both actors. Top-mip linear sampling, lighting
  and shot-indicator gating of additive effects are presentation limits, not full
  original renderer/draw-state parity. Keep normal body texture color neutral,
  with diagnostic gold-hit/gray-health-zero overlays and actor-colored HUD bars.

- **D16 — Explicit raw idle clip before draw-state integration.** Preserve Generals'
  raw-animation dispatch to the specialized HTree overload: nearest-even whole
  frames, no interpolation and literal base/translation/quaternion composition.
  Preview one selected stock idle clip using the original LOOP wrap branch;
  original default ONCE/random idle reselection remains open. Combat observes
  authoritative ticks for repeatable pose timing; standalone inspection may use
  a host clock. Keep animation assets/pose buffers outside simulation and preserve
  base-pose inspection with `--base-pose`. Both diagnostic actors share the clip
  and phase until per-actor combat/death draw conditions are implemented. Source
  agreement covers CPU sampling, not original clock/random/draw-module parity.

- **D17 — Run-local headless verification reuse.** Batch read-only CLI/viewer
  requests to reuse verified mounts and CLI asset/trace baselines during one run
  with unchanged inputs. Construct fresh simulation worlds; retain independent
  plain/timed/benchmark execution, C++ oracles and every viewer presentation check.
  No persistent pass cache. [WORKFLOW](WORKFLOW.md) owns commands and constraints.

- **D18 — Per-actor shot-event preview before original conditions.** Resolve the
  installed primary Ranger LOOP clip and reuse verified raw sampling. Keep each
  actor's observer track outside World and update it every simulation tick. Share
  immutable resources but upload independent poses. The clip-length idle timeout
  is explicitly synthetic; do not promote it to original draw-condition behavior.
  Preserve single-clip and base-pose inspection. [MODELS](MODELS.md) owns details.

- **D19 — Separate frozen probes from extensible objects.** Schema-1 probes remain
  algorithm regression fixtures. New gameplay uses one object/module table and
  shared typed templates; scheduler handles identify owner and slot. Death and
  explicit destruction are separate. Client animation consumes object conditions;
  diagnostic shot-timeout binding stays on old probes. [OBJECTS](OBJECTS.md) owns
  the implemented boundary and evidence. Fixture CRCs may migrate explicitly when
  stronger evidence corrects behavior; unchanged bits are not runtime parity.

- **D20 — Original base atlas before blend/cliff layers.** Follow terrain-specific
  TGA loading, class packing, 16-bit quantization and quarter-tile UVs before
  original blend overlays. Share one CPU atlas/preparation across hosts and keep
  per-cell UV seams in the upload plan. Preserve fixed diagonals and diagnostic
  lighting until their own source-backed ports. [TERRAIN](TERRAIN.md) owns evidence
  and remaining scope; the atlas stays outside authoritative simulation.

- **D21 — Primary vertex-alpha blends before edges, cliffs and index order.**
  Apply `getAlphaUVData` corner alpha and second-tile UVs on the base atlas,
  then the `FLIP_TRIANGLES` four-vertex rotation. Stock `Use3WayTerrainBlends`
  stays 1. Custom edges, extra blends and cliff UV stay out. Unflipped cells
  keep the current diagonal until the original index buffer is ported.
  [TERRAIN](TERRAIN.md) owns evidence. Blends stay outside simulation.

- **D22 — Gameplay breadth before presentation fidelity.** Rendering polish has
  been ahead of the simulation. Until milestone 2's two-unit move-and-attack
  scenario passes, new tasks follow PLAN's gameplay-first sequence. Park the
  terrain index order, custom blend edges, extra blends, cliff UV, water,
  props and further animation/material work. Pick them up when a gameplay demo
  needs them, or when the user asks. Port whole subsystems per task. Generate
  repetitive tables (INI fields, module registry, enums) from the source. Use
  C++ oracles for compatibility-sensitive arithmetic. Stock-data loading and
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
  A stub's update sleeps forever. Object-world checksums are binary (schema v2).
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
  and exact negative integers floor to n − 1. Oracles use the extracted functions
  (asm helpers translated) and `rsage-compat::numeric` ports them; ported code never
  substitutes `ceilf`/`floorf`. [FOUNDATION](FOUNDATION.md) owns the vectors.

- **D28 — Checks assert behavior, not checksum values.** Without a stock-executable
  oracle a pinned checksum proves only "nothing changed" and fails on harmless state
  additions. Checks compare checksums between runs (CLI/viewer per tick, replay,
  timings, benchmark repeats) and assert events, states, positions and outcomes.

- **D29 — One viewer; the scenario is the review contract.** At the user's request,
  the viewer has a single world view chosen only by the scenario: its own map, its
  units' model and condition-driven clips. Scenario `review` text and tick-anchored
  `expect` entries are checked by `rsage sim run` and the viewer HUD alike (D34). This supersedes D9's diagram, D12's display-only placement and the
  standalone terrain/model inspections and launch flags of D12/D16 (the idle clip
  stays explicit). Scenarios without a map are headless-only; `tools/demo.py` is gone.
  [VIEWER](VIEWER.md) owns the controls and checks.

- **D31 — Dock state lives in a `RefCell` hub on the world.** AI callbacks see a
  read-only world view, but docks reserve slots, grant entry and release them
  synchronously inside those callbacks (a later state in the same update reads the
  earlier state's write). The supply hub therefore uses interior mutability, borrowed
  briefly and never across another AI callback; money and destruction requests leave
  through `Effects` and apply after the update, as the original defers
  `destroyObject`. [SUPPLY](SUPPLY.md)

- **D30 — `cargo test` is the only verification harness.** At the user's request,
  the Python runner, check scripts and host batch modes are gone. Installed-content
  checks are Rust tests that skip unless `RSAGE_PROFILE` is set; they call the
  libraries in-process and run extracted original routines from
  `target/reference/`. Python remains only for generating source-derived vectors
  and building those routines. Tests run in the `checked` profile (release speed,
  debug assertions and overflow checks on). `tools/check.sh` adds fmt/clippy, runs only the crates
  selected with `-p` (no whole-workspace run, at the user's request) and appends
  per-step and per-test-binary durations to `artifacts/timings.tsv` for process
  reviews. This supersedes
  D17's batch hosts and the per-run report folders.

- **D32 — Same game to a player, not bit-for-bit.** At the user's request the goal is
  gameplay a human player cannot tell apart from the original, not executable-level
  agreement. Ports still follow the source closely (rules, formulas, timings, update
  order, AI decisions), because that is the cheapest way to the same feel. Exact
  random draw counts, x87 rounding, the original CRC/xfer format, original
  replay/save formats and mixed stock/rsage multiplayer are not goals, and no
  end-to-end executable oracle is built. rsage stays deterministic with itself
  for its own replays and multiplayer. Supersedes D1's executable authority and the
  exactness requirements of D3, D4, D24 and D27; existing exact ports and vectors stay
  but need no extension. Milestone 6 follows the [PLAN](PLAN.md#milestone-6-sequence-d32) sequence.

- **D33 — Probe world removed.** At the user's request the schema-1 probe world
  (`rsage_sim::World`, its scopes and fixture commands) and its scenarios are deleted;
  every scenario is a schema-2 object world, and the loader rejects schema 1. The
  extracted C++ fragment tests for weapon/body arithmetic, attack branches and range
  geometry stay. Supersedes the probe parts of D6 and D19. Scenarios another
  scenario already covers are deleted too: one scenario per mechanic.
- **D34 — Scenarios are outside the test suite.** At the user's request no test loads
  `scenarios/*.json`: the every-scenario run, the per-scenario detail and variant
  tests and the viewer's installed presentation tests are deleted. Scenarios are
  separate headless (`rsage sim run`, one file per run) and visual (viewer) checks.
  Gameplay evidence for a change is its scenario's expectations run that way; feature
  docs that cite stock-data or viewer installed tests describe checks made before
  this decision (git history keeps them).
