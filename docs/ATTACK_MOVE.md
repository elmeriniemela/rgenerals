# Attack-move

`MSG_DO_ATTACKMOVETO` sends every selected unit that can attack to the clicked point in
`AI_ATTACK_MOVE_TO`; units that cannot attack plainly move. While marching, a unit
scans for targets with its mood (`AIUpdateInterface::getNextMoodTarget`), stops to kill
what it finds in a nested `AIAttackMoveStateMachine`, then resumes toward the goal.
Evidence is source-derived logic plus a stock-data scenario with replay; no stock
executable was used.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-attack-move.json --paused
```

A produced Crusader attack-moves past two enemy Humvees and a power plant: it stops
twice to destroy the Humvees (the HUD stays in `AI ATTACK MOVE TO`), keeps going,
idles at the destination and never shoots the structure. In the sandbox, Ctrl plus
right click on the ground issues the command.

## Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Command | `GameLogicDispatch.cpp` `MSG_DO_ATTACKMOVETO`, `AIGroup::groupAttackMoveToPosition`, `privateAttackMoveToPosition` | `Message::DoAttackMoveTo`, `Ai::attack_move_to_position` |
| State | `AIAttackMoveToState::onEnter/update/onExit` over `AIMoveToState` (forced repath, retry rule: 5 retries, 8 cells, 3 s sleep) | `Bound::update_attack_move`, `AI_ATTACK_MOVE_TO` |
| Nested machine | `AIAttackMoveStateMachine`: idle that does not scan, `AI_ATTACK_OBJECT` | `AttackMove.machine`, `Bound::nested_run` |
| Targeting | `getNextMoodTarget(calledByAI, calledDuringIdle)` | `Bound::next_mood_target` (shared with idle acquisition) |

Construction: the three nested attack-move machines of an `AIStateMachine` each draw their idle
offset when the object is created ([OBJECTS](OBJECTS.md)). Leaving the state re-enters the
nested idle (one more draw).

`AIMoveToState::update` converts an alert or aggressive AI unit's plain move into this
state (`MM_Action_Move`, `MAA_Action_To_AttackMove`; not for angry-mob infantry).

Not ported: crate pick-up, jets, other mood-matrix action adjustments, team targets, passive
mood, stealth, containers, waypoint attack-follow, shot limits, map-edge clipping of the
goal.
