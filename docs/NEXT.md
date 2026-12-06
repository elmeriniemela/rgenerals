# Next: mission orders, relations and sciences

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The installed maps' scripts next most often reach these unported actions:
TEAM_GARRISON_SPECIFIC_BUILDING, TEAM_GUARD_FOR_FRAMECOUNT,
NAMED_USE_COMMANDBUTTON_ABILITY, NAMED_FIRE_SPECIAL_POWER_AT_WAYPOINT,
PLAYER_RELATES_PLAYER, PLAYER_GRANT_SCIENCE and PLAYER_SCIENCE_AVAILABILITY. Port
them beside the existing team orders, command-button, special-power, relationship
and science paths, tracing the original call sites.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Mission scripts garrison teams into named buildings, guard for a frame count, use
  command-button abilities and fire special powers from named units, change player
  relationships and grant or gate sciences as the original does.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md) and [WORKFLOW](WORKFLOW.md#verification).
- `objects/scripts`, `objects/team_scripts`; original `ScriptActions`
  (`doTeamGarrisonSpecificBuilding`, `doTeamGuardForFramecount`,
  `doNamedUseCommandButtonAbility`, `doNamedFireSpecialPowerAtWaypoint`,
  `changePlayerRelationship`, `doPlayerGrantScience`, `doPlayerScienceAvailability`)
  via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover each call. Local integration
  (`installed_map_mission_calls_decode`) lists them as ported with no stock use left
  unported. Relevant exact tests, formatting and Clippy pass.
