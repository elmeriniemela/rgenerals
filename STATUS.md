# Implementation status

## Current deliverable

Milestone 1's compatibility toolkit plus the first runnable milestone 2 precursor:
`rsage sim run` / `sim bench` execute an explicit deterministic weapon/body probe
using projected stock Ranger definitions. This is not yet the full two-unit
combat milestone. See [scope and usage](docs/COMBAT.md).

Release binary: `target/release/rsage`. Ready scenario:
`scenarios/ranger-weapon-body.json`. Packaging includes that scenario without game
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
- 20 normal tests pass in debug/release, including synthetic CLI fixtures, command
  validation, stop/re-engage, declared probe ordering, cloned worlds, immutable
  configuration in checksums, fixed-delay RNG isolation and trace/timing invariance.
- Local stock-data probe: 36 shots, target health zero at tick 303; assertions pass.
  `tools/check_combat.py` checks the installed-data event trace against source
  vectors and confirms unchanged results with tracing/timings and benchmark resets.
- Formatting/Clippy, both original C++ reference generators, release build and
  release tests pass. Profiling/package checks are documented in README.
- Earlier content integration: 25,484 effective files and 136 INIs / 549,544
  processed lines. No content readers changed in the combat precursor.
- Existing `stable` reports Rust 1.99.0; use `RUSTUP_TOOLCHAIN=stable` for checks
  without installing an identical named toolchain.
- Git metadata is inaccessible in the tool sandbox; no staging or commits performed.

## Known limits

No stock executable has been run as an oracle. The source-derived C++ harness
isolates selected fragments and stubs unrelated engine dependencies. It does not
verify Windows runtime or full object behavior. The probe explicitly bypasses
normal object creation, AI/player attack messages, terrain/range/LOS, facing,
travel, movement, upgrades/veterancy/experience, death callbacks/destruction and
all listed Behavior modules. A health-zero event is not full stock death behavior.

Typed INI projection is limited to one stock Ranger Object/default sets and three
explicit virtual files; generic schemas, inheritance and engine-wide definition
load/override order remain open. Unsupported weapon/body fields and full-unit
scenario scope reject before tick zero. Checksums are rsage probe state identities,
not original save/replay/network CRCs. Benchmarks are tiny two-actor workloads,
include timer overhead/idle ticks, and do not establish full-game performance.
Maps/rendering, bots, snapshots, retail saves/replays and networking remain open.

## Next bounded task

Finish milestone 2's full-unit combat gate: trace normal attack commands into
AIUpdate/attack states, weapon readiness/pre-fire, actual object scheduling and
controlled terrain/range/LOS. Implement the required body callbacks, kill/experience
handling and normal SlowDeathBehavior dependencies; explicitly establish which
other modules can remain inactive in the supported scenario. Use the existing
probe as a lower-layer regression test, and add a separate full-unit scenario
with its own reference evidence. Then proceed to milestone 3's Linux map explorer.
