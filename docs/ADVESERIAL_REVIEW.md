# Adversarial review of the port workflow

Reviewed 2026-10-11 from the docs, the Rust layout, and the 20 verification
reports under `artifacts/verification/`. Git history was not available.

The port’s arithmetic and evidence habits are sound. The workflow around them
is expensive in the wrong place: each small slice pays a full parity ceremony,
and the next task spends that ceremony on a presentation adapter whose real
inputs do not exist yet.

The viewer is already larger than the simulation (`rsage-viewer` 2,638 lines,
`rsage-sim` 1,894). Milestone 2’s real contract — a normal attack command,
movement, legality, line of sight, module sleep, and death callbacks — is still
open. The queued task is another animation preview.

## What is already the smart way

Keep these. They are why the probes are trustworthy.

- Literal widths, update order, and “reject the branch you have not ported.”
  That is the right rule for weapon math, the sleepy-update heap, range
  queries, and animation sampling.
- Simulation stays free of the window, the GPU, and the clock. The viewer
  consumes the same scenarios as the CLI.
- Source-derived C++ oracles for the numeric quirks, with evidence labeled as
  synthetic, source-derived, or local integration. No stock-executable oracle
  has been run, and the docs say so.
- `AGENTS.md` is 13 lines. `STATUS.md` is 35. Headless-only agent verification
  is the correct split: agents were burning time on screenshots, and that rule
  stops it.
- Component checks are cheap when they fail. Several viewer and model runs
  died in under a second.

## Where the time and tokens actually go

Six of the day’s 20 runs were full profile acceptance. Together the 20 runs
took about 12 minutes. The latest full run took 119 seconds, up from 66
seconds at the start of the day, and it passed.

| Step in the latest full run | Time |
|---|---|
| `scenario-viewer` (all 7 probes, map, model, pose) | 53 s |
| `local-combat` (each probe run plain, traced, timed, and benched) | 25 s |
| model + animation local checks | 19 s |
| everything else, including release tests | ~22 s |

`docs/WORKFLOW.md` already says to run full acceptance once a slice settles,
and to repeat only the checks a change can affect. The reports show six full
passes anyway. `WORKFLOW.md` also forbids a verification cache. That sentence
is now the costly one. Release tests themselves are about 2 seconds on a warm
tree. The growth is repeated content work: `check_combat.py` replays every
scenario several times, then `check_viewer.py` decodes the map and model and
walks all seven scenarios again.

The larger token cost is reading and rewriting prose.

The same fact — textured view accepted, idle animation still awaiting visual
review — is restated in `STATUS.md`, `PLAN.md`, `docs/NEXT.md`,
`docs/PARITY.md` (twice), `docs/SOURCE_INDEX.md`, `docs/MODELS.md` (twice),
`docs/VIEWER.md`, and `docs/GEOMETRY.md`. At 15:20–15:22 those files were all
touched together. `docs/DECISIONS.md` is up to D16, and several of those
entries are slice diaries that repeat the feature doc. `docs/SOURCE_INDEX.md`
has stopped being an index: the idle-animation section is a paragraph of
status, and the symbol rows still have no line ranges.

A cold start on the current task therefore rereads `STATUS`, `NEXT`,
`WORKFLOW`, a chunk of `PLAN`, all of `SOURCE_INDEX`, all of `DECISIONS`, and
`docs/MODELS.md` (270 lines) before it opens code. The code it is then pointed
at is large: `W3DModelDraw.cpp` is 4,326 lines, `AIStates.cpp` is 7,484,
`GameLogic.cpp` is 5,097, `Weapon.cpp` is 3,531. Both the original tree (5,510
C/C++ sources) and the Reforged submodule (6,175) sit in the workspace, and
Reforged is not excluded from search. A workspace-wide search pays for two
engines.

Adding another instruction paragraph will not fix this. The written rules
already say “read only the linked sections” and “do not copy evidence into
every document.” The last slice did not obey them. The constraint has to live
in a tool, or it will be reread and then ignored.

## The port shape that will get slower

`rsage-sim` is four frozen probes in one `World`: `weapon_body_probe_v1`,
`attack_state_probe_v1`, `scheduled_attack_probe_v1`, and
`positioned_weapon_range_probe_v1`. `World::new` and `World::step` branch on
that scope string. Old checksums are part of the acceptance contract, so every
new behavior has to thread through them.

