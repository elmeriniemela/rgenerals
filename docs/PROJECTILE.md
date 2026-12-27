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

## Temp weapon shells

A weapon fired by name (a DeathWeapon, OCL or upgrade weapon) with a shell that flies
as DumbProjectileBehavior or MissileAIUpdate launches it as the PRIMARY slot would,
from the source's launch bone or, without one, its own transform, at the scattered
target position (ShockWave's B-1 and HIMARS cluster submunitions; no stock temp
weapon has one).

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

- Client-only conditions (NIGHT, SNOW, CAPTURED, GARRISONED) are not held at the
  shot: the stock launchers' models in those states keep the default launch bones
  (`templates::tests::stock_night_and_snow_launchers_keep_their_launch_bones`). As
  in `validateCachedBones`, the launch pose is the state's first animation's first
  (or, with PRISTINE_BONE_POS_IN_FINAL_FRAME, last) frame.
