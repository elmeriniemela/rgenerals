# Next task: Frame loop and command path

## Why this task

Every stock object can now be created with its full module list
([OBJECTS](OBJECTS.md)). Scenarios still drive the attack subset through
fixture `engage`/`stop` orders that call the attack state machine directly.
This is PLAN "Gameplay-first sequence" step 3 (D22). Commands must enter the
simulation the way player and AI input does, so movement (step 4) can plug into
the same path.

## Outcome

`World::step` follows `GameLogic::update`'s order for the ported parts, including
command list processing, the sleepy-update loop and frame increments. Scenario
commands become original `GameMessage`s (`MSG_DO_ATTACK_OBJECT`, `MSG_DO_MOVETO`,
`MSG_DO_STOP`). `logicMessageDispatcher` routes them through `AIGroup`
to `AIUpdateInterface::aiDoCommand`, which sets the original AI state machine
state.

## Required behavior

1. Port `GameLogic::update`'s per-frame sequence for what exists: command list,
   sleepy updates, frame counter, random-seed and CRC points. Report omitted
   subsystems (scripts, partition, players, radar and so on) explicitly.
2. Port `logicMessageDispatcher` cases for attack, move and stop: argument
   decoding, selection/`AIGroup` construction and `groupAttackObjectPrivate`,
   `groupMoveToPosition` and `groupIdle`.
3. Port `aiDoCommand`, `privateAttackObject`, `privateMoveToPosition` and
   `privateIdle` into the `AIUpdateInterface` state machine. Attack reuses the
   ported aim/fire states. Move enters the original move state and stops at an
   explicit "locomotor/pathfinder not ported" boundary, with no position change.
4. Keep `aim_inputs` only as an explicit provider until locomotor/turret facing
   is ported.
5. Commands are recorded as messages. The command checksum and trace use them.
   The legacy fixture `engage`/`stop` orders stay valid for frozen probes.

## Exclusions

No locomotion, pathfinding, physics, terrain queries, formations, guard/hunt,
scripts or player/team systems beyond the minimum ownership checks.

## First reads

- `GameEngine/Source/GameLogic/System/GameLogic.cpp` `update`, `processCommandList`.
- `GameEngine/Source/GameLogic/System/GameLogicDispatch.cpp`
  `logicMessageDispatcher` (`MSG_DO_ATTACK_OBJECT`, `MSG_DO_MOVETO`, `MSG_DO_STOP`).
- `GameEngine/Source/GameLogic/AI/AIGroup.cpp` `groupAttackObjectPrivate`,
  `groupMoveToPosition`, `groupIdle`.
- `GameEngine/Source/GameLogic/Object/Update/AIUpdate.cpp` `update`, `aiDoCommand`,
  `privateAttackObject`, `privateMoveToPosition`; `AIStates.cpp` state ids.
- `crates/rsage-sim/src/{objects,attack,state_machine}.rs`; [ATTACK](ATTACK.md).

## Acceptance

- Synthetic tests show message decoding, group creation, command-to-state
  transitions and the move boundary.
- The object-world scenarios use original messages. Outcomes either stay
  identical to the fixture orders, or any difference is explained by ported
  source and recorded as a checksum migration.
- The seven legacy probe checksums are unchanged. CLI and viewer agree at every tick.
- `python3 tools/verify.py --full --profile artifacts/stock.json` passes.
- Update NEXT and PARITY; ATTACK/OBJECTS only for new boundaries.

## Visual review

This task changes no visuals. Primary blend overlays still await user review.
Agents must not launch demos:

```bash
python3 tools/demo.py terrain
python3 tools/demo.py combat --scenario scenarios/ranger-object-world.json --paused
```

Unflipped terrain cells still use the earlier diagonal, so some blend edges are
knowingly off. That work is parked under D22.

## Follow-up

Then gameplay terrain queries, `PartitionManager`, `Locomotor`/`PhysicsBehavior`
and `Pathfinder`, ending with a two-unit move-and-attack scenario.
