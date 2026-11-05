# Dozer repair

`MSG_DO_REPAIR` sends the selected group to repair a damaged friendly (or neutral)
structure: `AIGroup::groupRepair` calls every member's `aiRepair`; a dozer's
`privateRepair` checks `ActionManager::canRepairObject` and the sole-healer rule, then
starts the repair task. It picks a spot beside the building (the same position search a
construction uses), drives there, and every frame heals
`maxHealth * RepairHealthPercentPerSecond / 30` through
`Object::attemptHealingFromSoleBenefactor` (one dozer at a time; the healer is remembered
for two frames) until the building is whole. An idle dozer that has been bored for
`BoredTime` also looks for the closest damaged friendly structure within `BoredRange` and
repairs it by itself. Evidence is source-derived logic plus a stock-data scenario with
replay; no stock executable was used.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/dozer-structures.json --paused
```

From tick 2701 an enemy Ranger chips at the replacement power plant; the idle dozer repairs it
back to 800 health at 16 health per second, including while it is still under fire. In the
sandbox, right click a damaged friendly structure with a dozer selected.

## Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Command | `MSG_DO_REPAIR`, `AIGroup::groupRepair`, `DozerAIUpdate::privateRepair` | `Message::DoRepair`, `World::repair_object` |
| Checks | `ActionManager::canRepairObject`, `canAcceptNewRepair`, `getSoleHealingBenefactor` | `can_repair_object`, `sole_benefactor` |
| Approach | `findGoodBuildOrRepairPosition`, `DozerActionPickActionPos/MoveToActionPos` | the construction task stages (`Task.repair`) |
| Heal | `DozerActionDoActionState` (repair), `attemptHealingFromSoleBenefactor`, `ActiveBody::attemptHealing` | `heal_from_sole_benefactor` |
| Bored repair | `DozerPrimaryIdleState::update`, `findObjectToRepair` | `update_dozer_idle`, `find_object_to_repair` |

Not ported: bridges (their towers and scaffolds), repairing while a build task is pending
(recorded as a boundary), the mine-clearing branch of the bored search, repair sounds and
model conditions, shroud checks, and the other dozer types' tasks.
