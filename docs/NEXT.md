# Next: mission team creation, moves and area conditions

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The installed maps' scripts most often reach these still-unported calls:
CREATE_UNNAMED_ON_TEAM_AT_WAYPOINT, MOVE_TEAM_TO, and the conditions
NAMED_OWNED_BY_PLAYER and PLAYER_HAS_COMPARISON_UNIT_KIND_IN_TRIGGER_AREA. Port them
beside the existing CREATE_NAMED_ON_TEAM_AT_WAYPOINT, team order and trigger-area
paths, tracing the original call sites.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Mission scripts spawn unnamed team members at waypoints, move whole teams to
  waypoints, and test object ownership and per-kind counts in trigger areas as the
  original does.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md) and [WORKFLOW](WORKFLOW.md#verification).
- `objects/scripts`, `objects/team_scripts`; original
  `ScriptActions::doCreateUnnamedObjectOnTeamAtWaypoint`, `doMoveTeamToWaypoint`,
  `ScriptConditions::evaluateNamedOwnedByPlayer` and
  `evaluatePlayerHasComparisonUnitKindInTriggerArea` via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover each call. Local integration decodes the
  installed maps' uses headlessly with no boundary left. Relevant exact tests,
  formatting and Clippy pass.
