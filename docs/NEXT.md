# Next: China horde bonuses for milestone 7a

Milestone 7a ([STATUS](STATUS.md)): all factions with their stock AI on Tournament
Desert, China first. Every commit rewrites this file for the following task.

## Outcome

Red Guard, Battlemaster and Gattling hordes gain the horde weapon bonus
(`HordeUpdate`: Count others within Radius by bounding sphere, RubOffRadius from a
true member, infantry rescanning every UpdateRate), and `evaluateMoraleBonus` sets
HORDE, NATIONALISM (Upgrade_Nationalism, unless AllowedNationalism is off) and
FANATICISM (bits 1, 4 and 23 of TheWeaponBonusNames) for the weapon bonus flags.

## First reads

- [UPGRADES](UPGRADES.md) and [ATTACK](ATTACK.md#weapons-armor-and-damage) for weapon
  bonus conditions.
- Original `HordeUpdate`, `AIUpdateInterface::evaluateMoraleBonus`, `Object::setWeaponBonusCondition`
  and China's `FactionBuilding.ini`/`ChinaInfantry.ini` entries.
- `skirmish::usa_tech_tree_unported_modules`: the same inventory for FactionChina
  lists the remaining China stubs (EMPUpdate, OverchargeBehavior, PropagandaTower,
  WeaponBonusUpdate, NeutronBlast, MissileLauncherBuildingUpdate, minefields, cash
  hack, HelixContain, SpyVisionUpdate, model-condition upgrades).

## Acceptance

- Port the module with a stock-data `play` test: a Red Guard horde gaining and
  losing its bonus, and Nationalism adding to it.
- Run individual USA regression tests relevant to the changed behavior.
- Verify headlessly with [WORKFLOW](WORKFLOW.md). Give the user the viewer command
  for play-testing; agents never launch it.
