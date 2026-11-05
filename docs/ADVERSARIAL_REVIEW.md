# Adversarial workflow review (2026-11-05)

No earlier review remained in the tree (bbdda4b emptied it), so every finding is new.
Evidence was measured at HEAD bbdda4b: the last 30 commits, `artifacts/timings.tsv`
(713 rows), reference searches and one timed stock scenario run.

Verification is already cheap and is not the bottleneck. The pre-commit run
(`-p rsage-sim -p rsage-scenario -p rsage-cli -p rsage-viewer`, installed) takes
28–30 s plus 5 s of fmt+clippy. The slowest test binary is `installed/main.rs`, at
3.6 s on average over 17 runs. `rsage sim run` of the 18,000-tick
`skirmish-start.json` takes 3.7 s. The cost is in the documents.

## Findings

| Impact | Kind | Target | Cost today | Evidence | Action |
|---|---|---|---|---|---|
| High | Process | Per-task narrative in NEXT, STATUS, PARITY, the feature doc, UAT and the scenario `review` | 120–210 doc lines per gameplay commit; each task describes the same outcome about six times | `git show --numstat`: 17c5499 191/1780 doc lines, eef40f9 206/1953, 33acc6d 188/1508; in the last 30 commits PARITY was touched 20×, NEXT 19×, UAT 18×, STATUS 14×, `skirmish-start.json` 10× | Make the feature doc the only owner of the behaviour text. NEXT keeps only the next part, STATUS and PARITY keep a one-line row with a link, and UAT and the scenario `review` keep only what to look at. |
| High | Delete | `docs/STATUS.md` lines 55–58 (priority and the "is ported" history paragraph) | About 1.3 KB in every context packet; grows each task | Line 58 repeats rows 12–48 of the table above it as a history journal, and it changes in each recent commit (17c5499, 7fcb92f, b5b80b1) | Delete lines 55–58 and keep line 60's NEXT/UAT links. Lower the STATUS budget in `docs.rs` from 65 to about 55. |
| High | Simplify | `scenarios/skirmish-start.json` `review` text | About 2.5 KB of prose, printed by every `sim run` and rewritten in 10 of 30 commits | The string covers every AI script part with tick narration, which repeats SCRIPTS.md and the `expect` entries | Cut `review` to what to watch (around 5 lines) and leave the script-by-script detail in SCRIPTS.md. |
| Medium | Simplify | `docs/PARITY.md` rows and preamble | Rows up to 2,495 chars get rewritten on every task; the preamble describes process, not coverage | `awk length`: the longest rows are 2,495/1,340/946 chars; lines 10–16 (workflow gates, the D34 history note) and row 25 "Headless verification batches … no persistent pass cache" are tooling history | Limit each row to status, evidence label and a feature-doc link (≤300 chars). Delete the preamble paragraphs at lines 10–16 and the row at line 25. |
| Medium | Delete | `tools/context.py` selectors (`--section/--symbol/--range/--output`) and their test | 102-line script, about 50 lines of `tooling.rs`, a 25-line WORKFLOW section and an AGENTS bullet, all for a duplicate of `rg`/`sed -n`/Read | The default packet is just STATUS+NEXT with SHA-256s that nothing consumes. The selectors appear only in the WORKFLOW examples, and no task brief or skill uses them | Replace the tool with "read `docs/STATUS.md` and `docs/NEXT.md`". Delete `context.py`, its test in `tooling.rs` and the WORKFLOW section "Bounded task context", and update the AGENTS.md and project-steering references. |
| Medium | Merge | `AGENTS.md` ↔ `docs/WORKFLOW.md` | 5.9 KB of AGENTS read on every task, largely restated in 13 KB of WORKFLOW | Both files state the check.sh/pre-commit commands, the UAT rules, the headless-only rule, the incremental-context rules and the "scenario not viewer flag" rule. WORKFLOW "Work cadence" step 2 alone repeats four AGENTS bullets | Keep the constraints (D32 fidelity, headless-only, read-only references, the pre-commit command) in AGENTS. Delete WORKFLOW cadence steps 1–2 and the handoff paragraph, which only restate them. |
| Low | Speed up | `rsage sim run --only-fail` output on pass | 57 lines / 5.3 KB per passing run in agent context | The timed run printed the full `review` plus 54 `Actor …` rows even with `--only-fail` | Make `--only-fail` print only the summary line and failures. |
| Low | Simplify | `docs/SOURCE_INDEX.md` | 40 KB; `rg` hits return lines up to 1,284 chars | `awk length` on SOURCE_INDEX | One symbol per line, ≤200 chars, and drop the prose evidence that the feature docs already own. |
| Low | Delete | `tools/reference/combat_vectors.json` | 7 KB of committed output that no test reads | `rg combat_vectors` matches only `combat.py`; `attack.py` imports `combat.generate()` but not the JSON | Delete the JSON and the write/compare lines in `combat.py` (around line 139); keep `combat.py` for `attack.py`. |
| Low | Simplify | `docs/COMBAT.md` lines 6–9, the probe-world history | Narrates the removed schema-1 probe (D33) | The current behaviour is in ATTACK/SCHEDULER | Replace with one sentence naming `combat.py` as the attack oracle's extractor. |

## Delete list

- `docs/STATUS.md` lines 55–58. Check: their capabilities are already table rows
  12–48. Change alongside: the STATUS line budget in `crates/rsage-cli/tests/docs.rs`.
- `docs/PARITY.md` lines 10–16 and the "Headless verification batches" row (line 25).
  Check: `rg 'Headless verification batches' docs` finds only this row, and the
  preamble is about process, not coverage.
- `tools/context.py`. Check: `rg context.py` finds only AGENTS.md (1),
  WORKFLOW.md (7), STATUS.md (1), the project-steering skill (1) and `tooling.rs`.
  Change alongside: those references, the `context_ranges_*` test in
  `crates/rsage-cli/tests/tooling.rs` and the WORKFLOW section "Bounded task context".
- `tools/reference/combat_vectors.json`. Check: `rg --no-ignore combat_vectors` finds
  only `tools/reference/combat.py`. Change alongside: the `OUT` write/`--check`
  compare in `combat.py`.
- `docs/WORKFLOW.md` "Work cadence and context budget" steps 1–2 and the recovery
  handoff paragraph. Check: each sentence restates an AGENTS.md bullet. Change
  alongside: the AGENTS.md bullet that points to these WORKFLOW gates.

## Biggest cost sink

The biggest cost is writing the same outcome over and over. Each gameplay task
rewrites about 30 lines of NEXT, edits multi-kilobyte PARITY and STATUS lines,
appends a STATUS history sentence, adds a UAT entry and extends a 2.5 KB scenario
`review`. All of these restate the feature doc's text. That is 10–12% of each
commit's lines, and estimated more of the agent's reasoning, because a long line
can only be edited after the agent reads it. Tests and scenarios cost about 35 s
per commit, so verification is not the problem.

## Highest-leverage change

Give each fact one owner. The feature doc describes the behaviour, the scenario
`expect` proves it, and every other document holds one line and a link. Start with
the High rows: delete STATUS line 58, limit PARITY rows, and shorten the
skirmish-start `review`. Then remove `context.py` so the first step is reading two
short files. These are deletions only, and they lower the cost of the documents
every task must update.
