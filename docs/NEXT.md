# Next task: construction continuation and cancellation (milestone 5)

The first USA dozer → power plant path is implemented, with stock-data scenario
expectations and a completed-structure preview ([CONSTRUCTION](CONSTRUCTION.md)).
[STATUS](STATUS.md) indexes capabilities; [PARITY](PARITY.md) owns coverage.

## Outcome

Interrupt a build, resume the unfinished structure with a valid USA dozer, or cancel
it through the original command path and recover the original refund. Keep the
shared world, occupancy, ownership and power lifecycle consistent after removal.

## Active contract

- Port MSG_RESUME_CONSTRUCTION and MSG_DOZER_CANCEL_CONSTRUCT together with their
  action predicates, sole-builder/task ownership, refund and destruction callbacks.
- Preserve original update order, arithmetic and random draws; keep unsupported
  death/module effects explicit. Retain the completed power-plant scenario.
- Expose continuation/cancellation in a scenario with expectations through the
  existing CLI/viewer; no new viewer modes or diagnostic prerequisites.

## First reads

- `python3 tools/context.py`; PLAN milestone 5; D22, D24, D25, D28.
- [CONSTRUCTION](CONSTRUCTION.md), [OBJECTS](OBJECTS.md), [SOURCE_INDEX](SOURCE_INDEX.md):
  dispatch, ActionManager::canResumeConstructionOf, DozerAIUpdate task cancellation,
  Money refund and Object/GameLogic death/destruction paths.

## Acceptance

- Synthetic command/lifecycle tests and stock-data interrupted/resumed/cancelled
  builds, accounting/occupancy cleanup and headless CLI/viewer agreement.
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
- `scenarios/dozer-build-power.json`: docking, progress/cash/power, completed plant and departure.
- `scenarios/dozer-move-map.json`: reverse, obstacle detour, stop/resume and static stock model.
- The unified viewer itself (D29): one world view per scenario, review/expectation HUD.
