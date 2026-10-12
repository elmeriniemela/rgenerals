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

### Barracks and war-factory production

Scenarios `scenarios/barracks-production.json` and `scenarios/war-factory-production.json`.
New: two Rangers are queued at a barracks ($225 each, built one after the other), a rally
point is set, each Ranger appears at the barracks, walks out and parks at the rally point
(the second beside the first), then both attack and kill an enemy Ranger. The war factory
queues a Humvee: its progress passes 100% while the door opens (98 frames), the Humvee
appears at tick 404 and drives to the rally point. Inspect the HUD expectations and that
produced units appear at the building and keep to the rally point. Known limits: the
barracks/war-factory models may not be drawn, no door animation or queue UI, no tank
production ([PRODUCTION](PRODUCTION.md)).

```bash
cargo run --release -p rsage-viewer -- scenarios/barracks-production.json --paused
cargo run --release -p rsage-viewer -- scenarios/war-factory-production.json --paused
```
