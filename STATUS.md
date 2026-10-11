# Implementation status

## Current deliverable

Milestone 1's compatibility toolkit plus three milestone 2 precursors:
`rsage sim run` / `sim bench` run the weapon/body fixture and the next layer's
source-derived aim/fire attack-state fixture using projected stock Ranger values,
plus a scheduled scope with original resident heap and wake rules.
The early `rsage-viewer` preview runs these same scenarios live, with pause, step,
restart, speed controls, diagnostic actor symbols and health/state/progress.
See [viewer launch and scope](docs/VIEWER.md).
A separate `--map` mode now shows actual Tournament Desert height samples as
untextured 3D terrain with pan/orbit/zoom. CLI map metadata and original-routine
checks share the same asset reader; see [terrain preview](docs/TERRAIN.md).
Add `--model art/w3d/airngr_skn.w3d` to inspect the actual Ranger mesh and skeleton
in an untextured static base pose. CLI inspection and original-routine posed
geometry checks accompany this preview; see [model checkpoint](docs/MODELS.md).
This is not yet full two-unit gameplay. See [weapon/body scope](docs/COMBAT.md),
[attack-state scope](docs/ATTACK.md), and [scheduler scope](docs/SCHEDULER.md).

Release binaries: `target/release/rsage` and `target/release/rsage-viewer`. Ready scenarios:
`scenarios/ranger-weapon-body.json`, `scenarios/ranger-attack-states.json`,
`scenarios/ranger-scheduled-attack.json` and `scenarios/ranger-scheduled-duel.json`.
Packaging includes these scenarios without game
content: `bash tools/package-linux.sh`.

The local `artifacts/stock.json` captures 38 archives, 26,268 entries, 353 loose
files; its audit found 959 overridden paths and no structural findings. These
are inventory evidence, not executable/version authentication.

## Checks and evidence

- CI explicitly initializes the pinned original-source submodule before C++
  reference regeneration; local fast checks and all seven reference generators pass.
- Existing source-derived primitive verifier: 1,618 comparisons pass.
- Six extracted C++ combat fragment cases match Rust cadence, armor adjustment,
  health clipping, clip exhaustion/reload, final ammo and next-shot frame.
- Seven original StateMachine method cases match ordinary/sleeping transitions,
  callbacks, terminal exits/conditional-exit quirks and recursion guards. Five
  selected original AI branch cases match state/flags/shot/ammo/ready every tick.
- Six scheduler cases compare 102 operation snapshots against original heap/wake
  methods and registration/rescheduling fragments, including phases, equality,
  erasure, self-wakes, due-now preservation, saturation and signed sleep fallback.
  The oracle selects the original preserved index-based child-rebalance branch.
- 35 normal tests pass in debug/release, including synthetic CLI fixtures, command
  validation, stop/re-engage, declared probe ordering, cloned worlds, immutable
  configuration in checksums, fixed-delay RNG isolation and trace/timing invariance.
  Scheduled tests verify heap/registration order and Stop before a due Fire update.
- Synthetic viewer playback tests match every headless tick across irregular
  pacing, pause/step/speed changes and deterministic restart. Local Wayland/Vulkan
  checks rendered all four scenarios on Intel Graphics (MTL): every 400-tick
  checksum sequence matched the CLI. Report: `artifacts/viewer-parity.json`.
  This is host agreement, not stock visual/runtime verification.
- Local stock-data probe: 36 shots, target health zero at tick 303; assertions pass.
  `tools/check_combat.py` checks the installed-data event trace against source
  vectors and confirms unchanged results with tracing/timings and benchmark resets.
  The attack fixture also passes: 36 shots, health zero at tick 339, checksum
  `3d89568d`; weapon-only checksum remains `ac82fa96`. Both are fixture results,
  not retail combat outcomes. The scheduled attack reaches zero health at tick 340
  with checksum `0de7d213`; the duel leaves actor 2 alive at health 5 with checksum
  `5b3a4104`. Traces, timings and benchmark repeats agree.
