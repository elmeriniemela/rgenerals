# Next: the first Generals' Challenge walkthrough

Milestone 8 ([PLAN](PLAN.md#milestones)) is next in the D22 order
([DECISIONS](DECISIONS.md)). The USA, GLA and China campaigns play to their victories
([SCRIPTS](SCRIPTS.md#players-and-teams)). Play Campaign.ini's `CHALLENGE_0` first
mission, `maps/GC_ChemGeneral/GC_ChemGeneral.map`, as a Generals' Challenge game
(`map_sides` with `"challenge"`, [SCRIPTS](SCRIPTS.md#players-and-teams)) from its
scripts' objectives to its victory script, and the campaign's next mission
(`maps/GC_NukeGeneral/GC_NukeGeneral.map`) starts.

## Outcome

- An installed walkthrough test gives the human player's orders (read from the map's
  scripts and objectives, not tuned to rsage's runs), reaches the mission's victory
  script and starts the next mission without a boundary.
- Every boundary the walkthrough reaches is ported from the original source on the way,
  not allowed.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md), the `campaign` installed module and
  [WORKFLOW](WORKFLOW.md#verification).
- `rsage assets scripts 'maps/GC_ChemGeneral/GC_ChemGeneral.map' --full` for the
  mission's sides, teams and scripts; ScriptEngine, ScriptActions and ScriptConditions
  for what they reach; CampaignManager and ChallengeMenu for the challenge's start and
  the mission after it.

## Acceptance

- The walkthrough test and any new source-derived gameplay tests pass with no allowed
  boundaries; relevant exact tests, formatting and Clippy pass.
