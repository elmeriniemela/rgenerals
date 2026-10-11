# Development, verification and visual checkpoints

Run these repository workflows from the repository root. They wrap existing
commands; direct CLI/verification scripts remain supported. No dependencies are
installed or game files modified. The launcher/runner use an explicitly selected
Rust toolchain, or reuse installed stable only when its version exactly matches
`rust-toolchain.toml`. Otherwise Rustup's normal pinned-toolchain rules apply.

## Verification

```bash
python3 tools/verify.py                         # tooling tests + existing fast check
python3 tools/verify.py --component models      # affected checks + W3D source oracle
python3 tools/verify.py --component models --profile artifacts/stock.json
python3 tools/verify.py --full                   # all source suites + debug/release checks/build
python3 tools/verify.py --full --profile artifacts/stock.json
python3 tools/verify.py --component models --dry-run
```

Initialize the original-source submodule before reference checks:
`git submodule update --init --depth 1 -- assets/CnC_Generals_Zero_Hour`.
Components are `assets`, `compat`, `combat`, `terrain`, `models`, `viewer`.

| Selection | Development scope | With local profile (headless) |
|---|---|---|
| Default | Workflow tests + unchanged `tools/check.sh` | Use a component or full for local checks |
| assets | Asset/CLI suites; primitive, terrain and W3D references | Installation, terrain, model; asset comparisons |
| compat | Compat/CLI suites; primitive reference | Content-independent |
| combat | Sim/scenario/CLI suites; combat/state/scheduler/geometry references | Stock combat checks; all scenario presentation comparisons |
| terrain | Height reader tests, host compile/playback tests, terrain reference | Original installed heights; height metadata |
| models | W3D reader tests, host compile/playback tests, W3D reference | Original installed pose; pose metadata |
| viewer | Viewer tests; terrain/W3D references | Terrain/model data checks and diagram/combat presentation preparation |
| full | All existing fast/reference/release suites and one release build | All local checks; all scenario/terrain/pose metadatas |

Focused checks do not replace full acceptance. `--profile` triggers the release
build before integration. All verification is headless: no graphical desktop,
GPU/window launch, screenshots or visual interaction. The former `--viewer` GPU
switch was removed from the verifier and asset checkers. `check_viewer.py` now
runs headless asset serialization and per-tick presentation comparisons.
Existing lower-level scripts remain available: `check.sh`, `reference/*.py --check`,
`check_installation.py`, `check_combat.py`, `check_viewer.py`, `check_terrain.py`,
`check_model.py` (local scripts use `--profile`).

Each run creates a unique `artifacts/verification/<run>/` containing complete
stdout/stderr logs and `summary.json`: exact commands, step status/exit code,
elapsed seconds, scope, profile, toolchain override and Git HEAD/dirty indicator.
Console output shows step progress and short results. Failures print bounded log
tails, return nonzero and leave later steps marked `not_run`; timeout and Ctrl-C
also stop the runner's child process group. Default timeout is 600 seconds per
step; change it with `--timeout`. `--output` accepts a new directory under
`artifacts/` and refuses existing directories. `--dry-run` executes nothing and
creates no files. There is no persistent verification cache or pass reuse.

Installed suites run together through `tools/check_batch.py`. Each CLI/viewer host
verifies each profile once per process and reuses its read-only VFS; world state is
fresh for every simulation request/repeat. Profiles, scenarios and installation files must remain unchanged
during a run; restart verification after changing inputs. Independent C++ source
oracles and the installation Rust tests still execute. CLI asset reports and traced
scenario baselines are shared in memory within the run; plain/timed/benchmark runs
always execute independently. The viewer executes every requested presentation.
Decoded viewer scenes are still rebuilt per request; this first batch optimization
removes repeated mount/hash/process costs without sharing mutable presentation state.

The report groups installed suites into one `installed-batch` step. Its log records
RUN/PASS and elapsed time for each suite; failure stops the batch and remaining
suites never print PASS. The outer timeout covers the entire installed batch.
Lower-level scripts use the same host batching when run individually.

```bash
python3 tools/check_batch.py --profile artifacts/stock.json --suite combat --suite viewer
```

The report's revision/dirty indicator is context, not proof of identical dirty
file contents. Profile/content hashes and per-tick comparisons remain the actual
integration evidence. Reports measure wall time and check outcomes; they do not
invent token usage or measure full-game performance.

## Visual checkpoints (user only)

AI agents must not execute these launches. Once implementation and headless
verification are ready, provide commands for the user to try and report visual
results. Record visual verification as pending until the user reports it.

```bash
python3 tools/demo.py combat --build --paused  # live Rangers on terrain, user launch
python3 tools/demo.py combat --scenario scenarios/ranger-range-boundary.json --paused
python3 tools/demo.py model                    # single Ranger base-pose preview
python3 tools/demo.py terrain                  # full stock map inspection
python3 tools/demo.py scenario --paused        # scheduled duel diagram
python3 tools/demo.py scenario --scenario scenarios/ranger-attack-states.json
```

Default content profile is `artifacts/stock.json`; override with `--profile`.
Map/model defaults are Tournament Desert and AIRngr_SKN; override with `--map`
and `--model`. `--build` compiles the release viewer; omit it to launch the existing
binary immediately. Use it again after code changes. `--dry-run` prints the launch
command. Full controls and presentation limits live in [VIEWER](VIEWER.md),
[TERRAIN](TERRAIN.md) and [MODELS](MODELS.md). Packaged releases use `rsage-viewer`
directly; Python workflow scripts are development tools, not part of that archive.

