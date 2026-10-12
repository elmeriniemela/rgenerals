# Next task: scripted opponent skirmish (milestone 5)

Construction ([CONSTRUCTION](CONSTRUCTION.md)), supply gathering ([SUPPLY](SUPPLY.md)) and unit
production ([PRODUCTION](PRODUCTION.md)) work for the USA: `scenarios/base-expansion.json` builds a
barracks, supply center and war factory from a dozer and trains units there.
[STATUS](STATUS.md) indexes capabilities; [PARITY](PARITY.md) owns coverage; [UAT](UAT.md) owns
user review.

## Outcome

A deterministic scripted opponent (explicitly not the stock skirmish AI) plays a second USA
player against the human commands of a recorded scenario: it queues Rangers at its barracks,
sets a rally point, then sends the produced squad at the player's base; defenders fight back and
the first structure or squad is destroyed. The opponent observes the world each tick through a
read-only controller view and can only emit original `GameMessage` commands, so controller runs
replay from the same recorded messages and are never mistaken for stock-AI evidence.

## Active contract

- Retain [host-independent yaw rounding](LOCOMOTOR.md) and exact source-vector checks.
- Define the controller boundary first (inputs: tick, own and visible-by-ownership objects,
  queue state; outputs: `MessageRecord`s) and keep simulation independent of controller code.
  Trace the structure-attack path (`AIAttackState` against a building, `StructureBody` damage and
  `DestroyDie`/death callbacks, pathfinder footprint removal) before editing.
- Preserve update order, arithmetic and random draws. State unsupported: stock AI, fog of war,
  victory conditions, rubble/death effects and upgrades.
- Expose results in scenarios with expectations through the existing CLI/viewer, without new
  viewer modes; record the controller decisions as ordinary messages in session output.

## First reads

- `python3 tools/context.py`; PLAN milestone 5 and 6 boundary; D22, D31.
- [SOURCE_INDEX](SOURCE_INDEX.md) attack and construction rows; [PRODUCTION](PRODUCTION.md)
  for queue commands; [VIEWER](VIEWER.md) for session recording.

## Acceptance

- Focused cases first: command validity for the opponent (money, prerequisites), repeated runs with
  identical checksums, a controller-less replay from the recorded messages, structure death and
  footprint removal, and no controller state in checksums.
- Use synthetic controller tests and a stock-data skirmish scenario; verify deterministic replay and
  headless CLI/viewer agreement.
- Full installed-content acceptance and headless viewer sweep before committing
  ([WORKFLOW](WORKFLOW.md)); add new visual checks to [UAT](UAT.md).
