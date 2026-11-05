# Base defenses: Patriot battery

The stock USA `AmericaPatriotBattery` guards a base with `PatriotMissileWeapon`
through the ported turret, idle acquisition and missile paths ([MISSILE](MISSILE.md)).
Evidence is source-derived plus a stock-data scenario; no stock executable has been
used as an oracle.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/patriot-base-defense.json --paused
```

A powered Patriot destroys an attack-moving Crusader with clips of four missiles; once
its power plant is sold it goes dark and a second Crusader destroys it.

## Implemented

| Behavior | Source | Rust |
|---|---|---|
| Weapon choice | `WeaponSet::chooseBestWeaponForTarget`: AutoChooseSources (the DEFAULT_SWITCH_WEAPON test is the FROM_AI bit), PreferredAgainst, anti masks; the chosen slot fires when its weapon is in the ported subset ([AIRCRAFT](AIRCRAFT.md#air-attacks)) | `weapon_set::choose`, `definitions` slot candidates |
| Turret pitch | `TurretAIAimTurretState::update`: target pitch `ASin`, `MinPhysicalPitch`, `GroundUnitPitch` scaled by distance over range; idle scan intervals/angles | `turret::desired_pitch` |
| Power | `Energy::addProduction/addConsumption` -> `Player::onPowerBrownOutChange` -> DISABLED_UNDERPOWERED on POWERED objects | `power_brown_out` |
| Disabled updates | `GameLogic::update`: a disabled object's module runs only if `getDisabledTypesToProcess` intersects (Physics, SlowDeath: all; AI: HELD) | the scheduler loop |
| Assistance | `Weapon::processRequestAssistance`, `AssistedTargetingUpdate::isFreeToAssist` | `request_assistance` (an assist is a boundary note) |
| Body | `StructureBody` and `HiveStructureBody` (Fire Base) as `ActiveBody`; a hive hit by a `PropagateDamageTypesToSlavesWhenExisting` type is a boundary note (no pass-through to slaves or riders) | definitions, `World::hit` |

## Not ported

`assistAttack` (locking the SECONDARY assist weapon for a clip) and its feedback lasers,
firing non-PRIMARY slots (air targets choose TERTIARY and record a boundary), shared
reload times, radar loss on brown-out, power sabotage, other disabled types,
`StealthDetectorUpdate`, `BaseRegenerateUpdate`, flame and damage effects.
