# Next: AI matches on every official map

Milestone 10 is active ([PLAN](PLAN.md#milestones)). Two stock AIs play Tournament
Desert to 48,000 frames without an unported boundary (`skirmish::ai_match`), and
`skirmish::map_backlogs` only loads each map. Other maps' terrain, map objects and
scripts are not yet played through.

## Outcome

- An installed inventory, `skirmish::map_match_backlogs`, plays two stock AIs (a
  faction pair rotated per map) on every official MapCache.ini map with its map
  objects and lists, per map, the `World::boundaries` reached and any panic, most
  reached first.
- Ports for what it lists, in the owning feature docs, until the list is empty.

## First reads

- [SCRIPTS](SCRIPTS.md#ai-suites) and `rsage_scenario::suite`.
- `skirmish::ai_match` and `skirmish::map_backlogs` in `rsage-scenario`'s installed
  tests.

## Acceptance

`skirmish::map_match_backlogs` passes with an empty list, and each port has its own
exact-name test.
