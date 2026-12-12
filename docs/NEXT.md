# Next: the second campaign mission walkthrough

Milestone 8 ([PLAN](PLAN.md#milestones)) is next in the D22 order
([DECISIONS](DECISIONS.md)). `md_usa01` plays to its victory
([SCRIPTS](SCRIPTS.md#players-and-teams)). Play `maps/md_usa02/md_usa02.map` the same
way: escort the supply trucks from Truck Deploy to the Warehouse Lot, build a base with
the dozers that then arrive, and destroy the GLA_attackers' buildings, through to
`md_usa03`'s start.

## Outcome

- An installed walkthrough test gives the human player's orders (read from the map's
  scripts and objectives, not tuned to rsage's runs), reaches the mission's victory
  script and starts `md_usa03` without a boundary.
- Every boundary the walkthrough reaches is ported from the original source on the way,
  not allowed.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md), the `campaign` installed module and
  [WORKFLOW](WORKFLOW.md#verification).
- `rsage assets scripts 'maps/md_usa02/md_usa02.map' --full` for the mission's sides,
  teams and scripts; ScriptEngine, ScriptActions and ScriptConditions for what they
  reach.

## Acceptance

- The walkthrough test and any new source-derived gameplay tests pass with no allowed
  boundaries; relevant exact tests, formatting and Clippy pass.
