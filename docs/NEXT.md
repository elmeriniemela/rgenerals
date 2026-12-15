# Next: the fourth Generals' Challenge walkthrough

Milestone 8 ([PLAN](PLAN.md#milestones)) is next in the D22 order
([DECISIONS](DECISIONS.md)). The USA, GLA and China campaigns and the Air Force
General's first three challenges play to their victories
([SCRIPTS](SCRIPTS.md#players-and-teams)). Play Campaign.ini's `CHALLENGE_0` fourth
mission, `maps/GC_TankGeneral/GC_TankGeneral.map`, as the Air Force General
(`gc_airf_walkthrough` in the installed `campaign` module) from its scripts'
objectives to its victory script, and the campaign's next mission
(`maps/GC_Stealth/GC_Stealth.map`) starts. The shared Air Force plan alone neither
wins it nor `GC_Stealth` (two Stealth General sides) nor `GC_LaserGeneral` within
180000 frames.

## Outcome

- An installed walkthrough test gives the human player's orders (read from the map's
  scripts and objectives, not tuned to rsage's runs), reaches the mission's victory
  script and starts the next mission without a boundary.
- Every boundary the walkthrough reaches is ported from the original source on the way,
  not allowed.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md), the `campaign` installed module and
  [WORKFLOW](WORKFLOW.md#verification).
- `rsage assets scripts 'maps/GC_TankGeneral/GC_TankGeneral.map' --full` for the
  mission's sides, teams and scripts; ScriptEngine, ScriptActions and ScriptConditions
  for what they reach; CampaignManager and ChallengeMenu for the challenge's start and
  the mission after it.

## Acceptance

- The walkthrough test and any new source-derived gameplay tests pass with no allowed
  boundaries; relevant exact tests, formatting and Clippy pass.
