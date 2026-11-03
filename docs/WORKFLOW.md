# Development, verification and visual checkpoints

Run commands from the repository root. Nothing installs dependencies or modifies
game files. The toolchain is pinned in `rust-toolchain.toml`; if the installed
`stable` toolchain is exactly that version, `RUSTUP_TOOLCHAIN=stable` reuses it.

## Verification

`cargo test` is the only verification harness; `tools/check.sh` adds format and
lint and records timings. Tests use the `checked` profile: release optimization with
debug assertions and integer-overflow panics on, so arithmetic misuse fails loudly.
Without `RSAGE_PROFILE`, `check.sh` ends with a warning that installed-content tests
were skipped; a passing run without it is not pre-commit acceptance. All verification is headless: no window, GPU,
screenshots or visual interaction.

```bash
bash tools/check.sh -p rsage-sim                        # iterate: fmt, clippy, one crate's tests
# Before commit: installed content, the changed crates and the crates testing them.
RSAGE_PROFILE=artifacts/stock.json bash tools/check.sh -p rsage-sim -p rsage-scenario
cargo test --profile checked -p rsage-scenario --test installed scenarios::  # one module of a test binary
# After changing viewer or presentation code, also run the full viewer sweep:
RSAGE_PROFILE=artifacts/stock.json cargo test --profile checked -p rsage-viewer -- --include-ignored
```

Tests that need installed game content skip unless `RSAGE_PROFILE` names a local
content profile (relative to the repository root). They cover every scenario's
assertions and expectations, a
viewer smoke check on one short map scenario, and installed maps, models and clips
against extracted original routines. The viewer's full sweep (every map scenario and
the scripted sandbox sessions) is `#[ignore]`d: it can only break with viewer or
presentation changes, which also get the user's visual review. Those routines run from
`target/reference/<name>/oracle`; build them once, and again after the source
submodule changes:

```bash
git submodule update --init --depth 1 -- assets/CnC_Generals_Zero_Hour
for n in terrain terrain_tiles gameplay_terrain pathfinding w3d materials animation; do
    python3 tools/reference/$n.py --check
done
```

`tools/reference/*.py` generate the committed source-derived vectors that ordinary
tests compare against on every run. Rerun one (with `--check`) only when changing
its harness or the original routine it extracts.

## Compact diagnostics and scenario setup

`check.sh` prints stage summaries or the first 20 diagnostic lines; full logs are
`target/fmt.log`, `target/clippy.log`, `target/test.log`. Set `RSAGE_VERBOSE=1`
for successful-stage output. `-p <crate>` narrows both lint and tests. Failed runs
retain logs and do not append timings.

```bash
cargo run --profile checked -p rsage-cli -- sim run --profile artifacts/stock.json scenarios/base-expansion.json --observe 1,5,6@601,1000 --notes
cargo run --profile checked -p rsage-cli -- sim run --profile artifacts/stock.json scenarios/base-expansion.json --only-fail
cargo run --profile checked -p rsage-cli -- assets terrain --profile artifacts/stock.json 'maps/tournament desert/tournament desert.map' --point 600 500
```

Observations are read-only rows at completed ticks `1..=tick_limit`; IDs absent at
that tick report `object missing`. IDs/ticks are sorted/deduplicated, with at most
10,000 rows. Observing hides successful expectation rows; failures and exit codes
remain. JSON retains all expectations and adds `observations` when requested.
`--notes` prints recorded boundary notes with their original tick/object; JSON
already includes these. `assets terrain --point X Y` supplies logical height,
normal and maximum cell height, so no separate height command or throwaway test
is needed; repeat `--point` for several coordinates.

For a new stock-data scenario, copy `scenarios/base-expansion.json` to a new
`scenarios/<name>.json`, retain its schema/rules/fingerprint and terrain header,
and replace objects, messages, controllers, review and expectations together.
Keep only the enabled systems needed by the outcome. Probe it with `--observe`
before writing tick-anchored expectations. Use `target/` for temporary variants.
A minimal headless object-world template (replace the fingerprint and unit):

```json
{
  "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
  "content_fingerprint": "REPLACE_WITH_PROFILE_FINGERPRINT",
  "seed": 7, "tick_limit": 30,
  "objects": [{"id": 1, "player": 1, "unit": "AmericaInfantryRanger",
    "position": [0, 0, 0], "aim_inputs": {"relative_angle": 0,
    "aim_delta": 0, "preventing_aim": false}, "module_tags": null}],
  "messages": [], "review": "Describe the visible outcome", "expect": []
}
```

