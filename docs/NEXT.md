# Next task: victory conditions and player defeat

Units can move, attack-move and guard, and fights end in wrecks. A skirmish still never
ends: nothing decides that a side has lost. [STATUS](STATUS.md) indexes capabilities,
[PARITY](PARITY.md) owns coverage and [UAT](UAT.md) owns pending visual review.

## Outcome

Port the skirmish end rule: `GameLogic::update`'s victory check (`VictoryConditions`
multiplayer rules, `Player::isPlayerActive`/`killPlayer`, `hasAnyBuildFacility`,
`hasAnyUnits`), the `RequiresLivePlayer` check of object creation lists and the elimination
of a defeated player's remaining objects. Deliver a scenario where one side loses its last
building and unit, is declared defeated, and the match result is reported with expectations.

## Active contract

- Port the original check cadence and the order of `killPlayer` effects; unsupported
  branches (scripts, observers, alliances) are explicit boundaries, never silent skips.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `GameLogic.cpp`: the victory/defeat update; `Player.cpp`: `isPlayerActive`, `killPlayer`,
  `hasAnyObjects`; `VictoryConditions.cpp`.
- [OBJECTS](OBJECTS.md), [OCL](OCL.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
