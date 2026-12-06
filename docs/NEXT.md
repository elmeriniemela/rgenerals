# Next: AI structure repair and bridge conditions

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The installed maps' scripts still reach PLAYER_REPAIR_NAMED_STRUCTURE
(`AIPlayer::repairStructure` and `updateBridgeRepair`: a queued structure that a
found or queued dozer repairs) and the BRIDGE_BROKEN and BRIDGE_REPAIRED
conditions. Port them beside the existing script calls, tracing the original call
sites.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- AI players repair structures the scripts name, and missions react to bridges
  breaking and being repaired as the original does.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md) and [WORKFLOW](WORKFLOW.md#verification).
- `objects/scripts`, `objects/team_scripts`, `scripts.rs`; original `ScriptActions`
  and `ScriptConditions` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover each call. Local integration
  (`installed_map_mission_calls_decode`) lists them as ported with no stock use left
  unported. Relevant exact tests, formatting and Clippy pass.
