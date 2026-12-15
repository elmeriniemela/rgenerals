# Next: the last Generals' Challenge opponent

Milestone 8 ([PLAN](PLAN.md#milestones)) is next in the D22 order
([DECISIONS](DECISIONS.md)). The USA, GLA and China campaigns, the Air Force
General's first five challenges and the Superweapon General's `GC_AirGeneral` and
`GC_ChinaBoss` play to their victories ([SCRIPTS](SCRIPTS.md#players-and-teams)),
leaving one Generals' Challenge opponent. Play
`maps/GC_LaserGeneral/GC_LaserGeneral.map` (Campaign.ini `CHALLENGE_0` Mission06 for
the Air Force General, or `CHALLENGE_3` Mission04 for the Superweapon General) with
`gc_walkthrough` in the installed `campaign` module from its scripts' objectives to
its victory script, and the campaign's next mission starts. Neither general's plan
wins it within 180000 frames: the one nearby supply dock holds 400 boxes, the Laser
General keeps 27 build facilities and rebuilds what falls with unlimited money, and
ten more map sides hold eight Patriots each.

## Outcome

- An installed walkthrough test gives the human player's orders (read from the map's
  scripts and objectives, not tuned to rsage's runs), reaches the mission's victory
  script and starts the next mission without a boundary.
- Every boundary the walkthrough reaches is ported from the original source on the way,
  not allowed.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md), the `campaign` installed module and
  [WORKFLOW](WORKFLOW.md#verification).
- `rsage assets scripts 'maps/GC_LaserGeneral/GC_LaserGeneral.map' --full` for the
  mission's sides, teams and scripts; ScriptEngine, ScriptActions and ScriptConditions
  for what they reach; CampaignManager and ChallengeMenu for the challenge's start and
  the mission after it.

## Acceptance

- The walkthrough test and any new source-derived gameplay tests pass with no allowed
  boundaries; relevant exact tests, formatting and Clippy pass.
