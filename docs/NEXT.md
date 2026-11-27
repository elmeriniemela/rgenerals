# Next: the shared weapon-bonus and status layer

Milestone 7a ([PLAN](PLAN.md#milestones)): weapon sets, turrets and bodies now come
from the original modules. Next come the bonus and status modules several factions
share, before any faction's units are ported on top of them. Rewrite this file when
the following task changes.

## Outcome

- `skirmish::faction_tech_tree_backlogs` also follows the objects that special powers,
  OCLs and weapons create (the Nuke Silo's missile, the minefield's mines), so each
  faction's list is complete.
- `TempWeaponBonusHelper` and `WeaponBonusUpdate` apply and expire temporary weapon
  bonus conditions; `HordeUpdate` and `PropagandaTowerBehavior` grant theirs.
- `GenerateMinefieldBehavior` and `MinefieldBehavior` lay and run mines.
- Temporary stealth grants (`GrantTemporaryStealth`, `GrantStealthBehavior`) work, so
  the GLA Stealth general's game starts.
- These rows leave every faction's backlog. Fix new USA play-test reports first.
  Trace the original call sites before changing behavior (D32 in
  [DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7a) and
  [WORKFLOW](WORKFLOW.md#verification).
- [UPGRADES](UPGRADES.md) (weapon bonuses), [ATTACK](ATTACK.md#stealth) and the
  original modules via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic tests for bonus lifetimes and minefield layout; stock-data
  gameplay tests with a Propaganda Tower, a horde, a Gattling-mine field and the GLA
  Stealth general's start.
- Verify headlessly with exact tests, formatting and Clippy.