## Work cadence and context budget

1. Start with `python3 tools/context.py`. Retrieve the listed Rust/original symbols with `rg`
   and bounded reads; consult only relevant PLAN/source-index/decision sections.
   After that packet, retrieve only missing context or changed diffs. Batch independent
   reads with bounded output; narrow truncated queries instead of repeating broad reads.
2. Implement one coherent end-to-end increment with explicit parity boundaries.
   Prefer a usable gameplay command/outcome; include its necessary prerequisites.
   An isolated provider or diagnostic demo is not the default stopping point. If a
   dependency prevents integration, record the exact boundary and next connection.
   Define required behavior, source symbols, prerequisites, acceptance and exclusions.
   Reuse existing demos/diagnostics; defer new overlays and presentation work unless
   necessary for the active outcome. Preserve original semantics without shortcuts.
   Reuse extracted oracle harnesses and generate repetitive bindings mechanically;
   reuse proven small helpers when duplication is evident, without new frameworks.
3. Check affected interface/schema/vertex-layout contracts first, then run focused
   component checks while editing. Compare shared data/serialization headlessly
   without windows or a GPU. Save full logs and expose only bounded failure details,
   including the first differing tick/field/random state.
4. Run full acceptance once substantive changes settle. Repeat only checks affected
   by a new change, failure or unresolved concern; packaging-only/doc edits do not
   require rerunning unrelated oracles. Documentation-only edits use
   `python3 tools/check_docs.py`; changed packaging needs its affected checks.
   Give the user commands to inspect new behavior in the existing demo;
   agent acceptance stays headless and user visual review remains pending.
5. Update the canonical feature document and parity row when behavior changes;
   keep README as an entry point, PLAN as a roadmap, STATUS as compact current
   state, NEXT as the next contract, and DECISIONS for actual settled choices.

A compact handoff needs the active outcome, changed files/relevant symbols, remaining
boundaries, latest check results/report paths and one next action. NEXT owns the
active contract; refresh it at task completion. Keep detailed evidence in feature
docs/artifacts and include acceptance commands only where needed to resume.
Do not copy investigation transcripts, temporary commands or all historical
checksums into every document. Avoid dumping generated vectors or stock byte
arrays into context; summarize hashes/counts and retrieve only failing cases.
Keep commentary focused on findings, uncertainty and the next verification.
Token measurements may be recorded if exposed by the host; no fixed savings
percentage is assumed. Compare useful capability delivered and verification time
per checkpoint using the saved reports before tuning workflow further. Distinguish
token costs (context reads, carried summaries, handwritten scaffolding) from elapsed
verification time; neither justifies weakening compatibility checks.

## Repository documents

Markdown and legal documents live in `docs/`; only `AGENTS.md` stays at the root.
Commands run from the repository root. Use repository-relative paths in tools and
relative links within docs. Linux packages retain this `docs/` layout, including
LICENSE and NOTICE. `tools/check_docs.py` checks root placement and local links.

## Documentation ownership

| Document | Owns | Update when |
|---|---|---|
| NEXT | Active outcome, first reads, acceptance, user visual-review state | Task or review state changes |
| STATUS | Compact capability/link index | Available capabilities change |
| PLAN | Milestones and long-term architecture requirements | Roadmap changes |
| Feature docs | Detailed supported behavior, limitations and evidence | That feature changes |
| PARITY | Coverage status and evidence links | Coverage changes |
| SOURCE_INDEX | Original/Rust entry points and verification links | Source mapping changes |
| DECISIONS | Durable choices and their tradeoffs | A new choice is settled |
| README | Setup and entry points | Setup/entry points change |

Do not copy the current task, visual-review state, or verification journal across
these documents. Preserve historical evidence with its original scope/date.
`tools/check_docs.py` enforces brief budgets and required links/headings; it does
not attempt to infer semantic duplication from prose.

## Bounded task context

```bash
python3 tools/context.py
python3 tools/context.py --section docs/WORKFLOW.md 'Documentation ownership'
python3 tools/context.py --symbol crates/rsage-scenario/src/lib.rs load_with_vfs
python3 tools/context.py --output target/context/current.md
```

Without selectors, the packet contains STATUS/NEXT. With `--section` or `--symbol`,
only the requested excerpts are included; the initial brief is not repeated.
Packets include current file SHA-256 and numbered lines. Requested sections end at
the next sibling heading; symbol searches show at most three short anchors. Missing
anchors fail instead of silently using stale line numbers. Default budgets are 260
lines/24,000 characters; truncation is explicit. Original source is opt-in via an
exact file/symbol, never copied into committed task fixtures. Output files stay in
`target/`. Rebuild packets after relevant edits; they are context, not parity proof.
Default `rg` excludes assets/reference trees through `.rgignore`; explicitly use
`rg --no-ignore <pattern> assets/<tree>/<path>` for targeted original-source reads.

## Batching checkpoint evidence

Historical local measurement (2026-10-11): `artifacts/verification/20261011T125230Z-6abbd942/summary.json`
records a full headless pass in 20.183 seconds (installed batch: 7.481 seconds),
versus 118.886 seconds at the preceding checkpoint. These are observations with
varying build/filesystem cache state, not controlled benchmarks or token savings.
The report/logs retain the exact historical scope; no stock-executable evidence was added.
