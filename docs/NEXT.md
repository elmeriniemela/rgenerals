# Next: the skirmish AI's last script actions and the Hard AI

Milestone 7a ([PLAN](PLAN.md#milestones)): every faction's
`skirmish::faction_tech_tree_backlogs` list is empty. Every faction and general plays
the USA AI for 48,000 frames, and the USA, China and GLA mirrors and China against
the GLA run 48,000 frames, all without boundaries, at the normal difficulty. China
against the GLA passes the save-restore determinism check. Two actions in the stock
skirmish scripts are still unported. They have not run yet only because their
scripts are not reached: TEAM_ALL_USE_COMMANDBUTTON_ON_NEAREST_OBJECTTYPE (Bomb Truck
disguise, Frenzy, and the Hard AI's GPS Scrambler) and TEAM_GUARD_IN_TUNNEL_NETWORK.
Rewrite this file when the following task changes.

## Outcome

- Port both actions from `ScriptActions.cpp` (`doTeamUseCommandButtonOnNearestObjectType`
  and `doTeamGuardInTunnelNetwork`), with the AI guard-in-tunnel state they need.
- Add Hard-difficulty matches (the slot's `"difficulty": "hard"`) for the GLA and a China
  general against the USA AI, and port each boundary they reach until their
  `allowed_boundaries` is empty.
- Fix new play-test reports first. Trace the original call sites before changing
  behavior (D32 in [DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7a) and
  [WORKFLOW](WORKFLOW.md#verification).
- [SCRIPTS](SCRIPTS.md), [TRANSPORT](TRANSPORT.md) and the original modules via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic tests where the rules are arithmetic, plus a stock `play`
  test for each ported action.
- Verify headlessly with exact tests, formatting and Clippy.
