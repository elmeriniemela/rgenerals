# Next task: Frame loop and command path (IN PROGRESS, handoff)

PLAN "Gameplay-first sequence" step 3 (D22). Work is uncommitted in the tree.
It compiles (`cargo build --release` passed); tests were green before the last
AI_DEAD change and have not been rerun since.

## Outcome

Scenario commands enter as original GameMessages. `logicMessageDispatcher` →
selection/AIGroup → `AIUpdateInterface` → the main AIStateMachine, whose
AI_ATTACK_OBJECT state wraps the ported aim/fire machine. The viewer shows the
command list, each unit's AI state and the "not ported yet" boundaries reached.

## Done so far (uncommitted)

- `crates/rsage-sim/src/ai.rs` (new) has these states:
  - **AI_IDLE:** onEnter draws `GameLogicRandomValue(0, 60)` and resets the mood time; update sleeps `60 + offset`. Target acquisition (`getNextMoodTarget`) is a boundary.
  - **AI_MOVE_TO:** holds position (locomotor/pathfinder boundary).
  - **AI_ATTACK_OBJECT:** victim checks, then the child machine; a child failure records an "approach/chase not ported" boundary.
  - **AI_DEAD:** entered after the machine update when the AI is marked dead, then locked.
  - **Commands:** `privateAttackObject`/`privateMoveToPosition`/`privateIdle` clear the machine, set goals and state, and wake the AI. Dead or locked AIs, and player commands to a `ForbidPlayerCommands` AI, are refused.
- `state_machine.rs` has `clear()`. `attack.rs` has `begin()` and `step()`.
- `objects.rs` has been rewritten:
  - `Scenario.messages: Vec<MessageRecord>` (`create_selected_group`, `do_attack_object`, `do_move_to`, `do_stop`) replaces `commands`.
  - Per-player selections and the `next_group_id` counter.
  - Members are sorted near to far for attacks; an enemy-owned unit in the selection voids the command.
  - `ModuleData::AiUpdate` (forbid flag, locomotor sleep, ForceIdle frames) replaces `AttackUpdate`.
  - `ModuleSpec.created` holds onObjectCreated draws for stub AI subclasses.
  - Template `kind_of`/`can_stealth`. `MSG_DO_STOP` is refused at load if any unit has innate stealth (the groupIdle stealth branch is not ported).
  - Damage to targets without a probe projection uses coefficient 1.0.
  - On death: SlowDeath stubs mark the AI dead and deselect the unit, plus a boundary.
  - `boundaries()` is diagnostic only. Checksum is schema **v3**.
- `factory.rs`:
  - `AIUpdateInterface` is always the ported `AiUpdate`.
  - `locomotor_sleep` from the SET_NORMAL locomotor's Appearance: legs, wheels and treads give FOREVER; no locomotor gives NONE.
  - AIData `ForceIdleMSEC` is read.
- Hosts: `world.rs` has `core()` and `ai_views()` (schema label v3). The CLI report adds `messages`, `ai`, `tick_ai` (with `--trace`) and `boundaries`.
- Viewer (`presentation.rs`, `scene.rs`):
  - **Diagram view:** one card per unit (up to 4) with health, an AI state badge and a SELECTED tag; a COMMAND LIST panel (current tick in gold, NEXT message); a NOT PORTED YET panel.
  - **3D HUD:** footer sized for N units with an AI line; command list at top right.
- Scenarios:
  - `ranger-object-world.json` and `three-faction-objects.json` now use messages (select, then attack). Events are identical to before. Conditions differ from tick 342: the attacker returns to AI_IDLE after the kill (source behavior).
  - New `ranger-command-path.json`: attack, P2 returns fire at tick 60, move at 150 (holds), stop at 240, out-of-range attack at 270 (chase boundary), re-attack at 300. Unit 1 dies at 400; units then go idle or dead.

## Remaining work

1. `cargo fmt --all`, `cargo clippy --workspace --all-targets -D warnings`,
   `cargo test --workspace`. Fix any fallout from AI_DEAD. The sim tests in
   `crates/rsage-sim/tests/objects.rs` were migrated and extended; recheck
   `attacks_end_in_idle...` (the dead attacker is now AI_DEAD, labelled
   AI_OTHER in `ai_views`: add an "AI_DEAD" name in `world.rs`).
2. `tools/check_combat.py`:
   - Update for schema v3 and new checksums. Old v2 values were object world `6f2dd9a7` and three-faction `78046641`.
   - Change module_refs expectations if needed.
   - Add `ranger-command-path.json` checks (AI state sequence, boundaries).
3. `tools/check_viewer.py`: add `ranger-command-path` to the defaults (all Rangers,
   so the 3D modes work). Mixed-unit scenarios stay diagram-only.
4. `python3 tools/verify.py --full --profile artifacts/stock.json`.
5. Docs:
   - OBJECTS: command path, v3 migration and the tick-342 explanation.
   - ATTACK: outer machine.
   - PARITY row, SOURCE_INDEX row (`GameLogicDispatch.cpp`, `AIGroup.cpp`, `AIUpdate.cpp`, `AIStates.cpp`), short D25.
   - Then a new NEXT for step 4 (movement).

## First reads

- `crates/rsage-sim/src/{ai,objects}.rs`, `crates/rsage-scenario/src/factory.rs`,
  `crates/rsage-viewer/src/{presentation,scene}.rs`.
- Originals: `GameLogicDispatch.cpp` (`MSG_CREATE_SELECTED_GROUP`, `MSG_DO_*`),
  `AIGroup.cpp` (`groupAttackObjectPrivate`, `groupMoveToPosition`, `groupIdle`),
  `AIUpdate.cpp` (`update`, `aiDoCommand`, `private*`, `onObjectCreated`,
  `doLocomotor`), `AIStates.cpp` (`AIIdleState`, `AIAttackState`, `AIMoveToState`,
  `AIDeadState`), `SlowDeathBehavior::onDie`.

## Acceptance

- Synthetic tests cover message routing, selection rules, move/stop, idle after
  a kill, dead units ignoring orders and the creation draws.
- The seven legacy probe checksums are unchanged. CLI and viewer agree at every tick.
- Full verification passes. Docs are updated as listed above.

## Visual review

Agents must not launch demos. When headless checks pass, ask the user to run:

```bash
python3 tools/demo.py scenario --scenario scenarios/ranger-command-path.json --paused
python3 tools/demo.py combat --scenario scenarios/ranger-command-path.json --paused
```

The user should check the command list, each unit's AI badge (attack / move
"holding" / idle / dead) and the NOT PORTED YET notes. Terrain primary blends
from an earlier task also await review (`python3 tools/demo.py terrain`).
