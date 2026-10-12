# Adversarial workflow review

Review date 2026-10-12, at HEAD `0f69454`. Evidence comes from the tree, the last 30 commits and
82 saved reports under `artifacts/verification/`. No verification was run for this review.
Savings figures are estimates.

## Findings

| Impact | Kind | Target | Cost today | Evidence | Action |
|---|---|---|---|---|---|
| High | Speed up | Installed viewer suite | Takes 125 s of the 235 s full run. Full ran in 20 s on 2026-10-11. | Run `20261012T070122Z-12a8435c`: installed-viewer 125.2 s, installed-combat 45.1 s. There are 54 presentation replays: 17 scenarios × `diagram`/`combat`/`rifle`, plus 2 scripted. All three modes give the same checksum (`ac82fa96` for weapon-body). | Compare one mode per scenario: the world/rifle mode for schema-2, diagram for schema-1. Run the diagram/combat modes only on the scenario that exercises them. Estimate: about 80 s saved per run. |
| High | Process | `--component combat` scope | The most-used development loop costs almost as much as `--full`. | `tools/verify.py:22-23,87-88`: combat runs 16 of 19 references plus the viewer suite. 25 of 82 saved runs were `combat`; 35 were `full`. | Drop the viewer suite and unrelated references (`terrain_tiles`, `animation`, `terrain`) from `combat`. Keep them in `viewer` and `full`. |
| High | Process | Acceptance step in NEXT | Agents run full + stock repeatedly while iterating. | `docs/NEXT.md:37` names only `--full --profile`. 35 of 82 runs were full, including 5 full runs (3 failed) within 15 minutes on 2026-10-12 (`…022338Z` → `…023847Z`). | NEXT should name one focused command for iteration and run full once before the commit. |
| High | Simplify | Per-task documentation tax | Up to 14 docs touched per gameplay commit. | `3546673` touched 14 docs (157 doc lines). `5b68eac`: 11 docs. `edd2d00`: 10 docs. `aa14303`: 189 doc lines. The D28 change rewrote checksum prose in 8 feature docs. | Each task updates only NEXT, PARITY and the one owning feature doc. Remove pinned checksums, shot counts and tick values from feature-doc prose: the checks already assert them (D28). |
| Medium | Simplify | NEXT "Visual review" section | 37 of 76 lines in the packet every agent reads first. Pending items have been piling up since 2026-10-11. | `docs/NEXT.md:39-76` narrates expected timelines for 6 scenarios. | Cut it to a list of pending demo commands. Each scenario's expected behaviour belongs in the scenario's `scope` text or its feature doc. |
| Medium | Delete | Stale overview documents | Readers get a wrong picture of current state, and someone has to maintain them. | `docs/ARCHITECTURE.md` has no inbound links, was last touched in `b0e1dc8`, and still describes the "milestone 2" contract. `docs/progress.html` (227 lines) was last updated in `b6002c7`, missing 8 capability commits. | Delete both. Move the one dependency-direction paragraph from ARCHITECTURE into PLAN's architecture section. |
| Medium | Simplify | Long-range PLAN prose | About 30 dense lines of speculative requirements (bot batch suites, win rates, GPU timing, bug bundles), plus sections that repeat AGENTS/WORKFLOW/STATUS. | `docs/PLAN.md` sections "Implementation workflow and efficiency", "Headless scenarios and AI evaluation", "Performance profiling and benchmarks", "User-facing progress and demo releases", "Current checkpoint". | Cut each requirement section to a few one-line goals. Delete "Implementation workflow" and "Current checkpoint". |
| Medium | Delete | Narrated probes and history in entry docs | Results are duplicated three ways (README, feature docs, check scripts), and the history goes stale. | README "Try the combat probes" and "Watch the same scenario" repeat tick 303/339/health 5. WORKFLOW still mentions "the former `--viewer` GPU switch" and has the "Batching checkpoint evidence" section. STATUS lines 38-46 repeat WORKFLOW's commands. | Replace them with links to VIEWER/WORKFLOW and delete the history. |
| Medium | Merge | `docs/ARCH.md` | The name collides with ARCHITECTURE.md, and it contains a machine journal ("At the time of inspection, this machine…"). | 3 inbound links: README, PLAN, VIEWER. | Fold the two package lists into README setup, delete the file, and update the 3 links. |
| Low | Simplify | `tools/check_combat.py` / `tools/check_viewer.py` | Every scenario re-proves that `--timings` and `bench` don't change the outcome. Scenario lists are maintained by hand. | `check_combat.py:21-26,38-43,61-70,102-103,118,160-163`; hand-written list at `check_viewer.py:18-23`. | Keep the timings/bench determinism checks for one scenario only. Glob `scenarios/*.json` instead of listing them. |
| Low | Process | Ad hoc logs in `artifacts/` | Noise when listing artifacts: 277 MB, 76 top-level entries. | 16 `acquire-*` and 11 `group-*` session logs outside `verification/`. | Agents write scratch logs under `target/`. The user may delete the old ones. |

## Delete list

Inbound links were found with `rg -l <name> docs AGENTS.md tools skills`.

- `docs/ARCHITECTURE.md`: no inbound links. First move the "Implemented dependency direction" paragraph into PLAN.
- `docs/progress.html`: one link, `docs/STATUS.md:35`; remove that line too.
- `docs/ARCH.md`: links in README, PLAN and VIEWER. Move the package lists into README first.
- `docs/WORKFLOW.md`, section "Batching checkpoint evidence", and the sentence about the former `--viewer` switch.
- `docs/README.md`, sections "Try the combat probes" and "Watch the same scenario". Keep one link to VIEWER.
- `docs/STATUS.md` lines 38-46 (command block). Keep the WORKFLOW link that `check_docs.py` requires.
- `docs/PLAN.md`, sections "Implementation workflow and efficiency" and "Current checkpoint".

## Biggest cost sink

Verification time has grown more than tenfold in one day (20 s → 235 s full). Most of it is
the viewer suite replaying every scenario in three presentation modes that share one checksum.
Because `--component combat` includes that suite, gameplay iteration pays almost the full price,
and NEXT points agents at the full stock run anyway. Each new scenario adds three more replays.

## Highest-leverage change

Do one viewer comparison per scenario and keep the viewer suite out of `--component combat`.
Then make NEXT's acceptance a focused command plus a single full run before the commit. This
keeps the CLI/viewer per-tick agreement and all source oracles. It should bring the inner loop
back under a minute (estimate), and it stops the cost from growing three replays per new scenario.
