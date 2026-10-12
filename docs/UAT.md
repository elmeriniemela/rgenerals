# User acceptance review

This is the shared queue for manual visual review. Agents append new scenario
entries to the bottom after headless checks; users review from the top and remove
entries after reviewing them. Agents update existing entries in place.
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

### Default armor targets

Scenario `scenarios/ranger-armor-targets.json`. New: initial actors use the map's
ground height, fixing the reported buried dozer and power plant; full default armor
tables feed the normal rifle/body path. Inspect two Rangers firing at a dozer and power
plant: after four clips the dozer has 235 health and the plant 770, reflecting
25% and 50% rifle damage. Both Rangers stop at tick 120. The HUD expectations
show the target health; no new effects or vehicle weapons are implemented.
Headless checks cover damage, attack/stop and CLI/viewer agreement; visual review
is pending. This is stock-data integration, not stock-executable parity.

```bash
cargo run --release -p rsage-viewer -- scenarios/ranger-armor-targets.json --paused
```

### Map-scenario ground placement

Initial ground actors were corrected in 15 map scenarios, including
`scenarios/base-expansion.json`, `scenarios/ranger-gameplay-terrain.json`,
`scenarios/ranger-sandbox.json`, `scenarios/supply-gather.json`, and
`scenarios/tournament-desert-map.json`. Spot-check that buildings and units rest
on the terrain when paused and during movement/construction. A headless
installed-content test checks all map scenarios against the logical terrain;
the scripted Ranger sandbox click session now leaves Ranger 2 alive after the
corrected ground positions change combat. Visual review of the rendered terrain
is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/base-expansion.json --paused
cargo run --release -p rsage-viewer -- scenarios/tournament-desert-map.json --paused
```
