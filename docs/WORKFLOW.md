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
creates no files. There is no verification cache or automatic pass reuse.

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

1. Start with STATUS and NEXT. Retrieve the listed Rust/original symbols with `rg`
   and bounded reads; consult only relevant PLAN/source-index/decision sections.
2. Implement one coherent end-to-end increment with explicit parity boundaries.
   Reuse proven small helpers when duplication is evident; avoid new frameworks.
3. Run affected checks while editing. Compare shared data/serialization headlessly
   without windows or a GPU. Save full logs and expose only failure details.
4. Run full acceptance once substantive changes settle. Repeat only checks affected
   by a new change, failure or unresolved concern; packaging-only/doc edits do not
   require rerunning unrelated oracles. Give the user commands to visually inspect
   each new presentation slice; agent acceptance stays headless.
5. Update the canonical feature document and parity row when behavior changes;
   keep README as an entry point, PLAN as a roadmap, STATUS as compact current
   state, NEXT as the next contract, and DECISIONS for actual settled choices.

A handoff needs current capability, next task, relevant symbols, acceptance
commands and open questions. NEXT owns that brief; refresh it at task completion.
Do not copy investigation transcripts, temporary commands or all historical
checksums into every document. Avoid dumping generated vectors or stock byte
arrays into context; summarize hashes/counts and retrieve only failing cases.
Keep commentary focused on findings, uncertainty and the next verification.
Token measurements may be recorded if exposed by the host; no fixed savings
percentage is assumed. Compare useful capability delivered and verification time
per checkpoint using the saved reports before tuning workflow further.
