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
cargo test --profile checked --locked -p rsage-scenario --test installed <full_test_path> -- --exact
cargo test --profile checked --locked -p rsage-sim --test sim <full_test_path> -- --exact
```

Confirm each command runs the intended test; zero selected tests is not validation.
Stock-data tests require `artifacts/stock.json`; a skipped test is not acceptance.
Installed-content tests return early when `profile::local()` returns `None`, so
CI without game data skips them. When a profile exists, loading and mount failures
must still fail the test.
Before committing Rust changes, run `cargo fmt --all --check` and
`cargo clippy --locked -p <crate> --all-targets -- -D warnings` for each changed
crate; `--all-targets` also lints test modules, as CI does. Run these once per
batch, before committing, not after each edit ([Work cadence](#work-cadence)).

Agents never run the whole `installed` binary. Until CI runs with game data,
the user runs it when reviewing a batch of commits:

```bash
cargo test --profile checked --locked -p rsage-scenario --test installed
```

For documentation-only edits, run these individual checks:

```bash
cargo test --profile checked --locked -p rsage-compat --test docs documents_live_in_docs_and_local_links_resolve -- --exact
cargo test --profile checked --locked -p rsage-compat --test docs status_and_next_stay_brief_and_linked -- --exact
```

## Compact diagnostics and gameplay tests

Keep output bounded: save long output under `target/` and inspect the first failure
with `rg -n -m1 -A20 'panicked|^error' target/test.log`.

Query terrain before placing buildings; underground buildings block LOS:

```bash
cargo run --profile checked -p rsage-cli -- assets terrain 'maps/tournament desert/tournament desert.map' --point 600 500
```

Add gameplay tests to the matching `crates/rsage-scenario/tests/installed/` module.
Use `play` (`tests/common/mod.rs`) with a small inline world, recorded messages and
short, tick-anchored expectations. Failures report observed state.

Assert stable, fully ported outcomes: ownership, containment, money, power,
construction, queues, experience and deaths with tick slack. Avoid intermediate
movement, transient altitudes, exact fight health/shot counts and unfinished AI
outcomes. Determinism is rsage's own (D37).

## Viewer frame cost

Evaluate viewer performance headlessly instead of asking for play-tests. This stock
AI-versus-AI skirmish runs the live CPU frame path and its GPU write decisions,
printing per-phase milliseconds, write volume and the slowest frame's top phases
every 30 s of game time, and failing when the deterministic write budget is
exceeded:

```bash
cargo test --profile checked --locked -p rsage-viewer --bin rsage-viewer installed_team_preparation::skirmish_frames_stay_within_the_write_budget -- --exact --nocapture
```

For the GPU side, the same skirmish is drawn through `Renderer::draw` into an
offscreen 1920x1200 texture (no window; agents may run it), waiting for the GPU after
every frame. It prints the CPU phases plus encode, upload, submit (which includes
wgpu's `CommandEncoder::finish`) and gpu (the wait):

```bash
cargo test --profile checked --locked -p rsage-viewer --bin rsage-viewer installed_team_preparation::skirmish_frames_render_offscreen -- --exact --nocapture
```

To reproduce a play-test, replay the session the viewer keeps (the user's latest
play-test, to the tick it reached; [VIEWER](VIEWER.md#input-path)) through the same
frame path and offscreen draw, comparing its phases with that play-test's `perf.log`:

```bash
cargo test --profile checked --locked -p rsage-viewer --bin rsage-viewer installed_team_preparation::latest_session_frames_render_offscreen -- --exact --nocapture
```

To find what a phase spends its time on, sample the same test built with debug
symbols (the `profiling` profile) and read the hottest call paths:

```bash
cargo test --profile profiling --locked -p rsage-viewer --bin rsage-viewer --no-run
cd crates/rsage-viewer && perf record -e cpu-clock:u -F 49 --call-graph dwarf,16384 --user-callchains -o ../../target/perf.data ../../target/profiling/deps/rsage_viewer-<hash> installed_team_preparation::latest_session_frames_render_offscreen --exact --nocapture
perf report -i target/perf.data --no-children --percent-limit 1 --stdio
```

`World::step` has no host clocks (simulation stays clock-free); sample it this way.
Timings vary by machine and are not asserted. The fixed camera and empty HUD
differ from play, and swapchain acquire/present stay unmeasured. The user's
`perf.log` ([VIEWER](VIEWER.md)) confirms those.

## Known setup pitfalls

- Query terrain and set building Z to its height (40 on the Tournament Desert plateau).
- Before adding a struct field, search `Name {` across `crates/`. Use `Default`
  struct updates in tests; defaults do not relax JSON schemas.
- Object scenarios deny unknown fields; the loader strips the host-only `expect`
  before core deserialization.
- IDs created during `play` need construction enabled (`money`, `expect::validate`).
- Step clone lockstep worlds equally.
- Boundary notes are static strings naming gameplay; client FX/sounds are not boundaries.

## Viewer (user only)

The user plays the playable skirmishes (`scenarios/skirmish-play*.json`); agents never
run this launch. Controls: [VIEWER](VIEWER.md).

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json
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
committing them alone.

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
