# Upgrades, veterancy and sciences

`MSG_QUEUE_UPGRADE` charges BuildCost and runs a PRODUCTION_UPGRADE queue entry; on
completion `Player::onUpgradeCompleted` makes every object run
`updateUpgradeModules` (TriggeredBy, RequiresAllTriggers, ConflictsWith); new objects
check on creation and construction completion. Evidence: source-derived ports with
synthetic veterancy tests and stock-data `base::`, `combat::` and `abilities::` tests
(local).

## Veterancy

`ExperienceTracker` levels change maximum health (same fraction), damage and rate of
fire; bonus flags combine the level with the object's weapon bonus condition.
Promotions show LevelGainedAnimation and play UnitPromoted. Experience sinks
(ExperienceSinkForRider), ExperienceScalarUpgrade and garrison bonuses redirect or
scale gains; pilots are in [OBJECTS](OBJECTS.md#pilots).

## Weapon bonuses

The modules that set weapon bonus condition bits restart running shot delays on each
change (`onWeaponBonusChange`).

## Overcharge

`OverchargeBehavior` adds EnergyBonus and drains health as PENALTY damage until it
switches itself off (stock threshold 0%, so a reactor left on burns down).

## Generals' promotions

Skill points from kills buy sciences (`isCapableOfPurchasingScience`), and every added
science readies its special powers at once. The skirmish AI spends points on a random
SkillSet and fires ready powers at the richest enemy spot
(`computeSuperweaponTarget`; Cluster Mines guard its own base entrance, Sneak Attack
finds room beside the enemy base). Scripts set science availability and skill-point
modifiers.

## Upgraded sets

`WeaponSetUpgrade` and `ArmorUpgrade` set the PLAYER_UPGRADE weapon and armor sets
([ATTACK](ATTACK.md#weapon-coverage)).

## Drones

Battle, Scout and Hellfire drones come from `ObjectCreationUpgrade`; `SlavedUpdate`
checks repair, the master's victim, scouting and guard wandering every seven frames.

## Battle plans

`BattlePlanUpdate` unpacks and packs the Strategy Center, sets the army's BATTLEPLAN_*
bonuses, paralyzes on change, scales sight for Search and Destroy and unlocks the
Bombardment gun.

## Other upgrade modules

CommandSet, WeaponBonus, Stealth (spawn slaves included), LocomotorSet, GrantScience,
PassengersFire, ReplaceObject (fake buildings made real), GrantUpgradeCreate,
ModelCondition, Radar (with RadarUpdate extension) and CostModifier upgrades take
effect when triggered; RemovesUpgrades resets them. Radar is lost while disabled or
browned out.

## Not ported

- Upgrade module types not listed above record a boundary note when they would act.
- The Strategy Center's SpecialAbility recharge.
