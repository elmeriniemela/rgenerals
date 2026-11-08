# Adversarial workflow review

Reviewed tree: commit `fb281a8` (uncommitted work of a concurrent agent ignored). No
previous review existed (the file was empty). Timings come from existing logs under
`target/`; no verification was run for this review.

## Findings

| Impact | Kind | Target | Cost today | Evidence | Action |
|---|---|---|---|---|---|
| High | Simplify | `.rgignore` vs `tools/*vectors.json` | Every default `rg` also searches 28 MB of generated vectors. One match in `route_vectors.json` prints a 3.3 MB single-line JSON into context. | `.rgignore` excludes only `/assets/`. `route_vectors.json` is 1 line / 3,348,890 bytes; `locomotor_vectors.json` is 656,139 lines. A word search for `speed` at HEAD: 49 of 245 hits in vectors, top file `projectile_vectors.json` (48). | Add `tools/*vectors.json` to `.rgignore`, then delete AGENTS' "Never dump generated vectors", which the ignore enforces. |
| High | Process | `docs/NEXT.md` | Rewritten in 43 of the last 60 commits; it has become a changelog of finished paths. It holds its own four "gates" next to PLAN's milestone 6 steps, which STATUS points to. | NEXT "First reads": 29 lines, 7 of them say a path is "connected"/"done". STATUS: "steps 5, 7 and 8 of its PLAN sequence are open"; NEXT: "four gameplay gates". Churn over the last 20 NEXT commits: +101 −80 lines. | Make NEXT name only the immediate task (outcome, first reads, acceptance) and the PLAN step it advances. Delete the done-path bullets; git history and the feature docs own them. |
| High | Process | `docs/UAT.md` | Touched by 40 of 60 commits; 282 lines. The queue grows faster than it is reviewed, and many entries describe gameplay already pinned by `play` tests. | Sections: 124-line "Play USA, China or GLA" plus 17 dated entries. Several run 11–12 lines (Leaflet Drop, Raptor countermeasures, jets losing airfield) against WORKFLOW's "≤ 6 lines". | Add a UAT entry only for a change in `rsage-viewer` or one no `play` test checks, and hold each to the existing 6-line limit. |
| Medium | Speed up | `crates/rsage-cli/tests/docs.rs` | A docs-only edit compiles `rsage-sim`, `rsage-scenario` and `rsage-cli` to run two 0.00 s text tests. | `target/combat-drop-docs.log`: build 29.87 s, tests 0.00 s. `rsage-cli` depends on sim + scenario; `rsage-compat` depends only on `libm`/serde. | Move `docs.rs` to `crates/rsage-compat/tests/` and change the docs command in AGENTS/WORKFLOW to `-p rsage-compat --test docs`. |
| Medium | Delete | Dated evidence journals and unasserted hashes in feature docs | Every reader of these sections pays for run reports about a runner and seven scenarios that no longer exist. | MODELS.md:184, 255, 261–263, 323 ("2026-10-11 passed all 20 steps", "all seven scenarios"); LOCOMOTOR.md:82; TERRAIN.md:61, 275. SHA-256 values at DEFINITIONS.md:100, MODELS.md:69, 273, TERRAIN.md:60, 116, 164 appear in no test or tool (`git grep` on the prefix over `crates tools`: 0 hits). | Delete those paragraphs and hashes; WORKFLOW step 4 already forbids restating check values. |
| Medium | Delete | `docs/DECISIONS.md` D10, D11, D13, D14, D15, D18, D20, D21 | About 70 of 216 lines record finished "X before Y" orderings. They describe removed artifacts, and D13 repeats AGENTS. | No references to D10/D11/D13/D14/D15/D18/D20/D21 outside DECISIONS. Their text names `positioned_weapon_range_probe_v1` (0 code hits), `--base-pose` (no such flag), "diagnostic actors" (0 code hits) and "Next prioritize a static W3D unit model". | Delete those entries. Keep D16 (cited by `rsage-viewer/src/main.rs:34`, VIEWER.md:105) but trim it to its literal sampling rule. |
| Medium | Simplify | `docs/PLAN.md` | About 70 of 136 lines plan finished work or contradict D34/D35. | "Headless scenarios" (l.19–22) describes JSON scenarios with assertions, replaced by `play` tests (f03e484). Milestone 1 (l.32–78) is done. Milestone 2 is still marked "(in progress)" while l.116 says "The D22 steps are closed". | Reduce milestones 1–5 and the D22 sequence to one line each, delete "Headless scenarios", and keep milestone 6 onward. |
| Low | Simplify | Presentation boundary note in the sim | Three test allowlists copy one presentation-only string, and the skirmish test breaks when it newly appears. | `objects.rs:5724` "death: helicopter smoke trail and death sound are presentation", allowlisted in skirmish.rs:71 and transport.rs:357, 452. `target/sale-acceptance.log`: `player_defeats_the_usa_ai` failed only on this note. skirmish.rs edited in 9 of 60 commits. | Stop emitting a gameplay boundary for client-only FX in `rsage-sim` and drop the three allowlist entries. |
| Low | Delete | CLI `compat verify` and probe flags (`--observe`, `--trace`, `sim bench`) | They duplicate cargo tests or belong to the pre-`play` probe workflow. They are kept alive by a CLI test that pins an opaque count. | `compat verify` runs `verify::verify()`, which `rsage-compat/tests/reference.rs:34` already asserts. `cli.rs:18` pins `report["checks"] == 1780`. `--observe`: 0 doc mentions; `--trace`: OBJECTS.md:287 only; `sim bench`: PLAN.md:26 only. `sim run` itself stays (VIEWER.md:137 replays sessions). | Remove `compat verify`, `--observe`, `--trace` and `sim bench` with their `cli.rs` cases and the two doc lines. |
| Low | Merge | Test commands repeated in feature docs; whole-workspace wording | Seven copies of the pre-commit command can drift from WORKFLOW. WORKFLOW/DECISIONS say there is no whole-workspace run, but CI runs one. | LOCOMOTOR.md:79, 198; MODELS.md:35, 204; PARTITION.md:100; TERRAIN.md:47, 124. `.github/workflows/check.yml:24,26` use `--workspace`; WORKFLOW.md:9, DECISIONS.md:182 say "no whole-workspace run". | Delete the feature-doc command blocks (link WORKFLOW#verification) and reword WORKFLOW to "agents select crates with `-p`; CI runs the workspace without game data". |

## Delete list

- `docs/DECISIONS.md`: entries D10, D11, D13, D14, D15, D18, D20, D21. Check:
  `git grep -wn -e D10 -e D11 -e D13 -e D14 -e D15 -e D18 -e D20 -e D21 -- AGENTS.md docs crates skills ':!docs/DECISIONS.md'`
  returns nothing. Nothing else needs to change.
- `docs/MODELS.md` paragraphs at lines 184, 255–263 and 323 (dated acceptance runs,
  "seven scenarios"), plus line 71's "predates the headless-only rule" sentence;
  `docs/LOCOMOTOR.md:82`; `docs/TERRAIN.md:61, 275`. Check: `git grep -n 'seven scenarios\|2026-10-11'`
  hits only these docs. Leave their remaining evidence lines in place.
- SHA-256 literals at DEFINITIONS.md:100, MODELS.md:69, 273, TERRAIN.md:60, 116, 164.
  Check: `git grep <first 12 hex> -- crates tools` returns nothing for each.
- `docs/PLAN.md` "Headless scenarios and AI evaluation" (l.19–22) and the bodies of
  milestone 1 (l.32–78) and the D22 sequence (l.94–112). Check: D22 stays cited
  (7 references), so keep a one-line D22 summary. Update STATUS only if a link anchor changes
  (`PLAN.md#milestone-6-sequence-d32` stays).
- NEXT "First reads" bullets that report finished paths (Spectre, technical wreck,
  victory/sell-off, Patriot, War Factory/Barracks/CIA/Bombardment, weapon and exit
  buttons). Check: each already has its feature-doc section linked from the bullet.
- `crates/rsage-cli`: the `Compat::Verify` subcommand, `sim run --observe/--trace`, `sim bench`
  and the matching `tests/cli.rs` cases. Check: `git grep -n -e '--observe' -e 'sim bench' -e 'compat verify' -- docs AGENTS.md skills`
  lists only DEFINITIONS.md:86 and PLAN.md:26, 62; delete or reword those lines and the
  `--trace` sentence at OBJECTS.md:287 alongside.
  The project-steering skill's `rsage sim factory` stays.
- Feature-doc copies of the test commands listed in the last table row. Check: WORKFLOW
  holds the same commands.

## Biggest cost sink

Bookkeeping docs are rewritten on almost every commit. NEXT changed in 43 and UAT in
40 of the last 60 commits, while STATUS, the one file meant to change only on status
changes, changed in 5. Both NEXT and UAT have turned into running logs: NEXT lists
which paths are already connected, and UAT queues every gameplay outcome, including
those a `play` test already pins. Every task pays to read and rewrite both, and the
user's review queue (282 lines) grows faster than it drains. The 28 MB of searchable
vectors add a quieter cost: a single careless `rg` can flood an agent's context.

## Highest-leverage change

Make NEXT and UAT forward-only: NEXT states one immediate task and the PLAN step it
closes, and UAT takes an entry only for viewer-visible changes no `play` test checks.
History then lives in git and the feature docs, which already own it. Add the
one-line `.rgignore` entry and move the docs test to `rsage-compat` at the same time.
Together these remove most per-commit doc churn, all vector noise from searches, and
about 30 s from every docs-only check (estimate from one log). None of them weakens
fidelity or verification.
