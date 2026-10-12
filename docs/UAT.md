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

### Humvee turret gun

Scenario `scenarios/humvee-turret-attack.json`. New: a produced Humvee attacks an enemy
Ranger and then a power plant with the stock `HumveeGun` through literal turret
idle/aim/fire/hold/recenter states. Inspect the HUD health, shots and state
expectations (stop at tick 850, attack again at tick 1050). Known limits: the static
model does not animate the turret, and passenger fire, missile upgrades and
projectile effects are not ported. Headless checks cover the scenario and replay;
visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/humvee-turret-attack.json --paused
```
