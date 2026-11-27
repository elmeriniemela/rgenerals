# Next: weapon sets and turrets from the original modules

Milestone 7a ([PLAN](PLAN.md#milestones)) starts with its entry criterion: combat
definitions come from the original modules, with no template-name special cases, and
load failures are reported as boundaries. Rewrite this file when the following task
changes.

## Outcome

Every stock weapon set, armor set and turret that the original `WeaponSet`,
`WeaponTemplate` and `TurretAIData` accept loads, so `sim factory` reports no
`weapon set:` failure outside cinematic and campaign-only templates. A set holds
three optional slot weapons, so sets without a PRIMARY (the Battle Bus, the
Demolition general's suicide-only units) work. Zero-damage weapons (Scud Storm,
suicide) and range-less ones (`DummyWeapon`) take the original defaults, as do
turrets without `TurretTurnRate`. `AltTurret` gives a second turret for its slots.
Fix new USA play-test reports first. Trace the original call sites before changing
behavior (D32 in [DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7a) and
  [WORKFLOW](WORKFLOW.md#verification).
- [ATTACK](ATTACK.md#weapons-armor-and-damage), `rsage-scenario` `definitions.rs`,
  `rsage-sim` `shared.rs`, `weapon_set.rs` and `turret.rs`; `Weapon.cpp`,
  `WeaponSet.cpp` and `TurretAI.cpp` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic tests for slot-only sets, zero-damage and default-range
  weapons and two turrets; stock-data gameplay tests for a reached template such as
  the Battle Bus or the Scud Storm.
- `skirmish::faction_tech_tree_backlogs` loses the `weapon set:` rows.
- Verify headlessly with exact tests, formatting and Clippy.
