# Attack, weapons and damage

The original attack state machines run inside AI_ATTACK_OBJECT
(`AIAttackAimAtTargetState`, `AIAttackFireWeaponState`, the turret AI and
`StateMachine.cpp`'s transitions) through the outer AI
([OBJECTS](OBJECTS.md#message-and-frame-loop)). A failed weapon choice ends the
attack; a selected weapon whose firing path is unported records a boundary. Projectile
weapons fire through [PROJECTILE](PROJECTILE.md). Evidence: synthetic sim tests,
source-derived ports and stock-data `combat::` and `abilities::` tests (local).

## Ground-position attacks

`MSG_DO_FORCE_ATTACK_GROUND` (`groupAttackPosition`) attacks a ground point, and force
fire attacks any object.

## Approach and chase for ground movers

Out-of-range attackers approach through `findAttackPath` and chase moving victims
([MOVEMENT](MOVEMENT.md)).

## Turning to aim

`AIAttackAimAtTargetState` turns the body or the turret (`getWhichTurretForCurWeapon`)
before firing.

## Idle acquisition and return fire

`AIIdleState` calls `getNextMoodTarget` on the mood timers; attacked units return fire.

## Weapons, armor and damage

Weapon cadence (delays, clips, reloads), armor coefficients, damage types, splash,
death types, ShockWave shoves and DAMAGE_KILLPILOT follow `Weapon` and `ActiveBody`.

### Damage estimates and special damage

`ActiveBody::estimateDamage` drives `chooseBestWeaponForTarget`, which skips weapons
that would do no damage (only DAMAGE_UNRESISTABLE may).

### Weapon locks

`WeaponSet::setWeaponLock` keeps a slot current through weapon choice.

### Damage-type integration

Armor defaults and overrides, negative coefficient clamping; missing armor records a
boundary.

## Weapon range geometry

`ATTACK_RANGE_IS_2D` and `RATIONALIZE_ATTACK_RANGE`: 2D boundary distance plus both
bounding radii.

## Targeting

`AI::findClosestEnemy` with its partition filters and attack priorities; human
automatic acquisition is limited to unfogged targets
([PARTITION](PARTITION.md#shroud-and-fog)).

### Point-defense lasers

`PointDefenseLaserUpdate` (the Avenger) shoots down projectiles and aircraft; the
target designator marks victims.

## Attack-move

`MSG_DO_ATTACKMOVETO` moves and engages along the way through the nested attack-move
machines.

## Guard

`MSG_DO_GUARD_POSITION` guards a point, engaging within guard range and returning.

### Trigger-area guards

TEAM_GUARD_AREA guards a script trigger area (`groupGuardArea`).

## Stealth

`StealthUpdate` stealths after StealthDelay unless StealthForbiddenConditions hold;
detectors reveal; disguises (Bomb Truck) take an enemy look.

## Minefields

`GenerateMinefieldBehavior` and `MinefieldBehavior`: mines detonate on contact,
regenerate and are not attackable from AI commands.

### Mine clearing

WEAPONSET_MINE_CLEARING_DETAIL lets dozers and Workers disarm mines.

## Firestorms

HistoricBonus weapons start firestorms when enough hits land together.

## Special abilities

`SpecialAbilityUpdate` runs capture, building and vehicle hacks, cash theft, TNT,
timed and remote charges, booby traps, laser-guided missiles and the Helix napalm bomb,
checked by `canDoSpecialPowerAtObject`.

### Sabotage

The Saboteur's `Sabotage*CrateCollide` modules act on contact.

### Hijacking and car bombs

The Hijacker takes vehicles; the Terrorist turns a vehicle into a car bomb.

### Angry Mob

The mob nexus spawns members that move with it (`MobMemberSlavedUpdate`).

### Weapon cooldown OCLs

`FireOCLAfterWeaponCooldownUpdate` creates its OCL after sustained fire.

### Battle Bus

`UndeadBody` gives the Battle Bus its second life after the throw.

### Demo traps

`DemoTrapUpdate` detonates by proximity or manual mode.

## Deploying units

`DeployStyleAIUpdate` (Nuke Cannon, Sentry Drone) packs and unpacks before attacking.

## Weapon coverage

Every template keeps all its WeaponSets and ArmorSets in INI order; selecting a set
outside the ported subset records a `weapon set:` boundary.

## Not ported

- Flying-only acquisition prefilters beyond the AIRCRAFT kind.
- Footprint-filling minefields (a boundary; no stock generator fills its footprint),
  mines on bridge layers and the original's own water test.
- The academy's mines-cleared count (the original reads the wrong player).
- A plain SlowDeathBehavior picked by an UndeadBody's first death is a boundary.
