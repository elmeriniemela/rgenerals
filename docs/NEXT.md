# Next: script map reveal and shroud actions

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The installed maps' scripts still lack the vision actions missions lean on most:
MAP_REVEAL_AT_WAYPOINT, MAP_REVEAL_PERMANENTLY_AT_WAYPOINT,
MAP_UNDO_REVEAL_PERMANENTLY_AT_WAYPOINT, MAP_REVEAL_ALL, MAP_REVEAL_ALL_UNDO_PERM,
MAP_SHROUD_ALL and MAP_SHROUD_AT_WAYPOINT. Port them through the existing shroud
and fog path, tracing the original's looker objects and partition calls.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Temporary reveals clear at a waypoint for the player for the original duration;
  permanent reveals and their named undo keep and release their lookers; reveal-all
  and shroud-all change every cell for the named or every human player as the
  original does. Saves keep the reveal state.

## First reads

- [STATUS](STATUS.md), [PARTITION](PARTITION.md#shroud-and-fog),
  [SCRIPTS](SCRIPTS.md) and [WORKFLOW](WORKFLOW.md#verification).
- `objects/shroud`, `objects/scripts` (MAP_REVEAL_ALL_PERM); original
  `ScriptActions::doRevealMapAtWaypoint`, `doRevealMapPermanentlyAtWaypoint`,
  `doUndoRevealMapPermanentlyAtWaypoint`, `doRevealMapEntire`,
  `doUndoRevealMapEntirePermanently`, `doShroudMapEntire`, `doShroudMapAtWaypoint`
  and PartitionManager reveal/shroud helpers via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover each action's cells, duration and undo.
  Local integration decodes the installed maps' reveal and shroud actions headlessly
  with no boundary left. Relevant exact tests, formatting and Clippy pass.
