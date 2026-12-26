# Development and verification

Run commands from the repository root with the pinned toolchain. Keep game files
and reference sources read-only.

## Verification

Run only specific unit tests relevant to the change, selected by full name with
`--exact`. For gameplay changes, also select individual stock-data gameplay tests.
Never run full suites, whole-crate tests, workspace tests or broad module filters.
Use the `checked` profile (optimized, with debug assertions and overflow checks).

```bash
cargo test --profile checked --locked -p <crate> --lib <full_test_path> -- --exact
cargo test --profile checked --locked -p rgenerals-scenario --test installed <full_test_path> -- --exact
cargo test --profile checked --locked -p rgenerals-sim --test sim <full_test_path> -- --exact
```

Confirm each command runs the intended test; zero selected tests is not validation.
Stock-data tests require `assets/ZeroHour` and `assets/Generals`; a skipped test is
not acceptance. Installed-content tests return early when `install::local()` returns
`None`, so CI without game data skips them. When the game data exists, loading and
mount failures must still fail the test.
Before committing Rust changes, run `cargo fmt --all --check` and
`cargo clippy --locked -p <crate> --all-targets -- -D warnings` for each changed
crate; `--all-targets` also lints test modules, as CI does. Run these once per
batch, before committing, not after each edit ([Work cadence](#work-cadence)).

Agents never run the whole `installed` binary. Until CI runs with game data,
the user runs it when reviewing a batch of commits:

```bash
cargo test --profile checked --locked -p rgenerals-scenario --test installed
```

For documentation-only edits, run these individual checks:

```bash
cargo test --profile checked --locked -p rgenerals-compat --test reference docs::documents_live_in_docs_and_local_links_resolve -- --exact
cargo test --profile checked --locked -p rgenerals-compat --test reference docs::status_and_next_stay_brief_and_linked -- --exact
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

The playable skirmishes (`scenarios/skirmish-play*.json`) launch the game client; agents
never run this launch. Controls: [GAME](GAME.md).

```bash
cargo run --release -p rgenerals-game -- scenarios/skirmish-play-usa.json
```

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
| STATUS | One row per capability: status, evidence, owning doc | Only when a capability or its status changes |
| Feature docs | Current behavior, boundaries, lifecycle tables, evidence | When that feature changes |
| SOURCE_INDEX | One row per subsystem: original files, Rust modules, doc | When a subsystem is added |
| DECISIONS | Durable choices and their tradeoffs | When a new choice is settled |
| PLAN | Milestones and long-term requirements | When the roadmap changes |
| README | Setup, build, play and test commands | When setup changes |
| CLI | Every command-line tool: usage and purpose | When a command or flag changes |

Default `rg` excludes the reference trees through `.rgignore`;
explicitly use `rg --no-ignore <pattern> assets/<tree>/<path>` for targeted
original-source reads.
