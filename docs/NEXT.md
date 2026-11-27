# Next: the China faction batch

Milestone 7a ([PLAN](PLAN.md#milestones)): combat definitions and the shared bonus,
minefield and stealth-grant layer come from the original modules. China goes first:
its four factions (China and the Tank, Infantry and Nuke generals) share one short
list. Rewrite this file when the following task changes.

## Outcome

- `skirmish::faction_tech_tree_backlogs` lists nothing for the four China factions.
  The modules to port are `HelixContain`, `OverchargeBehavior`, `EMPUpdate`,
  `CashHackSpecialPower`, `SpyVisionUpdate`, `MissileLauncherBuildingUpdate`,
  `NeutronMissileUpdate`, `NeutronMissileSlowDeathBehavior`, `NeutronBlastBehavior`,
  `FirestormDynamicGeometryInfoUpdate`, `ProjectileStreamUpdate` (also USA's last
  row) and `ModelConditionUpgrade`.
- The China AI's script deltas run. A China AI-against-AI game, like
  `usa_ai_fights_the_usa_ai`, reaches no unlisted boundary.
- Fix new USA play-test reports first. Trace the original call sites before changing
  behavior (D32 in [DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7a) and
  [WORKFLOW](WORKFLOW.md#verification).
- [TRANSPORT](TRANSPORT.md) (Helix), [AIRCRAFT](AIRCRAFT.md#payload-delivery)
  (powers), [SCRIPTS](SCRIPTS.md) and the original modules via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic tests where the rules are arithmetic. Stock-data gameplay
  tests for the Helix, the Nuke Silo's missile, EMP, Cash Hack, Spy Vision and
  Overcharge, plus the China AI-against-AI run.
- Verify headlessly with exact tests, formatting and Clippy.
