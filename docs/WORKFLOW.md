# Development and verification

Run commands from the repository root with the pinned toolchain. Keep game files
and reference sources read-only.

## Verification

Before starting, check the latest CI run (`gh run list -L1`); a red master is the
first task. Use the `checked` profile (optimized, with debug assertions and overflow
checks).

For each changed crate, run all of its synthetic tests, which is what CI runs; they
take seconds. `RGENERALS_NO_ASSETS` makes every installed-content test skip:

```bash
RGENERALS_NO_ASSETS=1 cargo test --profile checked --locked -p <crate>
```

For gameplay changes, also run the affected stock-data tests by full name. Never run
the whole `installed` binary or broad filters over it:

```bash
cargo test --profile checked --locked -p rgenerals-scenario --test installed <full_test_path> -- --exact
```

Confirm each command runs the intended test; zero selected tests is not validation.
Stock-data tests require `assets/ZeroHour` and `assets/Generals`; a skipped test is
not acceptance. Installed-content tests return early when `install::local()` returns
`None`, so CI without game data skips them. When the game data exists, loading and
mount failures must still fail the test.
Before committing Rust changes, run `cargo fmt --all --check` and
`cargo clippy --locked -p <crate> --all-targets -- -D warnings` for each changed
crate. Run these once per batch, before committing ([Work cadence](#work-cadence)).

The user runs the whole `installed` binary when reviewing a batch of commits. The
48,000-frame AI matches (`skirmish::map_match_backlogs`, `skirmish::hard_*`,
`skirmish::shockwave_match_backlogs`) are ignored by default; run them with
`-- --ignored` when AI or script code changes. ShockWave tests need
`assets/Mods/ShockWave` and skip without it:

```bash
cargo test --profile checked --locked -p rgenerals-scenario --test installed
```

For documentation-only edits, run the `docs` checks:

```bash
cargo test --profile checked --locked -p rgenerals-compat --test reference docs::
```

## Compact diagnostics and gameplay tests

Keep output bounded: overwrite the single `target/test.log` with long output and
inspect the first failure with `rg -n -m1 -A20 'panicked|^error' target/test.log`.
Never copy sources under `target/`; remove probes and D23 throwaway generators there
when the task ends.

Query terrain before placing buildings; underground buildings block LOS:

```bash
cargo run --profile checked -p rgenerals-cli -- assets terrain 'maps/tournament desert/tournament desert.map' --point 600 500
```

Add gameplay tests to the matching `crates/rgenerals-scenario/tests/installed/` module.
Use `play` (`tests/common/mod.rs`) with a small inline world, recorded messages and
short, tick-anchored expectations. Failures report observed state.

Assert stable, fully ported outcomes: ownership, containment, money, power,
construction, queues, experience and deaths with tick slack. Avoid intermediate
movement, transient altitudes, exact fight health/shot counts and unfinished AI
outcomes. Determinism is rgenerals's own (D37).

A failure must mean a regression, never an intended change elsewhere. Pin an exact
number only when the original source or INI fixes it (one hit's damage, a rate from
time 0, a bone, a parking space, a cruise height); otherwise state the behavior with
`damaged`, `min_health`/`max_health`, `min_altitude`/`max_altitude` and the default
`near` slack (20). Never pin who wins a long AI match or script a human's orders
through a whole mission: both move with every balance or AI change.

## Known setup pitfalls

- Query terrain and set building Z to its height (40 on the Tournament Desert plateau).
- Before adding a struct field, search `Name {` across `crates/`. Use `Default`
  struct updates in tests; defaults do not relax JSON schemas.
- Object scenarios deny unknown fields; the loader strips the host-only `expect`
  before core deserialization.
- IDs created during `play` need construction enabled (`money`, `expect::validate`).
- Step clone lockstep worlds equally.
- Boundary notes are static strings naming gameplay; client FX/sounds are not boundaries.

## Game client (user only)

Agents never launch the game client; [GAME](GAME.md#running-the-game-client) has the
commands to give the user.

## Work cadence

Work in large batches. Each task should land a whole player-visible feature or a
group of related fixes, not one small refinement at a time.

1. Read all the original source the task needs up front, then implement the whole
   change across every affected crate in one pass. Do not stop to build or test
   after each edit; use `cargo check` only when the type errors would otherwise
   pile up.
2. Write the focused tests for all changed behavior and applicable failure,
   interruption, removal and accounting cases together, then run the specific
   checks above once for the batch. Fix failures, and rerun only the checks they
   affect.
3. Update the owning documents, and NEXT when the following task changes, then
   make one commit for the batch (split only unrelated changes); keep history in
   the commit message.

Skip cosmetic polish, speculative refactors and repeated re-verification of
unchanged code. Fold small follow-up fixes into the next batch instead of
committing them alone. Do not commit investigations that change nothing for the
player; a known difference gets one sentence in its feature doc.

## Documentation ownership

Each fact has one owner. The feature doc describes current behavior, limits and
evidence, and the gameplay tests' `expect` entries prove it; every other document holds
at most one line and a link. History lives only in commit messages. Markdown and legal
documents live in `docs/`; only `AGENTS.md` stays at the root. The `docs` test checks
placement, local links and the STATUS/NEXT budgets.

| Owner | Owns | A task changes it |
|---|---|---|
| Commit message | Change log: what now plays differently, ported source, boundaries left | Every commit |
| NEXT | The following task: outcome, first reads, acceptance; no finished work | Rewritten when the following task changes |
| STATUS | Which milestones are done and active; one row per capability: status, evidence, owning doc | Only when a milestone, capability or its status changes |
| PLAN | Milestone definitions and long-term requirements, not their state | When the roadmap changes |
| Feature docs | A short summary of current behavior, its "Not ported" boundaries and evidence; never restate code | When a boundary or player-visible limit changes |
| SOURCE_INDEX | One row per subsystem: original files, Rust modules, doc | When a subsystem is added |
| DECISIONS | Durable choices and their tradeoffs | When a new choice is settled |
| README | Setup, build, play and test commands | When setup changes |
| CLI | Every command-line tool: usage and purpose | When a command or flag changes |

Default `rg` excludes the reference trees through `.rgignore`;
explicitly use `rg --no-ignore <pattern> assets/<tree>/<path>` for targeted
original-source reads.
