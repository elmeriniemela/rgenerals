# Next task: barracks and war-factory production (milestone 5)

Construction ([CONSTRUCTION](CONSTRUCTION.md)), Chinook flight
([LOCOMOTOR](LOCOMOTOR.md#airborne-hover-chinook)), supply gathering ([SUPPLY](SUPPLY.md))
and supply-center production ([PRODUCTION](PRODUCTION.md)) are implemented.
[STATUS](STATUS.md) indexes capabilities; [PARITY](PARITY.md) owns coverage;
[UAT](UAT.md) owns user review.

## Outcome

A selected completed USA barracks produces Rangers and a war factory produces a
Crusader/Humvee through original commands: ground units leave through
`DefaultProductionExitUpdate`, walk the exit path to the rally point and are ready for
the existing move/attack commands. `MSG_SET_RALLY_POINT` moves where they gather. The war
factory adds its door animation condition (open/wait/close timing gates creation).

## Active contract

- Retain [host-independent yaw rounding](LOCOMOTOR.md) and exact source-vector checks.
- Trace `DefaultProductionExitUpdate` (door reserve/unreserve, exit position and path,
  rally point validity through `clientSafeQuickDoesPathExist`), the `ProductionUpdate`
  door states (`updateDoors`, `setHoldDoorOpen`) and `QuantityModifier` before editing:
  predicates, transitions, accounting and cleanup. Reuse the queue code in
  [PRODUCTION](PRODUCTION.md); do not copy it.
- Preserve update order, arithmetic and random draws. State unsupported upgrades,
  veterancy, hordes, parking places and the queue UI explicitly; use stock USA data.
- Expose queue progress, produced units, rally and money in recorded scenarios with
  expectations through the existing CLI/viewer, without new viewer modes.

## First reads

- `python3 tools/context.py`; PLAN milestone 5; D22, D31 and construction decisions.
- [SOURCE_INDEX](SOURCE_INDEX.md) unit-production row, stock barracks/war-factory
  definitions, [PRODUCTION](PRODUCTION.md) for the shared queue and exit registration.

## Acceptance

- Finish focused cases before full checks: blocked exits, door timing, rally-point
  rejection, simultaneous queues, invalid commands, and a produced Ranger that
  receives and executes a move/attack order.
- Use synthetic state tests and a stock-data scenario; verify deterministic replay and
  headless CLI/viewer agreement.
- Full installed-content acceptance and headless viewer sweep before committing
  ([WORKFLOW](WORKFLOW.md)); add new visual checks to [UAT](UAT.md).
