# Next: China production exits and horde bonuses for milestone 7a

Milestone 7a ([STATUS](STATUS.md)): all factions with their stock AI on Tournament
Desert, China first. Every commit rewrites this file for the following task.

## Outcome

A China player can train units from the Barracks and War Factory and they leave the
building the original way (`QueueProductionExitUpdate`: the exit delay, the initial
burst and the rally point), and Red Guard, Battlemaster and Gattling hordes gain the
horde weapon bonus (`HordeUpdate`), including Nationalism. These are the China
modules every China game reaches first.

## First reads

- [PRODUCTION](PRODUCTION.md): exits, doors and rally points as ported for USA.
- [UPGRADES](UPGRADES.md) and [ATTACK](ATTACK.md#weapons-armor-and-damage) for weapon
  bonus conditions.
- Original `QueueProductionExitUpdate`, `HordeUpdate`, `Object::setWeaponBonusCondition`
  and China's `FactionBuilding.ini`/`ChinaInfantry.ini` entries.
- `skirmish::usa_tech_tree_unported_modules`: the same inventory for FactionChina
  lists the remaining China stubs (EMPUpdate, OverchargeBehavior, PropagandaTower,
  WeaponBonusUpdate, NeutronBlast, MissileLauncherBuildingUpdate, minefields, cash
  hack, HelixContain, SpyVisionUpdate, model-condition upgrades).

## Acceptance

- Port both modules with stock-data `play` tests: a China Barracks and War Factory
  producing to a rally point, and a Red Guard horde gaining and losing its bonus.
- Keep the USA milestone regressions passing.
- Verify headlessly with [WORKFLOW](WORKFLOW.md). Give the user the viewer command
  for play-testing; agents never launch it.
