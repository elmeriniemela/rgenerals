# Guard

`MSG_DO_GUARD_POSITION` makes every selected unit guard the clicked point in `AI_GUARD`.
The unit returns to the point, scans for enemies within its inner guard range, attacks
what it finds, chases for a limited time, hits back at attackers and returns again.
Evidence is source-derived logic plus a stock-data scenario with replay; no stock
executable was used.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-guard.json --paused
```

A produced Crusader guards (600, 520): it shoots the Humvee 215 units away (inside the
270-unit inner circle, outside weapon range), drives back to its post and ignores a
second Humvee 445 units away. In the sandbox, Alt plus right click on the ground guards it.

## Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Command | `MSG_DO_GUARD_POSITION`, `AIGroup::groupGuardPosition`, `privateGuardPosition` | `Message::DoGuardPosition`, `Ai::guard_position` |
| State | `AIGuardState::onEnter/update/onExit`: build the machine, `initDefaultState`, then `setState(AI_GUARD_RETURN)` (the return state therefore enters twice) | `Bound::guard_enter/update/exit` |
| Machine | `AIGuardMachine` graph, `AIGuardInner/Outer/Return/Idle/PickUpCrate/AttackAggressorState` | `ai/guard.rs` |
| Scan | `lookForInnerTarget`: closest enemy by 2D center distance from the guard point | `World::guard_target` |
| Retaliation | `hasAttackedMeAndICanReturnFire`, `ActiveBody` last-damage bookkeeping | `World::attacker_to_return_fire`, `record_damage` |
| Attack | `AIAttackState` with `ExitConditions` (outside radius, give-up timer, no unit) | `Bound::attack_enter/update` with `guard::Exit` |
| Settings | AIData `GuardInnerModifierHuman` (1.8), `GuardOuterModifierHuman` (2.2), scan, return-scan and chase times | `ai::GuardData` |

Not ported: guarding an object or a trigger area, enter/hijack guards, team targets,
crates (the crate state ends at once), the machine lock, the `follow` variant of the
aggressor attack, map-edge clipping of the guard point, flying-only prefilters beyond the
AIRCRAFT kind.
