# Next task: unit veterancy promotion presentation and upgrades (Upgrade system)

Units level up, but nothing can be researched. [STATUS](STATUS.md) indexes capabilities,
[PARITY](PARITY.md) owns coverage and [UAT](UAT.md) owns pending visual review.

## Outcome

Port the `Upgrade` system: `UpgradeCenter`/`UpgradeTemplate` data, player upgrade state
(`Player::addUpgrade`, `hasUpgradeComplete`), the production-queue entry for an upgrade
(`MSG_QUEUE_UPGRADE`, `ProductionUpdate` upgrade branch with cost/refund/cancel), and the
upgrade modules stock USA units use (`MaxHealthUpgrade`, `ArmorUpgrade`, `WeaponSetUpgrade`,
`ExperienceScalarUpgrade`). Deliver a scenario where the USA war factory researches
Composite Armor and a Crusader's maximum health rises, with expectations.

## Active contract

- Port the original upgrade trigger order and cost arithmetic; unsupported modules
  (powers, sciences, locomotor upgrades) are explicit boundaries, never silent skips.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `Upgrade.cpp`, `UpgradeModule.cpp`, `ProductionUpdate.cpp` (upgrade queue entries),
  `Player.cpp` upgrade state, `MaxHealthUpgrade.cpp`, `ArmorUpgrade.cpp`; stock
  `Upgrade.ini` entries.
- [PRODUCTION](PRODUCTION.md), [VETERANCY](VETERANCY.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
