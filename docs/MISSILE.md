# Guided missiles: Tomahawk

The stock USA Tomahawk launcher's `TomahawkMissileWeapon` launches `TomahawkMissile`
objects driven by `MissileAIUpdate` and the THRUST locomotor. Evidence is
source-derived (ported routines, extracted collision vectors) plus a stock-data
scenario; no stock executable has been used as an oracle.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/tomahawk-structure-attack.json --paused
```

A produced Tomahawk launcher destroys an enemy power plant with six missiles from about
400 units away. Missiles are drawn as the static `AVTomahawk_M` model (yaw only); read
the HUD altitude, health and shot expectations.

Infantry launch them too: `scenarios/missile-defender-squad.json` has three Missile
Defenders track a Humvee and scatter shots at Rangers. A scattered (non-tracking) shot
that locks re-enters AI_MOVE_TO as `AIStateMachine::setTemporaryState` (the same state,
20-second limit, the main state updating in the frame it ends).

## Lifecycle

| Step | Source | Rust |
|---|---|---|
| Aim | `TurretAIAimTurretState::update` pitch branch, `friend_turnTowardsPitch`; recenter/idle-scan pitch | `turret.rs` (`Pitch`, FirePitch only) |
| Pre-attack | `AIAttackFireWeaponState::onEnter/update/onExit`, `Weapon::preFireWeapon`, `getPreAttackDelay` (PER_SHOT, PER_CLIP), `getStatus` | `turret::Fire`, `World::weapon_call` |
| Launch | `fireWeaponTemplate` projectile branch, `positionProjectileForLaunch` (pitched launch transform, velocity transfer) | `launch_projectile` |
| Fire | `projectileFireAtObjectOrPosition`: z factor, initial motive force, `buildTransformMatrix`, `aiMoveToObject`/`aiMoveToPosition` | `missile_fire`, `missile_move_to` |
| States | `update`: no-turn distance, PRELAUNCH, LAUNCH, IGNITION, ATTACK(_NOTURN) lock/dive, KILL (BRAKING cheat), KILL_SELF, DEAD | `update_missile` and helpers |
| Move | `AIMoveToState` projectile goal (half height, climb, lead), `AIInternalMoveToState` per-frame quick repath, `getLocomotorDistanceToGoal` (3D), idle entry draw | `missile_update_move`, `missile::quick_path` |
| Locomotor | `doLocomotor`, `locoUpdate_moveTowardsPosition` (projectile braking cheat), `moveTowardsPositionThrust`, `calcDirectionToApplyThrust`, `tryToRotateVector3D`, `locoUpdate_maintainCurrentPosition` | `locomotor.rs` `step_thrust`/`maintain_thrust`, `thrust.rs` |
| Collide | `projectileHandleCollision` (armed, ground rule, `shouldProjectileCollideWith`), `collideTest_*` non-sphere pairs | `missile_collide`, `projectile::collides` |
| Detonate | `detonate`, `handleProjectileDetonation`, `dealDamageInternal` with SELF and NOT_SIMILAR | `missile_detonate`, `blast_damage` |

The missile is created like a shell (next object ID, partition, physics) and its AI
state machine draws its idle offsets on creation; the THRUST locomotor's three
constructor draws follow (the original draws them first; the values are unused by
THRUST, so the generator state matches). Damage uses the weapon's `DeathType`, which
die modules now receive (`InstantDeathBehavior` is ported: FX/OCL/weapon choice draws,
OCL creation, destroy). The Tomahawk's own blast skips the missile (NOT_SIMILAR).

## Not ported

Countermeasure diversion, jamming scatter, garrison hit kills (noted when reached),
bridge layers, water surface
heights, `MissileCallsOnDie`, PER_ATTACK
pre-attack, ignition/exhaust/detonation FX, missile pitch and turret drawing. The
thrust and missile arithmetic follows the source but is not yet bit-checked against an
extracted oracle; the moving-target lead uses the target's yaw (ground units).