That was a good way to land the first weapon math. It is a bad way to grow a
game. Each probe has brought its own scenario, reference script, local
checker, parity row, decision entry, and viewer special case. Movement, line
of sight, and death will not fit cleanly as a fifth optional field without
either breaking those checksums or leaving two simulations side by side.
`docs/ARCHITECTURE.md` already describes the real milestone 2 world. The
probes should stay as regression fixtures of the pieces already verified. New
gameplay should land on that one object world.

Presentation has been using the expensive path. Terrain, the base pose,
materials, and idle sampling each deserved a real reader and an oracle, and
those readers are reusable. The rifle-fire task, as written in `docs/NEXT.md`,
does not. It asks to trace Drawable condition providers and `W3DModelDraw`
selection, then to build a fixture event-to-condition adapter, then to label
that adapter as not being draw-state parity. The sampling code for a raw clip
already exists. The combat probes already emit shot events. The condition bits
those providers would set are not produced by this simulation. Doing the trace
now means reading thousands of lines to document a stand-in that a later slice
replaces.

## What to change, in order

1. **Cut the rifle-fire task down to the adapter you can test.** Resolve the
   stock primary rifle clip and its playback mode with the existing VFS and
   INI commands. Play it per actor from authoritative shot events, on the
   sampler you already verified, outside simulation. One short paragraph in
   `docs/MODELS.md` should say the binding is event-to-clip. Leave
   `W3DModelDraw` condition flags, recoil, and muzzle visibility until some
   simulation state actually produces model conditions. Give the user the same
   paused combat command as today. That is a small viewer change plus a
   headless pose hash, and it still shows the shot.

2. **Make a context packet the first read, and give the index line ranges.**
   Add something like `tools/context.py` that prints the `SOURCE_INDEX` rows
   for a task and extracts only those functions, capped around a few hundred
   lines, into `target/`. Index symbols with file and line range once,
   mechanically. A session that needs more than the packet should widen the
   extract, and it should not open `W3DModelDraw.cpp` from line 1. Search
   `crates/` by default. Search the original tree only at the indexed path.
   Exclude `assets/CnCGeneralsZH-Reforged` from default search until a task is
   specifically about platform or format code.

3. **Stop copying status.** At the end of a slice, update `docs/NEXT.md`, the
   one feature doc, and the single `docs/PARITY.md` row. `STATUS.md` stays a
   short table of links. `PLAN.md` keeps the milestone list and a link to
   `NEXT`. `docs/SOURCE_INDEX.md` keeps paths, symbols, and line ranges. Add a
   decision only when a later session would otherwise redo the choice. A
   one-page lint that fails if “visual review pending” appears outside `NEXT`
   and `PARITY` would enforce this more cheaply than another workflow
   paragraph.

4. **Cache verification, and run full acceptance once.** Key each step by a
   hash of the files and the profile it actually reads, and skip a step whose
   hash matches the last green `summary.json`. Refuse a second `--full` when
   those hashes are unchanged. During editing, run
   `python3 tools/verify.py --component <name>`. Read `summary.json` when it
   passed. Open a log only for a failed step. Drop the sentence in
   `docs/WORKFLOW.md` that forbids a cache. Also stop having the full profile
   path run scenario traces twice, once in `check_combat.py` and again in
   `check_viewer.py`, unless the viewer change can affect them.

5. **Aim the next simulation slice at one object world.** After the cheap fire
   clip, implement the milestone 2 shape already written in
   `docs/ARCHITECTURE.md`: loaded definitions, stable object ids, the real
   attack command path, and the positions you already verified. Keep the four
   old scopes and their checksums. Do not add another probe scope, a new
   reference generator, and another decision entry to describe it. Port
   approach, line of sight, and sleep as real providers on that world, and
   fail closed on modules you have not ported.

6. **Spend one bounded experiment on the retail executable.** The plan says
   the stock binary is the authority, and nothing in the tree has compared a
   probe to it. One Wine run that records Ranger shot ticks against
   `scenarios/ranger-scheduled-duel.json` is worth more than another material
   mode. If the ticks diverge, stop stacking presentation on the fixture. If
   they match, the existing checksums become much stronger and later sessions
   can stop re-deriving that doubt in prose.

Subagents that read the engine and summarize it will cost more than item 2.
Use a subagent only for an independent check with a file list and a question,
after the packet exists.

The fastest token cut is the smallest process change: fewer documents per
slice, a symbol extract instead of a source-tree tour, and a verifier that
does not repeat a green full run. The fastest progress cut is to treat the
fire animation as a clip playback hook, then build the single combat world
milestone 2 already describes.
