# Production, supplies and income

`ProductionUpdate` queues, pays up front, advances the head entry each update and
creates the unit through the object factory, placed by the producer's exit module and
sent along its exit path and rally point (`MSG_QUEUE_UNIT_CREATE`,
`MSG_CANCEL_UNIT_CREATE`, `MSG_SET_RALLY_POINT`); doors gate creation. Dozer-built
producers get their queue at creation. Economy work orders belong to
[SCRIPTS](SCRIPTS.md#economy-production-lifecycle); drawing to
[MODELS](MODELS.md#condition-models). Evidence: source-derived ports with stock-data
`base::` and `skirmish::` tests (local).

## Lifecycle

Queue, cancel and refund, exits, doors and rally points follow the source; a supply
center's free Chinook comes from a one-shot `SpawnBehavior` that costs nothing.

## USA supply gathering

`SupplyCenterDockUpdate`/`SupplyWarehouseDockUpdate` (`DockUpdate`) keep approach
slots from the W3D dock bones; Chinooks, China supply trucks and GLA Workers
(`WorkerAIUpdate`, a dozer and truck in one) gather boxes, deposit money with upgrade
boosts and regroup when piles empty. Floating cash text, temporary stealth and drawn
stock are ported. Dock state lives in a `RefCell` hub (D31).

## Oil derrick income

`AutoDepositUpdate` pays DepositAmount every DepositTiming and the
InitialCaptureBonus once on capture, with UpgradedBoost.

## Repair docks

`RepairDockUpdate` on KINDOF_REPAIR_PAD (the War Factory) heals docked vehicles at the
rate fixed by the first docker (original quirk); Chinooks heal landed at an airfield
([AIRCRAFT](AIRCRAFT.md#landing-at-an-airfield)).

## Internet hacking

`HackInternetAIUpdate` unpacks, pays cash by veterancy level every CashUpdateDelay
(faster inside an Internet Center), floats green cash text and packs up before moving.

## SpawnBehavior

Stinger Sites, Tunnel Networks and Angry Mobs keep SpawnNumber members, replacing the
dead after SpawnReplaceDelay; slaves follow through `SlavedUpdate`
([ATTACK](ATTACK.md#angry-mob)).

## Not ported

- PlayerTemplate ProductionCostChange, ProductionTimeChange,
  ProductionVeterancyLevel and map handicaps (no stock faction or map sets them).
- Captured or destroyed supply centers' manager cleanup (undefined in the original),
  `findClosestByKindOf` order ties.
- The derrick's floating cash text; the repair dock's cached drone ID.
- Orphan reclaiming (CanReclaimOrphans; every stock spawner sets No).
