# Development, verification and visual checkpoints

Run commands from the repository root. Nothing installs dependencies or modifies
game files. The toolchain is pinned in `rust-toolchain.toml`.

## Verification

`cargo test` is the only verification harness; `tools/check.sh` runs fmt, clippy and
the tests of the crates named with `-p` (there is no whole-workspace run) in the
`checked` profile: release optimization with debug assertions and integer-overflow
panics on. Tests that need game data skip unless `RSAGE_PROFILE` names a content
profile; `check.sh` then ends with a warning, and such a run is not pre-commit
acceptance. Scenarios are not tests (D34). All verification is headless: no window,
GPU, screenshots or visual interaction.

```bash
bash tools/check.sh -p rsage-sim          # iterate on the crate you change
# Before commit: game data, the changed crates and the crates testing them.
RSAGE_PROFILE=artifacts/stock.json bash tools/check.sh -p rsage-sim -p rsage-scenario
cargo test --profile checked -p rsage-scenario --test installed content::  # one module
target/release/rsage sim run --profile artifacts/stock.json scenarios/<name>.json --only-fail
cargo test --profile checked -p rsage-cli --test docs   # documentation-only edits
```

The game-data tests compare installed maps, models and clips against original
routines built into `target/reference/` ([README](README.md#run-the-tests) has the
build loop). `tools/reference/*.py` also generate the committed source-derived vectors
that ordinary tests compare against; rerun one (with `--check`) only when changing
its harness or the original routine it extracts.

## Compact diagnostics and scenario setup

`check.sh` prints stage summaries or the first 20 diagnostic lines; full logs are
`target/fmt.log`, `target/clippy.log`, `target/test.log`. Set `RSAGE_VERBOSE=1`
for successful-stage output. Failed runs retain logs and do not append timings.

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
for the viewer. Empty
ID groups, zero/duplicate IDs and unknown fields are rejected. This metadata
never enters simulation state. Retained geometry/physics/movement/supply catalogs live in `World::retained`.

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
only). To review: `sort -t$'\t' -k5 -rn artifacts/timings.tsv | head`. Timings are
local wall-clock observations, not controlled benchmarks.

## Visual checkpoints (user only)

A scenario file is the contract between agent checks and user review. Each
viewable scenario names a map, its units and commands, a `review` text and
tick-anchored `expect` entries (`tick`, `object`, `see`, plus any of `state`,
`near`/`within`, `health`, `shots`, `min_shots`, `dead`). Agents check it with
`rsage sim run` (above); the user opens the same file:

```bash
cargo run --release -p rsage-viewer -- scenarios/<name>.json --paused
```

AI agents must not execute this launch. When a task adds or changes behaviour, add
or update the scenario's expectations, then add the scenario to [UAT](UAT.md)
with the change and what to inspect. The user removes reviewed entries; agents
keep entries pending until the user reports review or removes them. Controls: [VIEWER](VIEWER.md).

## Work cadence

1. Size the task: count the relevant original files and module dependencies; split
   a task whose first read exposes a 1000+ line dependency before promising the
   whole outcome. Before editing, trace the complete command lifecycle: validation,
   state transitions, callbacks, accounting and cleanup. NEXT records the outcome,
   unsupported boundaries, acceptance cases and the first unresolved source question.
   When ordering matters, keep a short lifecycle table with source references in the
   owning feature document.
2. Check affected interface/schema/vertex-layout contracts first, then iterate with
   `bash tools/check.sh -p <crate>` or one test module. New behaviour gets a Rust test
   or a scenario expectation, never a separate script. Scratch logs go under
   `target/`; `artifacts/` holds profiles, sessions and `timings.tsv`.
3. Acceptance matrix: cover success, invalid commands/targets, interruption,
   competing orders, removal and accounting where they apply. Then run the pre-commit
   check and the affected scenario once (see Verification); repeat only checks a
   later change or failure affects. Give the user the scenario to open in the viewer
   and add it to [UAT](UAT.md).
4. Update NEXT, the PARITY row and the one owning feature document. Touch other
   documents only for a new durable fact. Do not restate values the checks
   already assert (checksums, shot counts, ticks) in prose.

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

Default `rg` excludes assets/reference trees through `.rgignore`; explicitly use
`rg --no-ignore <pattern> assets/<tree>/<path>` for targeted original-source reads.
