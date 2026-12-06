# Next: mission sighting, ownership and unit control calls

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The installed maps' scripts next most often reach these unported simulation calls:
SKIRMISH_PLAYER_HAS_BEEN_ATTACKED_BY_PLAYER, UNIT_EXECUTE_SEQUENTIAL_SCRIPT,
SET_ATTACK_PRIORITY_KIND_OF, BUILDING_ENTERED_BY_PLAYER, TYPE_SIGHTED, ENEMY_SIGHTED,
TEAM_SOME_HAVE_OBJECT_STATUS, OBJECT_ALLOW_BONUSES, TEAM_ATTACK_TEAM,
NAMED_TRANSFER_OWNERSHIP_PLAYER, NAMED_ENTER_NAMED, TECHTREE_MODIFY_BUILDABILITY_OBJECT,
NAMED_ATTACK_TEAM, PLAYER_ALL_BUILDFACILITIES_DESTROYED, NAMED_SET_STEALTH_ENABLED and
PLAYER_DESTROYED_N_BUILDINGS_PLAYER. Port them beside the existing sequential
scripts, attack priorities, team orders, stealth and player statistics, tracing the
original call sites.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Missions run unit sequences, change attack priorities, buildability, ownership
  and stealth, order units against teams and into named units, and react to sighted
  enemies, entered buildings, statuses and destroyed buildings as the original does.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md) and [WORKFLOW](WORKFLOW.md#verification).
- `objects/scripts`, `objects/team_scripts`, `scripts.rs`; original `ScriptActions`
  and `ScriptConditions` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover each call. Local integration
  (`installed_map_mission_calls_decode`) lists them as ported with no stock use left
  unported. Relevant exact tests, formatting and Clippy pass.
