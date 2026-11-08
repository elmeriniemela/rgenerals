# Next task: finish the damage lifecycle (milestone 6 step 5)

The stock USA AI on Tournament Desert reaches no unported script or AI path, and
`skirmish::usa_ai_destroys_an_idle_player` pins its game against an idle player
([SCRIPTS](SCRIPTS.md#reached-boundaries-of-the-stock-usa-ai)). Step 5 is partly done:
the remaining death lifecycle notes are still stubs. Then step 8's fog part 2 and the user play-test.

## Outcome

`TransitionDamageFX` damage states, `PoisonedBehavior`, `ToppleUpdate`, `EjectPilotDie`,
`TempWeaponBonusHelper`/weapon status and collision response on every object that has
them, each with its own module kind so the factory report counts ports honestly. OCL
`LIKE_EXISTING` structure placement is China and GLA only and goes with milestone 7. Done: `UpgradeDie` (lost drones can be bought
again), `PointDefenseLaserUpdate` with the AIRBORNE_TARGET status,
damage states (locomotor penalty, structure rubble, map `objectInitialHealth`),
client-only `TransitionDamageFX`/`FXListDie`/`KeepObjectDie`, `PoisonedBehavior`,
ground `EjectPilotDie` with `VeterancyGainCreate`, and the AI pilot's
`PilotFindVehicleUpdate` into a vehicle, the `Upgrade_Veterancy_*` upgrades (elite
self-repair) and map `objectVeterancy` and `objectSelectable`, the `ScoreKeeper`, `LIKE_EXISTING` falling, client-side death FX,
the parachute pilot ejection (helicopters and `PutInContainer`), `ToppleUpdate`,
`StatusDamageHelper` (the Avenger's FAERIE_FIRE), fling deaths, `JetSlowDeathBehavior`,
collision response (blocking, pushes, crushing, a shell's physics push), `FireSpreadUpdate`
and `FireWeaponCollide` (burning trees light their neighbours). `TempWeaponBonusHelper` is China's
Frenzy only and goes with the China roster.

## First reads

- [OBJECTS](OBJECTS.md) death and damage sections, `objects.rs` die modules,
  `crates/rsage-scenario/src/factory.rs` module mapping.
- Original `Object/Behavior` and `Object/Die` sources for each module.

## Acceptance

- Each ported module has a focused stock-data or synthetic test as it lands.
- The whole-skirmish test still passes; its expectations change only with a reason.
- A [UAT](UAT.md) entry names each visible damage-state or death change.
