# User acceptance review

This is the shared queue for manual visual review. Agents add or update entries
when headless checks are ready; the user removes entries after reviewing them.
Removal means reviewed within the stated scope, not complete original-game parity.
Keep known implementation limitations in feature docs and [PARITY](PARITY.md).

Agents: include the scenario path, what changed and what to inspect, plus relevant
known limits. Use the scenario's `review`/`expect` contract; avoid duplicate entries.
Preserve user edits and keep entries pending until the user reports review or
removes them. Read this file when adding or handling reviews, not in every task's
initial context packet. Controls and review procedure: [VIEWER](VIEWER.md),
[WORKFLOW](WORKFLOW.md#visual-checkpoints-user-only).

User launch command (agents must never run it):

```bash
cargo run --release -p rsage-viewer -- scenarios/<name>.json --paused
```

## Pending reviews

No pending reviews. The user reported reviewing all remaining items on 2026-10-12.
