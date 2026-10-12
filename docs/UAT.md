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

### Scripted opponent skirmish

Scenario `scenarios/scripted-rush.json`. New: player 2 is a scripted controller (not the stock AI) that
keeps training Rangers and, once five idle ones stand at its rally point, sends them against player 1's
barracks; player 1's three recorded Rangers defend. Inspect the HUD message list (the opponent's
decisions appear as ordinary player-2 messages), the wave leaving around tick 1400, Rangers dying, and
the player 1 barracks ending damaged but standing (health 392.5). Known limits: no fog of war or
victory conditions, building/death effects and rubble are not drawn ([CONTROLLER](CONTROLLER.md)).

```bash
cargo run --release -p rsage-viewer -- scenarios/scripted-rush.json --paused
```

### USA base expansion

Scenario `scenarios/base-expansion.json`. New: from one dozer, a power plant, a supply pile and
$9000 the dozer builds a barracks, is refused a supply center beside the pile (no charge) and builds
it at a legal spot, then a war factory (needs the center). The new barracks trains a Ranger, the new
center a Chinook that flies to the pile alone and delivers $600, the new war factory a Humvee. Inspect
HUD money and expectations (site progress, queues, `AI_FOLLOW_EXITPRODUCTION_PATH` then `AI_IDLE`/
`AI_DOCK`) and the produced units standing at the right buildings. Known limits: construction meshes,
supply-center model, door animation, the center's free Chinook and tank production are not ported.

```bash
cargo run --release -p rsage-viewer -- scenarios/base-expansion.json --paused
```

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
