# User acceptance review

This is the shared queue for manual visual review. Agents append new scenario
entries to the bottom after headless checks; users review from the top and remove
entries after reviewing them. Agents update existing entries in place.
Removal means reviewed within the stated scope, not complete original-game parity.
Keep known implementation limitations in feature docs.

Agents: include the scenario path, what changed and what to inspect, plus relevant
known limits. Use the scenario's `review`/`expect` contract; avoid duplicate entries.
Preserve user edits and keep entries pending until the user reports review or
removes them. Read this file when adding or handling reviews, not in every task's
initial reads. Controls and review procedure: [VIEWER](VIEWER.md),
[WORKFLOW](WORKFLOW.md#visual-checkpoints-user-only).

User launch command (agents must never run it):

```bash
cargo run --release -p rsage-viewer -- scenarios/<name>.json --paused
```

## Pending reviews


## China and GLA

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-china.json
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-gla.json
```

Change: China and GLA can be played, and their gatherers work. Look at: Supply Trucks and Workers
gathering, Workers building, models that fail to draw. Faction powers are still partial.

