# Next task: structure death effects (CreateObjectDie, rubble and debris)

Vehicles blow apart into hulks and debris ([OCL](OCL.md)), but a destroyed building just
vanishes: `CreateObjectDie` and `FXListDie` are boundary notes. [STATUS](STATUS.md) indexes
capabilities, [PARITY](PARITY.md) owns coverage and [UAT](UAT.md) owns pending visual review.

## Outcome

Port `CreateObjectDie` (the creation-list branch of a die module, including its
`ExemptStatus` variant) on the object-creation engine, and the structure death path of the
stock USA buildings: `DestroyDie` ordering, the rubble/debris lists of the power plant and
barracks, and the footprint they leave. Deliver a scenario where a destroyed power plant
leaves its stock rubble objects and debris pieces, with expectations.

## Active contract

- Port the original die-module order and the logic draws of the lists; unsupported nugget
  options are explicit boundaries, never silent skips.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- `CreateObjectDie.cpp`, `DestroyDie.cpp`, `FXListDie.cpp`, `Object::onDie` ordering;
  `AmericaPowerPlant` die modules and the `OCL_*PowerPlant*` lists in `ObjectCreationList.ini`.
- [OCL](OCL.md), `objects.rs::on_die`, [VICTORY](VICTORY.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
