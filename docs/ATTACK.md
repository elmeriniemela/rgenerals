# Attack states

The original non-turret aim/fire state sequence (`AIAttackAimAtTargetState`,
`AIAttackFireWeaponState`) runs inside AI_ATTACK_OBJECT in the object world
([OBJECTS](OBJECTS.md#message-and-frame-loop)); turreted vehicles add the turret AI
below. The schema-1 attack-state probe was removed (D33).

## Original path and implemented boundary

Projectile guns (the Crusader) share this lifecycle and fire through [PROJECTILE](PROJECTILE.md).

### Turreted vehicle lifecycle (source trace)

| Step | Zero Hour source path and ordering |
|---|---|
| Create | `AIUpdateInterface` constructs each `TurretAI` before choosing a locomotor; its default IDLE entry draws an idle-scan interval, even when scan angles are zero (`AIUpdate.cpp`, `TurretAI.cpp`). |
| Command | `TransportAIUpdate::privateAttackObject` forwards eligible passenger orders first, then calls the base attack command. The current unoccupied Humvee reaches the ordinary attack state. |
| Choose | `AIAttackState` chooses a weapon on entry and every update. `WeaponSet::chooseBestWeaponForTarget` walks slots backwards, prefers a ready usable weapon, and resolves ties toward PRIMARY. The default Humvee set has PRIMARY `HumveeGun` and SECONDARY air-only `HumveeMissileWeaponAirDummy`; its upgraded missile set is a separate condition. |
| Aim/fire | The body AIM state sets the turret target and stays in CONTINUE when the turret has a nonzero turn rate. `AIUpdateInterface::update` runs the body machine before `TurretAI::updateTurretAI`; turret AIM rotates relative to chassis and checks range, then its FIRE state uses `AIAttackFireWeaponState` (`AIStates.cpp`, `TurretAI.cpp`). |
| Exit | Body attack exit clears the current victim and turret targets. Turret AIM/FIRE then enter HOLD, wait `RecenterTime`, RECENTER at half rate and return to IDLE; death skips turret updates (`AIStates.cpp`, `TurretAI.cpp`, `AIUpdate.cpp`). |

The stock Humvee has one active ground weapon and a 0.10471976-radian/frame
turret turn rate. Its air-only dummy weapon must be rejected for ground victims;
upgraded missiles, passengers firing, pitch and fire-angle sweep need separate
support rather than being folded into the gun path.

The source path is `GameLogicDispatch.cpp::MSG_DO_ATTACK_OBJECT` →
`AIGroup::groupAttackObjectPrivate` → `AIUpdateInterface::privateAttackObject` →
`AIAttackState` → `AttackStateMachine` → aim/fire states. The command dispatcher
resolves the victim and selected group, releases temporary weapon locks, and
uses `CMD_FROM_PLAYER`. Group code handles membership/target ordering; private
attack sets the goal/source, enters attack state, then sets max shot count.
The object world now implements this command/group/outer-state subset; see
[OBJECTS](OBJECTS.md#message-and-frame-loop).

The implementation covers the child state transitions and selected callbacks:

| Original path | Implemented behavior | Scope |
|---|---|---|
| `StateMachine.cpp` | Initialization, update, entry/exit, ordinary and sleeping transitions, first matching condition, terminal codes and recursion guards | Owned non-reentrant callback bindings; goals/locks and callback-triggered state changes remain open |
| `AIStates.cpp::AttackStateMachine` | Aim success enters Fire; Fire success/failure enters Aim; Aim failure exits | Chase/approach and dynamic range/legality predicates excluded |
| `AIAttackAimAtTargetState` | Aiming flag, strict `abs(angle) < max(AimDelta, 0.035f)`, aim-prevention predicate | Non-contact, turn-in-place, no turret/container; turning itself excluded |
| `AIAttackFireWeaponState` | Firing flag, pre-attack wait, ready check, one-shot success, exit cleanup | Stock Ranger pre-attack delay zero; weapon-slot/target-transfer/continuation paths excluded |
| `AIAttackState::update` | Dead-victim early exit in fixture wrapper | Weapon choice, max-shot checks and remaining outer behavior excluded |

A transition calls the new state's `onEnter` immediately, but does not run its
`update` immediately. Thus a ready weapon can still miss its earliest ready frame
while the machine alternates aim/fire updates. The engine also preserves the
conditional-exit quirk: a condition returning EXIT_MACHINE_* returns a terminal
code without setting the machine to DONE or calling `onExit`. Ordinary terminal
success/failure does set DONE and exit. Seven source-derived tests cover these
semantics, including sleeping interruption/order and the 20-check recursion guard.

State IDs AIM=2/FIRE=3 follow `GameEngine/Include/GameLogic/AIStateMachine.h`.
Definitions are immutable; snapshots expose current state, sleep deadline and
initialization flag. The machine allocates during construction, not tick updates.
Callbacks cannot reenter their machine; the original pointer-change branches and
cross-machine global guard interaction are not claimed as supported yet.

## Verification

`tools/reference/state_machine.py` compiles entire original transition/update/
entry/initialization methods with synthetic callbacks. `tools/reference/attack.py`
combines those methods with original weapon methods and selected non-turret AI
branches; it explicitly stubs movement, geometry, mood/team and audiovisual paths.
Five cases compare every tick's state, aim/fire flags, shot indicator, ammo and
ready frame (`rsage-sim` `attack` test). Source hashes and compiler flags accompany
committed vectors. Run both generators with `--check`. This is source-derived
evidence; stock scenarios cover the integrated path.

## Approach and chase for ground movers

Ground movers (see [MOVEMENT](MOVEMENT.md)) use the full non-turret
AttackStateMachine graph: AIM/FIRE carry the original object conditions in order
(`outOfWeaponRangeObject` → CHASE, `wantToSquishTarget`, `cannotPossiblyAttackObject`),
CHASE is AIAttackPursueTargetState (it passes straight to APPROACH without a turret,
and its exit still calls `friend_endingMove`), and APPROACH is
AIAttackApproachTargetState with its own AIInternalMoveToState instance:
`requestAttackPath` toward the victim's center, `doPathfind`'s attack branch and
`computeAttackPath` with `findAttackPath`, MIN_RECOMPUTE_TIME/isSamePosition
repaths, stop-if-in-range only without an attack path, and the eighth-cell goal snap
on exit. Range is the original `isWithinAttackRange`; the out-of-range condition also
checks terrain firing line of sight. Movers' aim input is alive-only (range is a
condition, not a failed aim). `cannotPossiblyAttackObject` is false for the ported
living-enemy subset. Movers in the world aim with their bodies (see "Turning to
aim" below). When `findAttackPath` fails (for example a far
victim beyond its 2,500-cell limit), `doPathfind` falls back literally to
`adjustToPossibleDestination` near the victim (oracle-checked), ignores the victim as
an obstacle and, being a non-final goal, takes `computeQuickPath`'s straight
two-node path when the line is passable. Auto-acquired human Rangers fail the
original non-contact chase gate when targets leave range; guard/deploy/contact
exceptions and `findClosestPath` remain unsupported.

`scenarios/ranger-move-attack.json` exercises it on stock data; its expectations
assert the move/stop, approach, first shot, return fire and outcome.

## Turning to aim

`AIAttackAimAtTargetState::update` for a non-turret weapon (or a zero-rate turret):
`getRelativeAngle2D` to the victim against the weapon's `AcceptableAimDelta` (at least
0.035 rad); outside it the AIM state sets `setLocomotorGoalOrientation` (every ported
locomotor turns in place) and `onExit` clears the goal it set. `doLocomotor`'s ANGLE goal
runs `locoUpdate_moveTowardsAngle`: `rotateObjAroundLocoPivot` toward a point 1000
units along the angle at the turn rate, then `handleBehaviorZ`. Objects without a
locomotor in the world (structures, transport riders) keep the scenario's explicit
angle inputs. `scenarios/ranger-move-attack.json` shows a Ranger turning to face its target
before its first shot.

## Idle acquisition and return fire

`AIIdleState::update` now calls the human-controlled infantry subset of
`getNextMoodTarget(true, true)`: ForceIdleMSEC, MoodAttackCheckRate, one signed
half-rate RNG offset per idle entry, and preservation of the initial sleep offset
when mood sleep is shorter. Stock AutoAcquireEnemiesWhenIdle flags and vision
range times GuardOuterModifierHuman come from the catalog. Targets must be live,
enemy, visible infantry in the ported weapon subset and already within weapon
range; movement worlds also check terrain and structure LOS. Default priorities
use FASTER_GCO radius/COI order, strict boundary distance, first-encounter ties,
and the original first-successful-radius exit. Acquisition issues CMD_FROM_AI
before locomotor processing; it does not interrupt player move/attack commands.

Rangers return fire through this idle scan, without an immediate damage-triggered
attack order. ActiveBody::attemptDamage notifies DamageModuleInterface modules;
AIUpdateInterface has no such callback. Passive computer mood reads last damage,
and guard retaliation uses AIGuardRetaliate; both remain unsupported, along with
stealth/disguises, containers, repulsors/crates, fog, nondefault priorities,
structures as targets and broader targeting/AI moods. Scenario players remain
human and the scenario's enemy/neutral relationship provider remains explicit.
Acquisition needs an attached partition; LOS geometry is supplied by movement.

Evidence: source-derived partition radius tables for five configurations and
synthetic timing/RNG, strict-range/tie/radius and no-command return-fire tests.
Legacy probes remain frozen; object-world identity/state includes mood config and
its random-offset flag. This is source-derived/local integration, not stock
executable verification. Sandbox/replay acceptance uses the existing headless
CLI/viewer checks; visual review is recorded only in [UAT](UAT.md).

Full headless stock-profile acceptance passed:
`artifacts/verify-acquire-accepted/summary.json` (including session replay).
