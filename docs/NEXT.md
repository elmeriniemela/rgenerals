# Next task: USA dozer move orders (milestone 5 prerequisite)

Milestone 4's Rangers support click commands, acquisition, group moves and normal
slow-death removal ([OBJECTS](OBJECTS.md#infantry-death-lifecycle)).
[STATUS](STATUS.md) indexes capabilities; [PARITY](PARITY.md) owns coverage.

## Outcome

Select a stock USA construction dozer in a map scenario and move/stop it around
structure obstacles through the shared command path. This opens the construction
unit path needed by milestone 5's base-building sandbox.

## Active contract

- Port the original ground vehicle locomotor required by AmericaVehicleDozer and
  its AI subclass's movement path; preserve arithmetic, update order and draws.
- Reuse live pathfinder/physics/GameMessages. Keep unported construction/economy
  actions explicit; do not substitute infantry movement for vehicle behavior.
- Expose the dozer with its stock model through the unified scenario viewer;
  extend shared draw preparation only as needed for this outcome.
- Retain frozen probes; assertions describe behavior (D28).

## First reads

- `python3 tools/context.py`; PLAN milestone 5; D22, D24, D25, D28.
- [LOCOMOTOR](LOCOMOTOR.md), [MOVEMENT](MOVEMENT.md), [SOURCE_INDEX](SOURCE_INDEX.md).
- Stock AmericaVehicleDozer definitions; original Locomotor vehicle routines and
  DozerAIUpdate/AIUpdate movement callbacks, resolved before reading ranges.

## Acceptance

- Source-derived vehicle arithmetic evidence; synthetic movement/stop/obstacle
  tests; stock dozer scenario with review/expect entries and headless CLI/viewer
  agreement. User visual verification remains pending until reported.
- Iterate with affected crate checks; run the full installed-content check and
  the headless viewer sweep before committing (see [WORKFLOW](WORKFLOW.md)).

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
- The unified viewer itself (D29): one world view per scenario, review/expectation HUD.
