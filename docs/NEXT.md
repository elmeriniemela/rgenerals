# Next: the fifth campaign mission walkthrough

Milestone 8 ([PLAN](PLAN.md#milestones)) is next in the D22 order
([DECISIONS](DECISIONS.md)). `md_usa01` to `md_usa04` play to their victories
([SCRIPTS](SCRIPTS.md#players-and-teams)). Play `maps/md_usa05/md_usa05.map` the same
way: the player captures the two Toxin Missile Sites and two Toxin Vats before the
launch countdown ends (the 'Toxin Structures Captured' counter reaching 4 stops the
Toxin Missile Launch); the win timer, END_CINE and the Raptor ending then reach
VICTORY, and the next Campaign.ini mission starts.

## Outcome

- An installed walkthrough test gives the human player's orders (read from the map's
  scripts and objectives, not tuned to rsage's runs), reaches the mission's victory
  script and starts the next mission without a boundary.
- Every boundary the walkthrough reaches is ported from the original source on the way,
  not allowed.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md), the `campaign` installed module and
  [WORKFLOW](WORKFLOW.md#verification).
- `rsage assets scripts 'maps/md_usa05/md_usa05.map' --full` for the mission's sides,
  teams and scripts; ScriptEngine, ScriptActions and ScriptConditions for what they
  reach; CampaignManager for the mission after it.

## Acceptance

- The walkthrough test and any new source-derived gameplay tests pass with no allowed
  boundaries; relevant exact tests, formatting and Clippy pass.
