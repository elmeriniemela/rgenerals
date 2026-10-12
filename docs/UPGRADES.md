# Upgrades

Player upgrades are researched through a producer's queue and then change the objects
that carry upgrade modules. `MSG_QUEUE_UPGRADE` (`AIGroup::queueUpgrade`) charges the
upgrade's `BuildCost`, adds a `PRODUCTION_UPGRADE` entry to the queue and marks the
upgrade in production for the player; the entry runs for `BuildTime` seconds (no power
penalty, unlike units); on completion `Player::addUpgrade(COMPLETE)` and
`Player::onUpgradeCompleted` make every object of the player run
`Object::updateUpgradeModules`: each upgrade module whose `TriggeredBy` names are complete
(all of them with `RequiresAllTriggers`, none of its `ConflictsWith` names) fires once.
New objects run the same check when created or when a construction completes.
`MSG_CANCEL_UPGRADE` removes the entry and refunds. Evidence is source-derived logic plus a
stock-data scenario with replay; no stock executable was used.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/upgrade-composite-armor.json --paused
```

The Strategy Center researches Composite Armor ($2000, 1800 frames, visible in the HUD
queue); at tick 1812 the existing Crusader goes from 480 to 680 health and a Crusader
built afterwards is born with 680.

## Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Queue / cancel | `MSG_QUEUE_UPGRADE`, `AIGroup::queueUpgrade`, `ProductionUpdate::queueUpgrade/cancelUpgrade/isUpgradeInQueue`, `Object::canProduceUpgrade` | `objects/upgrade.rs`: `queue_upgrade`, `cancel_upgrade` |
| Research | `ProductionUpdate::update` (`PRODUCTION_UPGRADE`), `UpgradeTemplate::calcTimeToBuild` | `update_production` upgrade branch |
| Player state | `Player::addUpgrade`, `hasUpgradeComplete/InProduction`, `onUpgradeCompleted` | `World::player_upgrades`, `complete_upgrade` |
| Modules | `UpgradeMux::wouldUpgrade/attemptUpgrade`, `Object::updateUpgradeModules` | `upgrade::Trigger`, `update_upgrade_modules` |
| Effects | `MaxHealthUpgrade`, `ExperienceScalarUpgrade`, `ActiveBody::setMaxHealth` | `Effect::MaxHealth`, `Effect::ExperienceScalar` |

Stock data note: the Crusader carries two identical `MaxHealthUpgrade` modules for Composite
Armor (+100 each, `ADD_CURRENT_HEALTH_TOO`), so both fire.

Not ported: object upgrades (a boundary note when queued), `RemovesUpgrades`, upgrade
modules other than the two above (a boundary note when they would fire; modules that are also
update modules stay stubs), sciences, upgrade FX/sounds and the unit-specific research
bonuses.
