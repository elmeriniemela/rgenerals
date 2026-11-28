# Next: the GLA tech-tree backlog

Milestone 7a ([PLAN](PLAN.md#milestones)): combat definitions and the shared bonus,
minefield and stealth-grant layer come from the original modules. The USA and the four
China factions have empty `skirmish::faction_tech_tree_backlogs` lists; the four GLA
factions' lists are next, then the China AI. Rewrite this file when the following task
changes.

## Outcome

- Port the GLA rows of `skirmish::faction_tech_tree_backlogs` until they are empty:
  the Terrorist's ConvertToCarBombCrateCollide, the Hijacker's
  ConvertToHijackedVehicleCrateCollide and HijackerUpdate, the Angry Mob's
  MobMemberSlavedUpdate, then AnimationSteeringUpdate, BattleBusSlowDeathBehavior,
  CashBountyPower, DemoTrapUpdate, FireOCLAfterWeaponCooldownUpdate, RadiusDecalUpdate
  and SpawnPointProductionExitUpdate. Repin the table from the test's printed list,
  then run a GLA AI-against-AI game.
- Fix new play-test reports first. Trace the original call sites before changing
  behavior (D32 in [DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7a) and
  [WORKFLOW](WORKFLOW.md#verification).
- [ATTACK](ATTACK.md#sabotage) (the CrateCollide family), [OBJECTS](OBJECTS.md) and the
  original modules via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic tests where the rules are arithmetic, plus a stock `play`
  test for each ported unit.
- Verify headlessly with exact tests, formatting and Clippy.
