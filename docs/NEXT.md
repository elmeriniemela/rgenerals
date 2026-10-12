# Next task: selling structures

Buildings can be built, fought over and destroyed, but a player cannot sell one for a
refund. [STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

Port `MSG_SELL` for a selected structure: the sold status, the construction-style
countdown, the refund deposit (`SellPercentage`), the removal of the building and its
footprint, and the `CreateObjectDie`-free exit. Deliver a scenario where a built power
plant is sold, money and power change on the original schedule and the footprint can be
rebuilt on, with expectations.

## Active contract

- Port the original message dispatch, status flags and timing; unsupported branches
  (script sells, captured buildings, garrisons) are explicit boundaries, never silent skips.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `GameLogicDispatch.cpp`: `MSG_SELL`; `Object.cpp`: sold-status handling; `Player.cpp`:
  sell refund; `BuildAssistant.cpp`: `sellObject`; `SellPercentage` in GameData.
- [CONSTRUCTION](CONSTRUCTION.md), [VICTORY](VICTORY.md), [OCL](OCL.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