Optional host-only `presented` entries, for example
`[{"unit":"AmericaVehicleChinook","ids":[4]}]`, declare runtime-created objects
for the headless viewer sweep. It checks template identity, instance position,
every-tick shared-core checksums, and that every declared ID was seen. Empty
ID groups, zero/duplicate IDs and unknown fields are rejected. This metadata
never enters simulation state. Tests reuse `tests/common/mod.rs` fixture helpers;
retained geometry/physics/movement/supply catalogs live in `World::retained`.

## Known setup pitfalls

- Placed objects are not snapped to ground. Query terrain first and set building
  Z to its height (40 on the Tournament Desert plateau); underground buildings block LOS.
- Before adding a struct field, search `Name {` across `crates/`. Object-world
  `Scenario`, construction `Rules` and `ThingTemplate` implement `Default` for
  Rust scaffolding; use struct updates in tests. Defaults do not relax JSON schemas.
- Object scenarios deny unknown fields. Host-only `review`, `expect`, `controllers`
  and `presented` are stripped in the scenario loader before core deserialization.
- Expectation IDs created during play require construction enabled (`expect::validate`).
- Keep probes within `tick_limit`; step clone lockstep worlds the same number of times.
- Boundary notes use static strings (`&'static str`).
- Add one UAT entry per changed visual outcome after headless checks; remove none
  without user review. Tooling/refactors with unchanged visuals need no new review.

## Timings

Each passing `tools/check.sh` run appends to `artifacts/timings.tsv`: UTC time,
`synthetic` or `installed`, kind, name, duration. Kinds are `step` (fmt+clippy, and
`cargo test` including compilation) and `test` (one row per test binary, run time
only). To review: `sort -t$'\t' -k5 -rn artifacts/timings.tsv | head`. Keep slow
checks in their own test binaries so the log points at them. Timings are local
wall-clock observations, not controlled benchmarks.

## Visual checkpoints (user only)

A scenario file is the contract between agent checks and user review. Each
viewable scenario names a map, its units and commands, a `review` text and
tick-anchored `expect` entries (`tick`, `object`, `see`, plus any of `state`,
`near`/`within`, `health`, `shots`, `min_shots`, `dead`). Agents run
`target/release/rsage sim run --profile artifacts/stock.json <scenario>`, which
prints expectations with PASS/FAIL and the observed state (`--only-fail` hides passes), and the installed
scenario tests require all of them. The user opens the same file:

```bash
cargo run --release -p rsage-viewer -- scenarios/<name>.json --paused
```

AI agents must not execute this launch. When a task adds or changes behaviour, add
or update the scenario's expectations, then add the scenario to [UAT](UAT.md)
with the change and what to inspect. The user removes reviewed entries; agents
keep entries pending until the user reports review or removes them. Controls: [VIEWER](VIEWER.md).

## Work cadence and context budget

1. Start with `python3 tools/context.py`. Retrieve the listed Rust/original symbols with `rg`
   and bounded reads; consult only relevant PLAN/source-index/decision sections.
   After that packet, retrieve only missing context or changed diffs. Batch independent
   reads with bounded output; narrow truncated queries instead of repeating broad reads.
2. Implement one coherent end-to-end increment with explicit parity boundaries.
   Prefer a usable gameplay command/outcome; include its necessary prerequisites.
   An isolated provider or diagnostic view is not the default stopping point. If a
   dependency prevents integration, record the exact boundary and next connection.
   Before choosing NEXT, count the relevant original files and search module dependencies.
   Record rough sub-step sizes; split a task whose first read exposes a 1000+ line
   dependency before promising the whole outcome. Before editing, trace the complete command lifecycle: validation, state transitions,
   callbacks, accounting and cleanup. Identify required dependencies and unresolved
   source questions; audit prerequisites early and include them in the usable outcome.
   NEXT records the outcome, dependencies/unsupported boundaries, acceptance cases and
   first unresolved source question. When ordering matters, keep a short lifecycle
   table with source references in the owning feature document, not a task journal.
   Expose the outcome through a scenario with expectations, not a new viewer mode
   or flag; defer new overlays and presentation work unless necessary. Preserve original semantics without shortcuts.
   Reuse extracted oracle harnesses and generate repetitive bindings mechanically;
   reuse proven small helpers when duplication is evident, without new frameworks.
3. Check affected interface/schema/vertex-layout contracts first, then iterate with
   `bash tools/check.sh -p <crate>` (or a single `cargo test` binary). Run
   `cargo fmt --all` and `cargo clippy --profile checked -p <crate> --all-targets -- -D warnings`
   early, before broad acceptance. Failing
   tests report the first differing tick/field/random state. New behaviour gets a
   Rust test or a scenario expectation, never a separate script. Scratch logs go
   under `target/`; `artifacts/` holds profiles, sessions and `timings.tsv`.