- Forty-three terrain cases compare whole original RefPack/height methods with
  Rust; synthetic raw/RefPack/zlib and malformed-input checks pass. Actual installed
  Tournament Desert bytes and heights agree with extracted original routines.
  The local Intel Vulkan preview renders 30 changing-camera frames and agrees
  with CLI metadata; terrain was visually inspected. Reports:
  `artifacts/terrain-parity.json`, `artifacts/terrain-viewer-parity.json`.
- Four W3D source-derived cases verify original pivot/base updates, matrix
  arithmetic and skinning float bits, including ignored root-local transforms and
  signed zero. Installed Ranger files resolve 16 pivots, 184 vertices and 161
  triangles across body/muzzle meshes; full posed geometry matches the extracted
  original routines (SHA-256
  `3d49239e122ea0d8976d67bd9cfeb41d1854b881c0be07fc3e8ef54e4aba3dff`).
  CLI/model-viewer metadata agree over 30 Intel Vulkan frames; model was visually
  inspected. Reports: `artifacts/model-parity.json`,
  `artifacts/model-viewer-parity.json`. Collision PICKBOX is omitted and reported.
- Formatting/Clippy, seven original C++ reference generators, release build and
  release tests pass. Profiling/package checks are documented in README.
- Earlier content integration: 25,484 effective files and 136 INIs / 549,544
  processed lines. No content readers changed in the combat precursor.
- Existing `stable` reports Rust 1.99.0; use `RUSTUP_TOOLCHAIN=stable` for checks
  without installing an identical named toolchain.

## Known limits

No stock executable has been run as an oracle. The source-derived C++ harness
isolates selected fragments and stubs unrelated engine dependencies. It does not
verify Windows runtime or full object behavior. The probe explicitly bypasses
normal object creation, AI/player attack messages, terrain/range/LOS, facing,
travel, movement, upgrades/veterancy/experience, death callbacks/destruction and
all listed Behavior modules. Selected aim/fire callbacks now run in the second
fixture, with explicit already-aligned/in-range predicates. Older probes retain fixed
per-tick fixture order; the scheduled scope uses the source-derived resident heap
with one Normal-phase module per actor and one-frame sleep returns. Full original
Behavior registration/lifecycles, disabled-mask processing and AI sleep calculation
remain open. Goals/locks/reentrant state callbacks, outer AI, turning/range/LOS and
player command/group handling remain unsupported. A health-zero
event is not full stock death behavior.

Typed INI projection is limited to one stock Ranger Object/default sets and three
explicit virtual files; generic schemas, inheritance and engine-wide definition
load/override order remain open. Unsupported weapon/body fields and full-unit
scenario scope reject before tick zero. Checksums are rsage probe state identities,
not original save/replay/network CRCs. Benchmarks are tiny two-actor workloads,
include timer overhead/idle ticks, and do not establish full-game performance.
Scenario viewing remains a diagram with no authoritative positions. Separate map
inspection loads stock heights only: fixed display diagonals and diagnostic
shading; no gameplay terrain queries, blend/cliff topology, textures, water,
objects. The separate Ranger model preview uses base-pose bone transforms,
original scale and diagnostic shading; material/texture sampling, animations,
model conditions, original visibility/LOD/shadow behavior and gameplay placement
remain open. Original UI/graphics, bots, snapshot persistence,
retail saves/replays and networking remain open.

## Next bounded tasks

Next show actual Ranger model instances driven by the existing shared-core
combat events, with headless execution and unchanged per-tick CLI/viewer checksums.
Keep presentation-only placement explicit until controlled geometry, range and
LOS providers exist. Retain standalone map/model inspection and their original-
routine/hash checks. Then add minimum original texture/material and idle/fire/death
animation readers so state changes are easier to inspect. Continue literal ports
and source-derived checks before expanding each supported slice; see PLAN.md,
`docs/MODELS.md`, `docs/VIEWER.md` and `docs/SOURCE_INDEX.md`.

Continue the headless combat track alongside this: controlled target geometry and
original attack legality/range/LOS predicates, starting with the Ranger non-turret
branch, then normal attack commands/outer AI, real AI sleep calculation and full
module lifecycle order. Keep the full-unit gate open until death selection/variance/
midpoint/effect RNG draws and kill/experience callbacks are implemented and checked.
Every supported scenario must remain runnable in both CLI and viewer with identical
per-tick checksums. Rendering need not wait for full combat parity.
