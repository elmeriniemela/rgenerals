# Implementation status

## Current deliverable

Milestone 1's compatibility toolkit plus two milestone 2 precursors:
`rsage sim run` / `sim bench` run the weapon/body fixture and the next layer's
source-derived aim/fire attack-state fixture using projected stock Ranger values.
This is not yet full two-unit gameplay. See [weapon/body scope](docs/COMBAT.md)
and [attack-state scope and next dependency](docs/ATTACK.md).

Release binary: `target/release/rsage`. Ready scenario:
`scenarios/ranger-weapon-body.json` and `scenarios/ranger-attack-states.json`.
Packaging includes both scenarios without game
content: `bash tools/package-linux.sh`.

The local `artifacts/stock.json` captures 38 archives, 26,268 entries, 353 loose
files; its audit found 959 overridden paths and no structural findings. These
are inventory evidence, not executable/version authentication.

## Checks and evidence

- CI explicitly initializes the pinned original-source submodule before C++
  reference regeneration; local fast checks and both generators pass after the fix.
- Existing source-derived primitive verifier: 1,618 comparisons pass.
- Six extracted C++ combat fragment cases match Rust cadence, armor adjustment,
  health clipping, clip exhaustion/reload, final ammo and next-shot frame.
- Seven original StateMachine method cases match ordinary/sleeping transitions,
  callbacks, terminal exits/conditional-exit quirks and recursion guards. Five
  selected original AI branch cases match state/flags/shot/ammo/ready every tick.
- 24 normal tests pass in debug/release, including synthetic CLI fixtures, command
  validation, stop/re-engage, declared probe ordering, cloned worlds, immutable
  configuration in checksums, fixed-delay RNG isolation and trace/timing invariance.
- Local stock-data probe: 36 shots, target health zero at tick 303; assertions pass.
  `tools/check_combat.py` checks the installed-data event trace against source
  vectors and confirms unchanged results with tracing/timings and benchmark resets.
  The attack fixture also passes: 36 shots, health zero at tick 339, checksum
  `3d89568d`; weapon-only checksum remains `ac82fa96`. Both are fixture results,
  not retail combat outcomes.
- Formatting/Clippy, four original C++ reference generators, release build and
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
fixture, with explicit already-aligned/in-range predicates and fixed per-tick
fixture order. Goals/locks/reentrant state callbacks, outer AI, real heap scheduling,
turning/range/LOS and player command/group handling remain unsupported. A health-zero
event is not full stock death behavior.

Typed INI projection is limited to one stock Ranger Object/default sets and three
explicit virtual files; generic schemas, inheritance and engine-wide definition
load/override order remain open. Unsupported weapon/body fields and full-unit
scenario scope reject before tick zero. Checksums are rsage probe state identities,
not original save/replay/network CRCs. Benchmarks are tiny two-actor workloads,
include timer overhead/idle ticks, and do not establish full-game performance.
Maps/rendering, bots, snapshots, retail saves/replays and networking remain open.

## Next bounded task

Port the original sleepy-update heap before claiming retail actor update order:
packed frame/phase priorities, registration wake-up behavior, heap tie/rebalance
rules, rescheduling and command-triggered wake-ups. See `docs/SOURCE_INDEX.md` for
exact symbols. Then connect controlled geometry/range/LOS and normal attack
commands/outer AI. Keep fixture states as regression checks. Death behavior must
include original weighted selection, singleton variance/midpoint RNG draws, phase
effects, and required kill/experience callbacks. Complete this full-unit gate
before moving to milestone 3's Linux map explorer.
