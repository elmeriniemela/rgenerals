# Veterancy

Kills feed experience, experience sets a level, and levels change maximum health and
weapon damage and rate of fire, as in Zero Hour's `ExperienceTracker`. Evidence is
source-derived arithmetic plus stock-data scenarios; no stock executable was used.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-veterancy.json --paused
```

A produced Crusader kills five Humvees (50 experience each). At 200 experience it
becomes a veteran: 480 health becomes 576 with the same health fraction, its shells hit
for 66 and it fires every 50 frames instead of 60. The HUD shows experience, level,
health and shots.

## Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Kill credit | `ActiveBody::attemptDamage` → `Object::scoreTheKill` before `onDie` | `finish_hit` → `World::score_the_kill` |
| Rules for credit | playable victim side, `KINDOF_IGNORED_IN_GUI`, enemies only, none for objects under construction, victim's value at its own level | same checks (map players count as non-playable) |
| Experience | `ExperienceTracker::addExperiencePoints` (trainable killers, the level loop over `ExperienceRequired`) | `add_experience_points`, `veterancy::level_for` |
| Level change | `Object::onVeterancyLevelChanged`, `ActiveBody::onVeterancyLevelChanged` / `setMaxHealth(PRESERVE_RATIO)` | `on_veterancy_level_changed` |
| Weapon bonus | `Weapon::computeBonus`, `WeaponBonusSet::appendBonuses` (bonuses add relative to 1.0), GameData `WeaponBonus` lines and each weapon's own lines | `veterancy::Rules::compute`, `Definitions::bonus` |
| Applied bonuses | `getPrimaryDamage/Radius`, `getDelayBetweenShots`, `getClipReloadTime` (floor of the quotient), `onWeaponBonusChange` restarting a running delay | `World::fire`, `radius_damage`, the level change |
| Shells | `m_extraBonusFlags` = launcher's flags at launch, bonus at detonation | `Flight::bonus_flags` |

Bonus flags come from the level only (VETERAN/ELITE/HERO); `RANGE` is computed but the
stock level bonuses leave it at 100%.

## Not ported

Experience sinks and scalars (`ExperienceScalarUpgrade`), the scoring, bounty and skill
point parts of `scoreTheKill`, `Upgrade_Veterancy_*` upgrades and the modules they
trigger, weapon and armor sets conditioned on a level (a boundary note records them),
pilot ejection and veterancy-inheriting creations, sounds and level-up animations.
Other bonus conditions (horde, garrisoned, battle plans, solo-AI) have no provider yet.
