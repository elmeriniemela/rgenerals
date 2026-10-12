# Next task: USA construction commands (milestone 5)

The USA dozer moves/stops through the shared command path with its stock model
([MOVEMENT](MOVEMENT.md#usa-dozer-orders)). [STATUS](STATUS.md) indexes capabilities;
[PARITY](PARITY.md) owns coverage.

## Outcome

Order the dozer to construct a stock USA power plant in a map scenario, travel to
the site, complete construction and expose the resulting structure in the shared
world. This is the first usable construction path toward milestone 5's base sandbox.

## Active contract

- Trace and port original build GameMessage, placement, DozerAIUpdate task states,
  construction lifecycle and required player money/ownership accounting together.
- Preserve timing, arithmetic, random draws and unsupported boundaries. Avoid
  replacing source placement/economy rules with scripted object spawns.
- Reuse shared routing/physics and expose the complete outcome through a scenario
  with review/expect entries; add presentation only as required to show it.
- Retain frozen probes and assert behavior (D28).

## First reads

- `python3 tools/context.py`; PLAN milestone 5; D22, D24, D25, D28.
- [MOVEMENT](MOVEMENT.md#usa-dozer-orders), [OBJECTS](OBJECTS.md),
  [SOURCE_INDEX](SOURCE_INDEX.md); resolve build/placement/construction symbols
  before reading original ranges and stock AmericaPowerPlant/Dozer definitions.

## Acceptance

- Source-derived arithmetic where necessary; synthetic build/placement/money tests,
  stock build scenario with expectations and headless CLI/viewer agreement.
- Full installed-content check and headless viewer sweep before committing
  ([WORKFLOW](WORKFLOW.md)); user visual verification remains pending until reported.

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
- `scenarios/dozer-move-map.json`: reverse, obstacle detour, stop/resume and static stock model.
- The unified viewer itself (D29): one world view per scenario, review/expectation HUD.
