# Next task: USA supply collection (milestone 5)

Construction ([CONSTRUCTION](CONSTRUCTION.md)) and the Chinook's airborne flight
([LOCOMOTOR](LOCOMOTOR.md#airborne-hover-chinook)) are implemented; the supply
economy itself is next. [STATUS](STATUS.md) indexes capabilities;
[PARITY](PARITY.md) owns coverage.

## Outcome

Connect stock USA supply gathering to the shared player economy: a supply center
and Chinook collect finite supplies and deposit income through original commands.

## Active contract

- Trace the complete SupplyCenter/SupplyWarehouse/SupplyTruckAIUpdate and USA Chinook
  lifecycle before editing: command predicates, gather/return/deposit transitions,
  callbacks, accounting and cleanup. Include required flight/docking prerequisites.
- Preserve original update order, arithmetic and random draws. State unsupported
  flight, docking or economy callbacks explicitly; use stock USA behavior.
- Expose income and depleted supply outcomes in recorded scenarios with expectations
  through the existing CLI/viewer, without new viewer modes.

## First unresolved source question

Which Chinook flight, docking and supply-state behaviors are required for a complete
gather → return → deposit cycle? Resolve this dependency audit before supply
implementation; keep the usable collection outcome as the task boundary.

## First reads

- `python3 tools/context.py`; PLAN milestone 5; D22 and construction decisions.
- [SOURCE_INDEX](SOURCE_INDEX.md), stock supply definitions and original supply
  AI/update modules; [CONSTRUCTION](CONSTRUCTION.md) for shared player accounting.

## Acceptance

- Finish focused acceptance cases before full checks: gather/return/deposit, finite
  supply depletion and income accounting, invalid targets, interruption/reissue,
  competing collectors and removal of collector/source/center where applicable.
- Use synthetic state/accounting tests and a stock-data income/depletion scenario;
  verify deterministic replay and headless CLI/viewer agreement.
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
- The unified viewer itself (D29): one world view per scenario, review/expectation HUD.