4. Run `RSAGE_PROFILE=artifacts/stock.json bash tools/check.sh -p <crate> ...` for the
   changed crates and their testing dependents once substantive changes settle and
   before committing (`check.sh` has no whole-workspace run). Before this run, finish the acceptance
   matrix and focused checks: success, invalid commands/targets, interruption,
   competing orders, removal and accounting where applicable. Repeat only checks affected
   by a new change, failure or unresolved concern; packaging-only/doc edits do not
   require rerunning unrelated tests. Documentation-only edits use
   `cargo test --profile checked -p rsage-cli --test docs`.
   Give the user the scenario to open in the viewer; agent acceptance stays
   headless and new visual checks go in [UAT](UAT.md) until user review.
5. Update NEXT, the PARITY row and the one owning feature document. Touch other
   documents only for a new durable fact. Do not restate values the checks
   already assert (checksums, shot counts, ticks) in prose.

A compact recovery handoff needs the active outcome, changed files/relevant symbols,
remaining boundaries, completed checks (command, result and log path), exact live
process/session handles and the next unresolved question/action. Verify a handle is
still live before waiting; an observation timeout alone is not a reason to restart.
Keep the recovery handoff in session context; NEXT owns the
active contract; refresh it at task completion. Keep detailed evidence in feature
docs/artifacts and include acceptance commands only where needed to resume.
Do not copy investigation transcripts, temporary commands or all historical
checksums into every document. Avoid dumping generated vectors or stock byte
arrays into context; summarize hashes/counts and retrieve only failing cases.
Keep commentary focused on findings, uncertainty and the next verification.
Token measurements may be recorded if exposed by the host; no fixed savings
percentage is assumed. Compare useful capability delivered and verification time
per checkpoint using `artifacts/timings.tsv` before tuning workflow further. Distinguish
token costs (context reads, carried summaries, handwritten scaffolding) from elapsed
verification time; neither justifies weakening compatibility checks.

Trial these gates on the next complete subsystem. At task completion, briefly review
source rereads, test-authoring mistakes and repeated full checks alongside the existing
timing log. Add tooling only if the trial exposes a recurring gap.

## Repository documents

Markdown and legal documents live in `docs/`; only `AGENTS.md` stays at the root.
Commands run from the repository root. Use repository-relative paths in tools and
relative links within docs. Linux packages retain this `docs/` layout, including
LICENSE and NOTICE. The `docs` test checks root placement and local links.

## Documentation ownership

| Document | Owns | Update when |
|---|---|---|
| NEXT | Active outcome, first reads, acceptance, link to UAT | Task changes |
| UAT | Pending user visual reviews | Agents add changed outcomes; user removes reviewed entries |
| STATUS | Compact capability/link index | Available capabilities change |
| PLAN | Milestones and long-term architecture requirements | Roadmap changes |
| Feature docs | Detailed supported behavior, limitations and evidence | That feature changes |
| PARITY | Coverage status and evidence links | Coverage changes |
| SOURCE_INDEX | Original/Rust entry points and verification links | Source mapping changes |
| DECISIONS | Durable choices and their tradeoffs | A new choice is settled |
| README | Setup and entry points | Setup/entry points change |

Do not copy the current task, visual-review state, or verification journal across
these documents. Preserve historical evidence with its original scope/date.
The `docs` test enforces brief budgets and required links/headings; it does
not attempt to infer semantic duplication from prose.

## Bounded task context

```bash
python3 tools/context.py
python3 tools/context.py --section docs/WORKFLOW.md 'Documentation ownership'
python3 tools/context.py --symbol crates/rsage-scenario/src/lib.rs load_with_vfs
python3 tools/context.py --symbol crates/rsage-scenario/src/lib.rs load_with_vfs --lines 35
python3 tools/context.py --range crates/rsage-scenario/src/lib.rs 41 60
python3 tools/context.py --output target/context/current.md
```

Without selectors, the packet contains STATUS/NEXT; UAT stays outside the packet.
Read UAT only when adding or handling reviews. With `--section`, `--symbol` or `--range`,
only the requested excerpts are included; the initial brief is not repeated.
Packets include current file SHA-256 and numbered lines. Requested sections end at
the next sibling heading; symbol searches show at most three anchors with three
preceding lines and `--lines N` lines starting at each match (default 16).
`--range PATH A B` selects inclusive numbered lines and rejects invalid bounds. Missing
anchors fail instead of silently using stale line numbers. Default budgets are 260
lines/24,000 characters; truncation is explicit. Original source is opt-in via an
exact file/symbol, never copied into committed task fixtures. Output files stay in
`target/`. Rebuild packets after relevant edits; they are context, not parity proof.
Default `rg` excludes assets/reference trees through `.rgignore`; explicitly use
`rg --no-ignore <pattern> assets/<tree>/<path>` for targeted original-source reads.
