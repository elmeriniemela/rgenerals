# Next: measure the stock skirmish maps, then port bridges

Milestone 7a ([PLAN](PLAN.md#milestones)) has its evidence: every faction's
`skirmish::faction_tech_tree_backlogs` list is empty, every faction and general plays
the USA AI (and the Hard GLA, Stealth and Tank generals the Hard USA AI) for 48,000
frames without boundaries, the mirror and China against GLA matches pass save-restore
determinism, and `skirmish::recorded_skirmish_orders_replay_in_a_fresh_world` replays
a recorded command stream. The user's play-test sign-off per faction is still open.
Milestone 7b (maps) has no measurable "done": only Tournament Desert is play-tested
([TERRAIN](TERRAIN.md#remaining-scope)). Rewrite this file when the following task
changes.

## Outcome

- `skirmish::map_backlogs`: for each stock skirmish map, the unported modules,
  locomotors, script actions and conditions its map objects and map scripts reach,
  most-reached first, in the style of `faction_tech_tree_backlogs`. A map is done when
  its list is empty.
- Then port the bridge family as one subsystem: `BridgeBehavior`, `BridgeTowerBehavior`,
  `BridgeScaffoldBehavior`, destruction and repair, and the pathfinder's bridge layer,
  with a stock play test on a map that has a bridge.
- Fix new play-test reports first. Trace the original call sites before changing
  behavior (D32 in [DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7b) and
  [WORKFLOW](WORKFLOW.md#verification).
- [TERRAIN](TERRAIN.md), [PATHFINDING](PATHFINDING.md) and the original modules via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- The backlog test and the bridge play tests run headlessly with exact names, plus
  formatting and Clippy.
