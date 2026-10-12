# Next task: low power and the construction speed penalty

Players can build, sell and lose buildings, but losing a power plant has no consequence
beyond a number. [STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns
coverage and [UAT](UAT.md) owns pending visual review.

## Outcome

Port `Energy` and the low-power effects: `Player::hasLowPower`, the production-speed
penalty on construction and unit production (`LowEnergyPenaltyModifier`,
`MinLowEnergyProductionSpeed`, `MaxLowEnergyProductionSpeed`), the power bar bookkeeping
for sold/destroyed/under-construction producers and consumers, and the
disabled-for-low-power modules (e.g. radar, defences). Deliver a scenario where destroying
the only power plant slows production until a replacement is built, with expectations.

## Active contract

- Port the original energy arithmetic and update order; unsupported branches (upgrades,
  science powers, overcharge) are explicit boundaries, never silent skips.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `Energy.cpp`, `Player.cpp` energy hooks, `ProductionUpdate.cpp` low-power speed,
  `BuildAssistant.cpp`/`DozerAIUpdate.cpp` construction speed.
- [CONSTRUCTION](CONSTRUCTION.md), [PRODUCTION](PRODUCTION.md), [SELL](SELL.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
