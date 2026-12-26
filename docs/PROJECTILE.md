# Projectiles and missiles

Shells (`DumbProjectileBehavior`: Bezier flight path, terrain-extreme walk) and
missiles (`MissileAIUpdate` with the THRUST locomotor) are created like objects and
launched from the barrel's numbered launch bone. Barrels advance after ShotsPerBarrel
shots. Each shot launches from the condition state `findBestInfo` picks for the
weapon set, damage, ATTACKING and MOVING conditions plus the slot's USING_WEAPON and
FIRING flags: that state's model, turret and bones, posed at its first animation's
start frame. Damage uses the weapon's DeathType. Evidence: source-derived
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

- The launch pose is the state's first animation frame, not the animation's current
  frame; client-only conditions (NIGHT, SNOW, GARRISONED) are not held at the shot.
- Temp weapons whose shells fly as DumbProjectileBehavior or MissileAIUpdate (no stock
  death, collide, update or OCL weapon has one; the Spectre's howitzer fires its own
  way).
