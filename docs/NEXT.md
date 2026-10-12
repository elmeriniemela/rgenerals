# Next task: vehicle death effects and the ObjectCreationList engine

Crusaders now fight and die ([PROJECTILE](PROJECTILE.md)); their death only removes
health, leaving `death: fling/OCL/weapon phases not ported` boundary notes.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

Port the object-creation path used by vehicle deaths: `ObjectCreationList::create`
(the nuggets the stock Crusader needs), `EjectPilotDie`, `CreateObjectDie`,
`CreateCrateDie`, `FXListDie` (FX are client-side; keep only logic draws) and the
`SlowDeathBehavior` OCL/FX phases, with their logic random draws in order.
Deliver the duel scenario extended so a destroyed Crusader leaves its wreck and
ejects a pilot who can be seen and ordered, with expectations.

## Active contract

- Keep the logic random stream identical to the original's draw order; every new
  object takes the next ID and registers like a produced one.
- Resolve unsupported OCL nuggets explicitly (record a boundary, never skip
  silently); keep existing Ranger/Humvee death results unchanged.
- Evidence: source-derived arithmetic where an extracted routine exists; stock-data
  scenario with replay determinism otherwise.

## First reads

- `ObjectCreationList.cpp`, `EjectPilotDie.cpp`, `CreateObjectDie.cpp`,
  `CreateCrateDie.cpp`, `SlowDeathBehavior.cpp` (OCL/FX phases); the stock Crusader
  death modules in `AmericaVehicle.ini` and `ObjectCreationList.ini`.
- `objects.rs::on_die`, `objects/death.rs`, [OBJECTS](OBJECTS.md).

## Acceptance

- Replay determinism and a stock-data scenario; unchanged earlier scenarios; CLI/viewer
  agreement; record the changed visual outcome and demo command in UAT and the commit.
