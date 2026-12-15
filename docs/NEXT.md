# Next: batch AI suites

Milestone 9's last requirement in the D22 order ([DECISIONS](DECISIONS.md),
[PLAN](PLAN.md#milestones)) is a deterministic controller interface for batch AI
suites. LAN games already run in the viewer ([NETWORK](NETWORK.md),
[VIEWER](VIEWER.md#game-shell)).

## Outcome

- A library interface in `rsage-scenario` (no host batch mode, D30) builds skirmishes
  of stock AI players from a map, the seats' factions and difficulties, and a seed;
  swaps seats; runs each game headlessly to its end or a frame limit; and returns
  aggregate results: each game's winner, length, final logic CRC and score totals.
- Repeating a suite gives the same results, and a seat swap gives each faction the
  other start.
- The boundaries left are listed in [SCRIPTS](SCRIPTS.md) or [NETWORK](NETWORK.md).

## First reads

- [SCRIPTS](SCRIPTS.md#players-and-teams), [WORKFLOW](WORKFLOW.md#verification) and
  the skirmish installed tests that pin stock AI landmarks.
- In the original source: GameInfo's slots and `startNewGame`'s skirmish setup,
  VictoryConditions and ScoreKeeper.

## Acceptance

An installed test runs a small suite (two seeds, both seat orders, a frame limit)
twice and gets identical aggregate results. Relevant exact tests, formatting and
Clippy pass.
