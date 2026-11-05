# Adversarial workflow review (2026-11-05)

Reviewed at bbdda4b. All findings were applied the same day (684134d onward);
the next review should re-measure from the current tree rather than re-check this table.

## Findings and outcomes

| Impact | Kind | Target | Outcome |
|---|---|---|---|
| High | Process | Same outcome narrated in NEXT, STATUS, PARITY, feature doc, UAT and scenario `review` | One-owner rule and per-document limits in [WORKFLOW](WORKFLOW.md#documentation-ownership); AGENTS points to it |
| High | Delete | STATUS history paragraph | Deleted; STATUS rebuilt as the single capability table |
| High | Simplify | `skirmish-start.json` `review` (2.5 KB) | Cut to what to watch (0.5 KB), details in SCRIPTS |
| Medium | Simplify | PARITY rows up to 2.5 KB, process preamble | PARITY merged into STATUS: one short row per capability with evidence letters and owning doc |
| Medium | Delete | `tools/context.py`, its test and WORKFLOW section | Deleted; agents read STATUS and NEXT directly |
| Medium | Merge | AGENTS.md ↔ WORKFLOW.md duplication | AGENTS reduced to constraints (5.9 → 3.2 KB); commands and cadence live in WORKFLOW |
| Low | Speed up | `sim run --only-fail` printed review and actor rows | A passing run prints only the summary lines |
| Low | Simplify | SOURCE_INDEX (40.7 KB, 1.3 KB lines) | One row per subsystem: original files, Rust modules, doc (5.5 KB) |
| Low | Delete | `combat_vectors.json` | Deleted; `combat.py` stays as the attack oracle's extractor |
| Low | Simplify | COMBAT.md probe-world history | Deleted |

## Further deletions made with the user

- Scenarios 39 → 27: covered ones deleted; dozer build, sell and repair merged into
  `dozer-structures.json`.
- Docs 51 → 29 (feature docs 37 → 17) by folding small docs into their neighbours (for
  example SELL and REPAIR into CONSTRUCTION, COMBAT/GEOMETRY/TARGETING/ATTACK_MOVE/GUARD
  into ATTACK) and deleting PARITY, PROFILING and CONTROLLER.
- The scripted (non-stock) opponent controller, the diagnostic `forces`/`locomotor_probes`
  scenario inputs, the tooling self-tests and superseded decisions D6, D7, D9, D12, D17, D19.
- Doc claims about tests that D34 removed.

## Remaining cost to watch

The UAT queue (user-owned) is the largest per-task document. Verification remains cheap
(about 35 s pre-commit, 3.7 s for the ten-minute skirmish scenario).
