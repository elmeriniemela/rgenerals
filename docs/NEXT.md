# Next task: attack-move orders and the attack-move state machine

Idle acquisition and targeting are ported ([TARGETING](TARGETING.md)) and wrecks now clean
up after themselves ([OCL](OCL.md)). Units still cannot be told to advance while engaging
whatever they meet. [STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns
coverage and [UAT](UAT.md) owns pending visual review.

## Outcome

Port `MSG_DO_ATTACKMOVETO` through `AIGroup::groupAttackMoveToPosition` to each member's
`aiAttackMoveToPosition`, `AIAttackMoveToState` with its nested attack-move state machine
(idle without scanning, pick-up-crate, attack) and the mood-driven acquisition it relies
on. Deliver a scenario where a Crusader group attack-moves past enemy units and a
structure, engaging targets on the way, with expectations.

## Active contract

- Port the original draw order and update order; unsupported branches (crates, guard,
  formations) are explicit boundaries, never silent skips.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `AIGroup.cpp`: `groupAttackMoveToPosition`; `AIUpdate.cpp`: `aiAttackMoveToPosition`;
  `AIStates.cpp`: `AIAttackMoveToState`, `AIAttackMoveStateMachine`.
- `GameLogicDispatch.cpp`: `MSG_DO_ATTACKMOVETO`; [ATTACK](ATTACK.md), [MOVEMENT](MOVEMENT.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
