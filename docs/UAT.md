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

### Supply-center Chinook production

Scenario `scenarios/supply-production.json`. New: the player queues a Chinook at the
supply center ($1200 leaves the account at once); after 300 frames it appears at the
center, lifts toward the rally point and then, unordered, flies to the supply pile,
loads eight boxes and delivers them for $600. Inspect the HUD money and expectations
(queue progress 0.3 / 50 / done, state `AI_FOLLOW_EXITPRODUCTION_PATH`, then
`AI_DOCK`), that the Chinook is drawn at the center position when it appears and that
it flies on its own. Known limits: the supply center and pile models are not drawn,
no queue UI, door/rally behavior or free starting Chinook ([PRODUCTION](PRODUCTION.md)).

```bash
cargo run --release -p rsage-viewer -- scenarios/supply-production.json --paused
```
