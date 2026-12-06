# Next: mission computer players' AIPlayer

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
Every stock map script call now decodes. Mission computer players
(PLAYER_COMPUTER sides that are not skirmish slots) still have no AIPlayer here:
no base building from their map build lists, team building, upgrades,
`AI_PLAYER_*` calls or structure repair. Give them the original AIPlayer
(`Player::setPlayerType` creates it for a computer player; AISkirmishPlayer only
overrides the skirmish parts), reusing the skirmish AI state, and trace
`AIPlayer::update`'s call sites.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Mission computer players build their bases and teams, run AI script calls and
  repair structures as the original's AIPlayer does.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md) and [WORKFLOW](WORKFLOW.md#verification).
- `objects/skirmish_ai`, `scenario/players`; original `AIPlayer`, `AISkirmishPlayer`
  and `Player` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover the AIPlayer paths that differ from
  the skirmish AI. Relevant exact tests, formatting and Clippy pass.
