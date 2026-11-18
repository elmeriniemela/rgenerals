# Adversarial workflow review

Measured at `1072fcd`; uncommitted work in progress is ignored. The previous review
file was empty, so no earlier findings were re-checked. Timings come from existing
`target/*.log` files and `gh run list`; nothing was rebuilt for this review.

Inventory: 59 tracked non-Rust files, among them 29 Markdown documents (6,458 lines),
two skills, four playable scenarios, two hash manifests and one CI workflow; 124k
lines of Rust. Over the last 60 commits, Markdown is about 10% of changed lines
(the rest is Rust). `docs/NEXT.md` is touched by 45 of those 60 commits, more than
any other file.

## Findings

| Impact | Kind | Target | Cost today | Evidence | Action |
|---|---|---|---|---|---|
| High | Process | The "never run whole-crate tests" rule in `AGENTS.md` and [WORKFLOW](WORKFLOW.md#verification) | No gameplay regression net. CI has no game data, so it skips every installed test, and agents run one test at a time. Since 2026-11-15 nothing has run the 152 installed tests together | The last whole `installed` run was `target/playtest-fixes-final.log` (2026-11-15): 135 passed in 45.89 s. That is less than one `checked` rebuild (22–76 s in `target/vfx-*.log`, `target/parachute-*.log`) | Allow and require one `cargo test --profile checked --locked -p rsage-scenario --test installed` before each commit that touches `rsage-sim` or `rsage-scenario`. Keep focused `--exact` runs for iterating |
| High | Simplify | The Clippy command in [WORKFLOW](WORKFLOW.md#verification) (`--lib`, or `--bin`/`--test` per target) | Test-module lints reach CI and fail it. Two of the last eight CI runs failed on Clippy, and `e322f35` was a follow-up commit just to fix lints | CI runs 43919631966 and 43890806957 failed on `chunks_exact`/precedence lints in the `rsage-viewer` bin *test* target. `--bin` does not lint `#[cfg(test)]` code, but CI runs `--all-targets` | Replace the per-target rule with `cargo clippy --locked -p <crate> --all-targets -- -D warnings` |
| High | Speed up | `[profile.checked]` in `Cargo.toml` | It inherits `release`, which turns incremental compilation off, so every edit fully re-optimises the changed crates. Building takes 22–76 s per test command, while the tests themselves run in 0–9 s | `target/vfx-flashbang-test.log` 1m05s build / 4.07 s run; `vfx-gameplay-tests.log` 1m16s / 3.33 s; `parachute-unit.log` 1m04s / 0.00 s | Add `incremental = true` to `[profile.checked]`, then compare one edit-and-rebuild cycle before and after. I have not measured the gain; it is likely to be large for `rsage-viewer` and `rsage-sim` |
| Medium | Delete | Scenario fields `presented`, `review` and the empty `expect: []` in `scenarios/*.json` | Parsing, validation, a CLI test block and a pitfall note in [WORKFLOW](WORKFLOW.md#known-setup-pitfalls), none of which any host reads | `Prepared::presented` (`crates/rsage-scenario/src/lib.rs:60`) and `Prepared::review` (`:58`) are never read. The only uses are construction (`playback.rs:314-316`), removal on export (`input.rs:813-815`) and the `cli.rs:77-89` validation test | Remove both fields and the `Presented` type, and drop `review`/`expect` from the four scenario JSONs (details in the delete list) |
| Medium | Simplify | PLAN milestone 6 "Active priority" and the NEXT link back to it | A circular, stale pointer. PLAN says the checklist is "in NEXT", and NEXT says "within the milestone 6 checklist (PLAN)". Every item in that list is already done, so an agent hunts for a checklist that does not exist | Items done in `4c4324c` (sub-objects), `920b8df` (pauses), `67a3b84` (fog poses), `4aee437`/`8332227` (transport/parachute), `0453678` (difficulty), `034c1c1` (alliances) | Replace the PLAN list with one sentence: milestone 6 closes on the user's play-test sign-off. Drop the checklist link from NEXT |
| Medium | Process | The "every commit rewrites NEXT" rule (`AGENTS.md`, [WORKFLOW](WORKFLOW.md#documentation-ownership), D36) | One forced doc edit per commit, plus re-reading the file. The current NEXT is open-ended, so each rewrite only restates "address play-test differences" | 45 of the last 60 commits touch NEXT. Each of the last four diffs (`1072fcd`, `02b571d`, `d68019b`, `c4caea3`) rewrites one 6–8-line paragraph | Change the rule to: rewrite NEXT only when the following task changes, and remove finished work then |
| Medium | Delete | [VIEWER#Animation](VIEWER.md#animation) and D16 in [DECISIONS](DECISIONS.md) | Contradicts the owning doc. An agent reading VIEWER or D16 believes transitions and idle reselection are unported | VIEWER says "Random idle selection and transitions are not ported", and D16 says "the viewer plays one explicit stock idle clip". MODELS (lines 163 and 335–359) and `4bdbd67` port condition-driven idles and TransitionState clips | Delete the VIEWER section, keeping at most one link line to [MODELS](MODELS.md#condition-models). Delete D16 and the "(the D16 idle clip stays explicit)" clause in D29 |
| Low | Merge | The "agents never launch the viewer" rule, repeated in six places | Repeated context on every first read | `AGENTS.md:10`, `WORKFLOW.md:92-97`, `VIEWER.md:172-180`, `MODELS.md:49`, `NEXT.md` acceptance, `CLI.md:20` | Keep it in `AGENTS.md` and the WORKFLOW viewer command. Delete `VIEWER.md#automated-headless-verification` and the MODELS/NEXT copies |
| Low | Delete | `assets/Generals.sha256`, `assets/ZeroHour.sha256` (56 KB) | Dead weight; nothing reads them | No reference in `crates/`, `docs/`, `.github/` or `AGENTS.md`. They have not changed since `1d4a371` (milestone 1), and the `rsage assets audit` profile replaced them | `git rm` both |
| Low | Process | [CI](CI.md) (90 lines) | It describes a self-hosted runner that does not exist. `check.yml` still runs on `ubuntu-latest` without game data, so its "Headless tests of every crate" step mainly re-runs synthetic tests (4–6 min per push) | `.github/workflows/check.yml` `runs-on: ubuntu-latest`. No commit has applied the "Workflow" section | Either build the runner (it would also cover finding 1) or delete `docs/CI.md` and its README/WORKFLOW mentions |

## Delete list

- **`assets/Generals.sha256`, `assets/ZeroHour.sha256`.** Proof they are unused:
  `grep -rln 'Generals\.sha256\|ZeroHour\.sha256' crates docs .github AGENTS.md` finds
  nothing. Nothing else needs to change.
- **`presented`.** Remove `Presented` (`crates/rsage-scenario/src/lib.rs:45`), the
  field (`:60`), its parse and validation (`:150-164`) and its use in the
  constructor. Also remove `presented: vec![]` at `crates/rsage-viewer/src/playback.rs:316`
  and the `scenario["presented"]` block at `crates/rsage-cli/tests/cli.rs:77-89`.
  Proof it is unused: `grep -rn '\.presented\b' crates` matches only the viewer's
  unrelated `presentation::presented` function. No `scenarios/*.json` sets the field.
- **`review`.** Remove the field (`lib.rs:58`), the code that strips it (`:135-139`)
  and its use at `:820`. Also remove `playback.rs:314`, the export removal at
  `crates/rsage-viewer/src/input.rs:813-815`, the `"review"` key in the
  `main.rs:3230` test JSON, and the `"review"` strings in the four `scenarios/*.json`
  (README already describes each scenario). Scenarios deny unknown fields, so the
  JSON edits must land in the same commit.
- **`"expect": []`** in the four `scenarios/*.json`. They are empty, and expectations
  stay supported for inline `play` worlds. After this and the two deletions above,
  update the `review`, `expect`, `presented` pitfall line in
  [WORKFLOW](WORKFLOW.md#known-setup-pitfalls).
- **`docs/VIEWER.md` lines 172–187** (Automated headless verification, Animation).
  Proof they hold no unique content: MODELS owns animation, and AGENTS and WORKFLOW
  own the headless rule. First check the in-page anchors with
  `rg -n 'VIEWER.md#(animation|automated)' docs AGENTS.md` (it currently finds
  none).
- **D16** in `docs/DECISIONS.md` and the D16 clause in D29. Proof:
  `rg -n 'D16' docs crates` finds only these two places.
- **PLAN milestone 6's "Active priority" item list.** Keep the sign-off sentence.

## Biggest cost sink

Building the `checked` profile. Each focused verification spends 22–76 s on an
optimized, non-incremental rebuild and 0–9 s running the test. Agents repeat this
for every unit test, gameplay test and viewer test they select (ten `vfx-*` logs for
one commit). The workflow then adds avoidable round trips on top: Clippy is run per
target and misses test code, so CI fails and needs fix-up commits, and NEXT is
rewritten in every commit even when the task has not changed.

## Highest-leverage change

Make the broad check the cheap default. Turn on incremental builds for `checked`.
Then, before each commit, run Clippy once with `--all-targets` and run the whole
`installed` binary once: about 46 s for 135 tests when last measured, and with 152
tests now, probably around a minute (an estimate). This replaces several separately
compiled `--exact` runs as acceptance evidence. It catches gameplay regressions in
tests the agent did not think to select, and it matches what CI enforces, while
agents still verify only headlessly. Focused `--exact` runs remain the tool for
iterating.
