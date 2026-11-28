# Next: the GLA play-test reports

Milestone 7a ([PLAN](PLAN.md#milestones)): combat definitions and the shared bonus,
minefield and stealth-grant layer come from the original modules. Every faction's
`skirmish::faction_tech_tree_backlogs` list is empty. `skirmish::gla_ai_fights_the_gla_ai`
still reaches four unported paths; port them, then the China AI. Rewrite this file
when the following task changes.

## Outcome

- Port the boundaries `skirmish::gla_ai_fights_the_gla_ai` allows, until its
  `allowed_boundaries` is empty:
  - `death: crate creation not ported`: CreateCrateDie's crates (the salvage crates
    GLA units drop and pick up).
  - `ocl: nugget kind not ported` and `ocl: nugget options not ported`: the
    ObjectCreationList nuggets and options the GLA game reaches.
  - `team: product GLAVehicleTechnical has unsupported movement`: AI team
    production of the Technical.
- Repin the match outcome from the current run, then start the China AI.
- Fix new play-test reports first. Trace the original call sites before changing
  behavior (D32 in [DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7a) and
  [WORKFLOW](WORKFLOW.md#verification).
- [ATTACK](ATTACK.md#special-abilities), [OBJECTS](OBJECTS.md) and the
  original modules via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic tests where the rules are arithmetic, plus a stock `play`
  test for each ported unit.
- Verify headlessly with exact tests, formatting and Clippy.
