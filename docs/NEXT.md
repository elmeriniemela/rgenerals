# Next: the first campaign mission walkthrough

Milestone 8 ([PLAN](PLAN.md#milestones)) is next in the D22 order
([DECISIONS](DECISIONS.md)). Every Campaign.ini mission now loads without a reached
boundary (`skirmish::mission_backlogs`); no mission has yet been played to its end.
Play the first USA mission, `maps/md_usa01/md_usa01.map`, as a human player would:
its objectives, scripted teams, briefings and victory script, through to the next
mission's start.

## Outcome

- An installed walkthrough test gives the human player's orders (read from the map's
  scripts and objectives, not tuned to rsage's runs), reaches the mission's victory
  script and starts `md_usa02` without a boundary.
- Every boundary the walkthrough reaches is ported from the original source on the way,
  not allowed.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md), [VIEWER](VIEWER.md#game-shell) (campaign
  starts and Save & Continue) and [WORKFLOW](WORKFLOW.md#verification).
- `rsage assets scripts 'maps/md_usa01/md_usa01.map' --full` for the mission's sides,
  teams and scripts; ScriptEngine, ScriptActions and ScriptConditions for what they
  reach; CampaignManager for the mission sequence.

## Acceptance

- The walkthrough test and any new source-derived gameplay tests pass with no allowed
  boundaries; relevant exact tests, formatting and Clippy pass.
