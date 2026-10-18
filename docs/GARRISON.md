# Garrisons: occupying civilian buildings

Infantry garrison a `GarrisonContain` structure (the stock `CivilianBunker01`), take it
over, fire from its garrison points with the GARRISONED weapon bonus and burst out on
evacuation. Evidence is source-derived plus a stock-data scenario; no stock executable
has been used as an oracle.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/garrison-bunker.json --paused
```

Three Rangers garrison a neutral bunker, which turns to their player; they kill three
attacking enemy Rangers from inside and are evacuated, and the bunker reverts to neutral.

## Lifecycle

Entry, evacuation orders and container death reuse the transport path
([TRANSPORT](TRANSPORT.md)); garrison-specific steps:

| Step | Source | Rust |
|---|---|---|
| Valid container | `GarrisonContain::isValidContainerFor` (allies or neutral owners) | `valid_container_for` |
| Enter | `onContaining`: DISABLED_HELD, OBJECT_STATUS_CAN_ATTACK, WEAPONBONUSCONDITION_GARRISONED, structure position, `recalcApparentControllingPlayer` | `add_to_contain`, `recalc_garrison_owner` |
| Fire points | `update` -> `matchObjectsToGarrisonPoints`/`trackTargets`: attackers take the free point closest to their victim (pristine, damaged or really damaged GARRISONED model FIREPOINTs); `isPassengerAllowedToFire` | `match_garrison_points`, `garrison_point`, `closest_free_point` |
| Heal | `HealObjects`/`TimeForFullHeal` through `attemptHealing` | `update_transport` |
| Targeted | `PartitionFilterRejectBuildings`: an occupied container that can attack is acquired | `garrison_can_attack` |
| Exit | `exitObjectViaDoor` (EVAC_BURST_FROM_CENTER), `onRemoving` (point, bonus, held; empty -> original owner) | `garrison_exit`, `garrison_on_removing` |
| Attackers | `AIAttackState::update`: a victim whose team changed and is no longer an enemy is abandoned | `attack_update` |

The attacker's container obstacle never blocks its line of fire
(`attackBlockedByObstacleCallback`).

## Not ported

Garrison hit-kill weapons, stealth garrisons (`m_hideGarrisonedStateFromNonallies`),
mobile/non-enclosing garrisons (firebases, stations), `InitialRoster`, immunity to
clear-building attacks, model-condition flags and indicator colors in the viewer, and
academy statistics.
