# Projectiles and missiles

Shells (`DumbProjectileBehavior`: Bezier flight path, terrain-extreme walk) and
missiles (`MissileAIUpdate` with the THRUST locomotor) are created like objects and
launched from the barrel's numbered launch bone. Barrels advance after ShotsPerBarrel
shots; the launch bone comes from the slot's firing condition state, and condition
states keyed by weapon-set or damage conditions carry their own model, turret and
bones (`findBestInfo`). Damage uses the weapon's DeathType. Evidence: source-derived
ports with stock-data `combat::` tests (local); weapon detonations feed the client's
FX ([GAME](GAME.md#particles)).

## Collisions

Shells pair with whatever shares their partition cells; a shell hits its intended
victim and otherwise only what its ProjectileCollidesWith mask selects. A detonation
sets NO_COLLISIONS so a missile cannot detonate twice.

## Projectile streams

`ProjectileStreamUpdate` keeps a 20-entry ring of a weapon's projectiles (gaps when the
target changes) for the client's W3DProjectileStreamDraw.

## Neutron blasts

`NeutronBlastBehavior` kills infantry and passengers within BlastRadius and leaves
non-drone vehicles crewless and neutral (CLIFF_JUMPERs die).

## Guided missiles: Tomahawk

`TomahawkMissile` objects fly by MissileAIUpdate and THRUST; the moving-target lead
uses the target's yaw.

## Base defenses: Patriot battery

The Patriot acquires, fires four-missile clips, assists neighbors with a
LaserToTarget stream, goes dark on brown-out and cannot attack while under
construction (`isAbleToAttack`).

## Not ported

- The original reads the drawable's current state at each shot; rgenerals fixes the
  firing state's pose, and states keyed by other model conditions (MOVING, FIRING_*)
  are not matched.
- Temp weapons whose shells fly as DumbProjectileBehavior or MissileAIUpdate.
- Water surface heights for missiles; shell animation.
