# Development and verification

Run commands from the repository root. Nothing installs dependencies or modifies
game files. The toolchain is pinned in `rust-toolchain.toml`.

## Verification

`cargo test` is the only verification harness. Agents select the crates a change
affects with `-p` (CI alone runs the whole workspace, without game data) and use the
`checked` profile: release optimization with debug assertions and integer-overflow
panics on. Tests that need game data use `artifacts/stock.json`, found from the current
directory upwards; without it they warn, print `skipped` and pass, and such a run is
not pre-commit acceptance. Gameplay is checked
by installed tests (D35). All verification is headless: no window, GPU, screenshots
or visual interaction.

```bash
cargo test --profile checked --locked -p rsage-sim      # iterate on the crate you change
# Before commit: format, lint, then the changed crates and the crates testing them.
cargo fmt --all --check
cargo clippy --locked -p rsage-sim -p rsage-scenario --all-targets -- -D warnings
cargo test --profile checked --locked -p rsage-sim -p rsage-scenario
cargo test --profile checked -p rsage-scenario --test installed combat::  # one module
cargo test -p rsage-compat --test docs   # documentation-only edits
```

The game-data tests compare installed maps, models and clips against original
routines built into `target/reference/` ([README](README.md#test) has the
build loop). `tools/*.py` also generate the committed source-derived vectors
that ordinary tests compare against; rerun one (with `--check`) only when changing
its harness or the original routine it extracts.

## Compact diagnostics and gameplay tests

Keep test output bounded: redirect long runs to a log under `target/` and read only the
first failure (`grep -n -m1 -A20 'panicked\|^error' target/test.log`).

```bash
cargo run --profile checked -p rsage-cli -- assets terrain 'maps/tournament desert/tournament desert.map' --point 600 500
```

`assets terrain --point X Y` supplies logical height,
normal and maximum cell height, so no separate height command or throwaway test
is needed; repeat `--point` for several coordinates.

A new gameplay check is a test in the matching `crates/rsage-scenario/tests/installed/`
module that calls `play` (`tests/common/mod.rs`) with the objects, the recorded messages
and tick-anchored `expect` entries (`tick`, `object`, `see`, plus any field of
`expect::Expectation`). `play` runs to the last expectation, so keep the world small and
the ticks short; a failing run lists each failing expectation with the observed state,
which also serves as the probe before writing tick-anchored values.

Pin only fully ported behavior that porting other systems will not move, so failures
mean regressions: end states checked with tick slack (deaths as `removed` well after
they happen), ownership, containment, fixed-cost money and power, construction and queue
progress, experience and level. Do not pin intermediate positions or states of ground
movers (collisions and repaths move them), exact health or shot totals of fights with return fire,
transient altitudes, or the skirmish AI's outcomes while its scripts are partly ported.

## Known setup pitfalls

- Placed objects are not snapped to ground. Query terrain first and set building
  Z to its height (40 on the Tournament Desert plateau); underground buildings block LOS.
- Before adding a struct field, search `Name {` across `crates/`. Object-world
  `Scenario`, construction `Rules` and `ThingTemplate` implement `Default` for
  Rust scaffolding; use struct updates in tests. Defaults do not relax JSON schemas.
- Object scenarios deny unknown fields. Host-only `review`, `expect`
  and `presented` are stripped in the scenario loader before core deserialization.
- Expectation IDs created during play require construction enabled (`play`'s `money`,
  `expect::validate`).
- Step clone lockstep worlds the same number of times.
- Boundary notes use static strings (`&'static str`) and name gameplay only;
  client-only FX and sounds are not boundaries.

## Viewer (user only)

The user plays the playable skirmishes (`scenarios/skirmish-play*.json`); agents never
run this launch. Controls: [VIEWER](VIEWER.md).

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json
```

## Work cadence

1. Size the task: count the relevant original files and module dependencies; split
   a task whose first read exposes a 1000+ line dependency before promising the
   whole outcome. Before editing, trace the complete command lifecycle: validation,
   state transitions, callbacks, accounting and cleanup. When ordering matters, keep a
   short lifecycle table with source references in the owning feature document.
2. Check affected interface/schema/vertex-layout contracts first, then iterate with
   `cargo test --profile checked -p <crate>` or one test module. New behaviour gets a
   Rust test (a gameplay test for stock-data behavior), never a separate script. Scratch
   logs go under `target/`; `artifacts/` holds profiles and sessions.
3. Acceptance matrix: cover success, invalid commands/targets, interruption,
   competing orders, removal and accounting where they apply. Then run the pre-commit
   check once (see Verification); repeat only checks a later change or failure affects.
4. Update the documents as the ownership table below says, and rewrite NEXT for the
   following task. Do not restate values the checks already assert (checksums, shot
   counts, ticks) in prose.
5. Commit. The message is the change log: what now plays differently, the ported
   source and the boundaries left.

## Documentation ownership

Each fact has one owner. The feature doc describes current behavior, limits and
evidence, and the gameplay tests' `expect` entries prove it; every other document holds
at most one line and a link. History lives only in commit messages. Markdown and legal
documents live in `docs/`; only `AGENTS.md` stays at the root. The `docs` test checks
placement, local links and the STATUS/NEXT budgets.

| Owner | Owns | A task changes it |
|---|---|---|
| Commit message | Change log: what now plays differently, ported source, boundaries left | Every commit |
| NEXT | The following task: outcome, first reads, acceptance; no finished work | Rewritten in every commit |
| STATUS | One row per capability: status, evidence, owning doc | Only when a capability or its status changes |
| Feature docs | Current behavior, boundaries, lifecycle tables, evidence | When that feature changes |
| SOURCE_INDEX | One row per subsystem: original files, Rust modules, doc | When a subsystem is added |
| DECISIONS | Durable choices and their tradeoffs | When a new choice is settled |
| PLAN | Milestones and long-term requirements | When the roadmap changes |
| README | Setup, build, play and test commands | When setup changes |
| CLI | Every command-line tool: usage and purpose | When a command or flag changes |
| CI | The self-hosted runner and its workflow | When the CI setup changes |

Default `rg` excludes the reference trees and generated vectors through `.rgignore`;
explicitly use `rg --no-ignore <pattern> assets/<tree>/<path>` for targeted
original-source reads.
