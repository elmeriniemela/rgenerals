# Next task: guard orders and the guard state machine

Attack-move marches and fights ([ATTACK_MOVE](ATTACK_MOVE.md)); units still cannot hold and defend
a position. [STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

Port `MSG_DO_GUARD_POSITION` through `AIGroup::groupGuardPosition` to each member's
`aiGuardPosition`, `AIGuardState` with its guard machine (inner/outer scan, attack, return to
the guard point) and `AIGuardInnerState`/`AIGuardOuterState`/`AIGuardReturnState` data from the
AI settings. Deliver a scenario where a Crusader guarding a point attacks an intruder inside
its guard range, returns afterwards, and ignores a target outside it, with expectations; add a
sandbox key for the order.

## Active contract

- Port the original draw order and update order; unsupported branches (tunnels, flying,
  retaliation, stealth) are explicit boundaries, never silent skips.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `AIGroup.cpp`: `groupGuardPosition`; `AIUpdate.cpp`: `aiGuardPosition`, `privateGuardPosition`;
  `AIStates.cpp`: `AIGuardState`, `AIGuardMachine` states, `AIGuardInnerState`.
- `AIData.ini` guard ranges (`GuardInner*`, `GuardOuter*`); [TARGETING](TARGETING.md), [ATTACK_MOVE](ATTACK_MOVE.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
