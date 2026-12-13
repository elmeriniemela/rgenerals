# Next: the second GLA campaign mission walkthrough

Milestone 8 ([PLAN](PLAN.md#milestones)) is next in the D22 order
([DECISIONS](DECISIONS.md)). The USA campaign and `md_gla01` play to their victories
([SCRIPTS](SCRIPTS.md#players-and-teams)). Play `maps/md_gla02/md_gla02.map` the
same way: the player captures or destroys the enemy GPS-scrambler and sneak-attack
command centers, then the 'Primary enemy CC' (capture / destroy main CC), whose END
GAME timer reaches VICTORY, and `md_gla03` starts.

## Outcome

- An installed walkthrough test gives the human player's orders (read from the map's
  scripts and objectives, not tuned to rsage's runs), reaches the mission's victory
  script and starts the next mission without a boundary.
- Every boundary the walkthrough reaches is ported from the original source on the way,
  not allowed.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md), the `campaign` installed module and
  [WORKFLOW](WORKFLOW.md#verification).
- `rsage assets scripts 'maps/md_gla02/md_gla02.map' --full` for the mission's sides,
  teams and scripts; ScriptEngine, ScriptActions and ScriptConditions for what they
  reach; CampaignManager for the mission after it.

## Acceptance

- The walkthrough test and any new source-derived gameplay tests pass with no allowed
  boundaries; relevant exact tests, formatting and Clippy pass.
