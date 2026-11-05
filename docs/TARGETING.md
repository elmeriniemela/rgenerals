# Targeting

Idle units choose targets with `AI::findClosestEnemy` and its partition filters, so
tanks, vehicles and (when the mood allows) structures are acquired like infantry
were. Evidence is source-derived logic plus stock-data scenarios; no stock executable
was used.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-structure-attack.json --paused
```

The enemy Humvee now acquires the Crusader and shoots back until it dies (the tank
ends at 415 of 480 health); `crusader-veterancy.json` shows the same return fire.

## Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Closest enemy | `AI::findClosestEnemy`, `PartitionManager::getClosestObject` | `objects/targeting.rs::find_closest_enemy` |
| Filters | live map enemies, reject buildings unless `ATTACK_BUILDINGS` or a computer player's unit (base defenses pass), within attack range (human players' AI scans), line of sight (mood scans), possible to attack; AIHuntState asks for none of the optional filters | same order |
| Possible to attack | `WeaponSet::getAbleToAttackSpecificObject`, `getAbleToUseWeaponAgainstTarget`, `getVictimAntiMask`, `Weapon::estimateWeaponDamage` | `able_to_attack`, `victim_anti_mask`, `estimate_weapon_damage` |
| Weapon masks | `Anti*` weapon fields, `m_totalAntiMask` | `weapon_set::ANTI_*`, `Definitions.anti` |

Not ported: fog/shroud, stealth detection (stealth-capable victims are never
acquired), containers and garrisons, the insignificant-building filter,
team common targets and airborne target statuses.

With a non-default `AttackPriorityInfo`, findClosestEnemy walks the in-range
candidates near to far: priority 0 is skipped, a container takes its riders' highest
priority, and each candidate's priority drops by distance / AttackPriorityDistanceModifier
(at least 1); the highest wins and a tie goes to the higher unmodified priority.
