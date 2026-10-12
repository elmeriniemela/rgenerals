# Next task: USA unit production (milestone 5)

Construction ([CONSTRUCTION](CONSTRUCTION.md)), Chinook flight
([LOCOMOTOR](LOCOMOTOR.md#airborne-hover-chinook)) and supply gathering
([SUPPLY](SUPPLY.md)) are implemented. [STATUS](STATUS.md) indexes capabilities;
[PARITY](PARITY.md) owns coverage.

## Outcome

A selected completed USA structure produces a stock unit through original commands:
cost is withdrawn, the queue advances at the original rate, and the unit exits and
joins the shared world, ready for the existing move/attack/gather commands. The
first slice is the supply center producing a Chinook (it also needs the center's
`SpawnBehavior` and `SupplyCenterProductionExitUpdate`, which start gathering).

## Active contract

- Retain [host-independent yaw rounding](LOCOMOTOR.md) and exact source-vector checks.
- Trace `ProductionUpdate` (queue, cost, time, refund on cancel, maximum counts,
  prerequisites), the exit modules, rally points and `MSG_QUEUE_*` commands before
  editing: command predicates, transitions, callbacks, accounting and cleanup.
- Preserve original update order, arithmetic and random draws. State unsupported
  upgrades, veterancy, hordes and production-queue UI explicitly; use stock USA data.
- Expose queue progress, spawned units and money in recorded scenarios with
  expectations through the existing CLI/viewer, without new viewer modes.

## First reads

- `python3 tools/context.py`; PLAN milestone 5; D22, D31 and construction decisions.
- [SOURCE_INDEX](SOURCE_INDEX.md), stock structure definitions and the original
  production modules; [CONSTRUCTION](CONSTRUCTION.md) for shared player accounting.

## Acceptance

- Finish focused cases before full checks: queue/cancel/refund accounting, blocked
  exits, simultaneous queues, invalid commands, and a Chinook that leaves the center
  and gathers on its own.
- Use synthetic state/accounting tests and a stock-data scenario; verify
  deterministic replay and headless CLI/viewer agreement.
- Full installed-content acceptance and headless viewer sweep before committing
  ([WORKFLOW](WORKFLOW.md)); manual visual verification remains pending.

## Visual review

Accepted by the user on 2026-10-11: command-path HUD/AI badges, physics-force demo,
locomotor-goal demo. Open each pending scenario with
`cargo run --release -p rsage-viewer -- <scenario> --paused` (agents never launch it);
its `review` text and expectations say what to look for. G shows the pathfinder
overlay. Pending user review:

- `scenarios/tournament-desert-map.json`: terrain primary blends; overlay with G.
- `scenarios/ranger-move-route.json`: route around the cliff band, run clip.
- `scenarios/ranger-move-attack.json`: move, stop, approach, fire, DYING clip and corpse removal.
- `scenarios/ranger-move-map.json`: route around map structures.
- `scenarios/ranger-group-move.json`: three Rangers march in columns.
- `scenarios/ranger-sandbox.json`: click commands, return fire and corpse removal.
- `scenarios/dozer-build-lifecycle.json`: stop/resume, full refund, footprint reuse and two completed plants.
- `scenarios/dozer-build-power.json`: docking, progress/cash/power, completed plant and departure.
- `scenarios/dozer-move-map.json`: reverse, obstacle detour, stop/resume and static stock model.
- `scenarios/chinook-flight.json`: Chinook lifts to 100 units, flies two legs and overshoots diagonally (original speed quirk); static model.
- `scenarios/supply-gather.json`: Chinook loads 8 boxes at a pile, delivers $600 per trip to the center and finishes the 50-box pile ($4750); the center is not drawn.
- The unified viewer itself (D29): one world view per scenario, review/expectation HUD.
