# Next task: finish the stock USA AI's reached paths (milestone 6 step 8)

A human can play `scenarios/skirmish-play-usa.json` against the stock USA AI
([VIEWER](VIEWER.md#playing)), but the AI still reaches unported script and AI paths.
Its tests stop at tick 100 while its later moves keep changing. Done in step 7: the USA
roster through the command set, plus the first China and GLA units. Later in step 7:
vehicle turrets and the remaining model condition states in the viewer. Then step 5's
damage lifecycle.

## Outcome

Every entry in [SCRIPTS](SCRIPTS.md#reached-boundaries-of-the-stock-usa-ai) ported in
its order. Done: the list itself (SkirmishAmerica uses no sequential-script waits),
`teamAttackCommonTarget` sharing in hunt, guard, mood and attack states, and script
special-power buttons, TEAM_HUNT_WITH_COMMAND_BUTTON's CommandButtonHuntUpdate, team
onDestroyed/onIdle hooks, TEAM_LOAD_TRANSPORTS's partition, moveAllies,
computeAttackPath's findClosestPath fallback, map and start objects' onBuildComplete
and team activation (with LockWeaponCreate's permanent weapon lock). Next: production's
and construction's completion callbacks (89 and 25 notes on the 54k run,
[PRODUCTION](PRODUCTION.md), [CONSTRUCTION](CONSTRUCTION.md)). When the list is
empty, one installed skirmish test pins the AI's stable outcomes (base built, first
attack reaching the enemy, a result on a long run).

## First reads

- [SCRIPTS](SCRIPTS.md#reached-boundaries-of-the-stock-usa-ai), `objects/production.rs`
  (`production:` callbacks note), `objects/construction.rs`.
- Original `ProductionUpdate.cpp` (after the unit is created), `DozerAIUpdate.cpp`
  build completion, `ScoreKeeper`/`Player::onUnitCreated`.

## Acceptance

- Each ported path has a focused test as it lands. The whole-skirmish test is added only
  once the list is empty and guards finished behavior.
- A [UAT](UAT.md) entry names what to look at in the AI's play.
