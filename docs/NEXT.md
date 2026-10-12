# Next task: USA supply collection (milestone 5)

Construction creation, resume/cancel/refund and replacement are implemented
([CONSTRUCTION](CONSTRUCTION.md)). [STATUS](STATUS.md) indexes capabilities;
[PARITY](PARITY.md) owns coverage.

## Outcome

Connect stock USA supply gathering to the shared player economy: a supply center
and Chinook collect finite supplies and deposit income through original commands.

## Active contract

- Trace SupplyCenter/SupplyWarehouse/SupplyTruckAIUpdate and USA Chinook behavior;
  port a complete bounded gather/return/deposit path with necessary prerequisites.
- Preserve original update order, arithmetic and random draws. State unsupported
  flight, docking or economy callbacks explicitly; use stock USA behavior.
- Expose income and depleted supply outcomes in recorded scenarios with expectations
  through the existing CLI/viewer, without new viewer modes.

## First reads

- `python3 tools/context.py`; PLAN milestone 5; D22 and construction decisions.
- [SOURCE_INDEX](SOURCE_INDEX.md), stock supply definitions and original supply
  AI/update modules; [CONSTRUCTION](CONSTRUCTION.md) for shared player accounting.

## Acceptance

- Synthetic state/accounting tests, stock-data supply income/depletion scenario,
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
- The unified viewer itself (D29): one world view per scenario, review/expectation HUD.
