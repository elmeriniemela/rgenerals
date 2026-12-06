# Next: mission ownership, relations, money and attack reports

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The installed maps' scripts next most often reach these unported simulation calls:
TEAM_TRANSFER_TO_PLAYER, CREATE_OBJECT, NAMED_/TEAM_FOLLOW_WAYPOINTS_EXACT,
PLAYER_SET_OVERRIDE_RELATION_TO_TEAM (with its removal and
TEAM_SET_OVERRIDE_RELATION_TO_PLAYER), PLAYER_SET_MONEY, TEAM_ATTACK_NAMED and the
conditions TEAM_ATTACKED_BY_PLAYER and NAMED_ATTACKED_BY_PLAYER. Port them beside the
existing team orders, waypoint paths, relationship overrides and damage paths,
tracing the original call sites.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Mission scripts hand teams to other players, place objects, walk exact waypoint
  paths, override player-team relations, set money, attack named targets and react
  to who attacked a team or unit as the original does.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md) and [WORKFLOW](WORKFLOW.md#verification).
- `objects/scripts`, `objects/team_scripts`, `ai/waypoint.rs`; original
  `ScriptActions` and `ScriptConditions::evaluateTeamAttackedByPlayer` /
  `evaluateNamedAttackedByPlayer` (`Team::getAttackedBy`, `Object::getLastDamage`
  bookkeeping) via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover each call. Local integration
  (`installed_map_mission_calls_decode`) lists them as ported with no stock use left
  unported. Relevant exact tests, formatting and Clippy pass.
