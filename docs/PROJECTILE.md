# Projectile weapons: Crusader gun

The stock USA Crusader's `CrusaderTankGun` fires a `GenericTankShell` through the
ported turret, attack and production paths. Evidence is source-derived plus stock-data
gameplay tests; no stock executable has been used as an oracle.
`combat::crusader_duel` pits a produced Crusader against an enemy Crusader that
shoots back; `combat::crusader_victory` has it shell the enemy's power plant. Shells
are drawn as the static `AVTankShel` model (yaw only).

## Original path and implemented subset

`Weapon::privateFireWeapon` advances each weapon slot's barrel after
`ShotsPerBarrel` shots and wraps at its default draw state's barrel count.
`ModelConditionInfo::validateWeaponBarrelInfo` supplies that count from consecutive
numbered fire FX, recoil, muzzle-flash or launch bones, falling back to an
unnumbered bone. Shot records carry the fired barrel for client effects, and a
projectile launches from its barrel's numbered launch bone (`getProjectileLaunchOffset`;
a barrel without one launches from the model origin, one past the count from the
first), so the Overlord's shells alternate barrels
(`combat::overlord_alternates_its_barrels`). The launch bone comes from the slot's
firing state: the state of FIRING_A/B/C, else of USING_WEAPON_A/B/C (a ConditionState
naming it, or the state an AliasConditionState with it follows), posed at its first
animation's start frame (START_FRAME_LAST: its last), as `validateCachedBones` poses
pristine bones. A firing state with its own model launches from that model's one bone,
as the Scud Storm's raised missiles do (`abilities::gla_scud_storm`). Infantry aim
from their weapon pose, so a Chemical rebel's toxin stream leaves its muzzle toward
its target (`combat::chem_rebel_sprays_toxin_at_its_target`). The original reads the
drawable's current state at each shot; rgenerals fixes the firing state's pose. A
condition state keyed only by weapon set conditions (WEAPONSET_* and RIDER*, set with
the weapon set flags) or the body damage (DAMAGED, REALLYDAMAGED) carries its own
model, turret, launch bones and barrel count; like `parseConditionState` it starts as
a copy of DefaultConditionState when there is one. Each shot picks among them as
`findBestInfo` does (the most held conditions, then the fewest unheld ones): a twice
crate-upgraded Marauder alternates its twin BarrelUp02MS barrels
(`combat::upgraded_marauder_fires_from_its_twin_barrels`), and a really damaged
Crusader fires from AVLeopard_D's lower TurretMS01
(`combat::really_damaged_crusader_fires_from_its_damaged_model`). States keyed by
other model conditions (MOVING, FIRING_*, ...) are not matched.

| Step | Source | Rust |
|---|---|---|
| Fire | `Weapon::privateFireWeapon`, `WeaponTemplate::fireWeaponTemplate` (projectile branch) | `objects/projectile.rs::launch_projectile`, shared shot bookkeeping in `World::fire` |
| Scatter | `m_scatterRadius`, `ScatterRadiusVsInfantry` (two logic draws: radius, angle) | same order; structure victims aim at their center |
| Create | `ThingFactory::newObject`, `setProducer`, partition registration at the origin | `new_object` + `register_spawned`, then moved to the launch bone |
| Launch position | `Weapon::calcProjectileLaunchPosition`, `W3DModelDraw::getProjectileLaunchOffset`, `validateWeaponBarrelInfo` | `projectile::launch_transform`, pristine `TurretMS01` bone and turret position from the W3D hierarchy |
| Flight | `DumbProjectileBehavior::{projectileFireAtObjectOrPosition,calcFlightPath,update}`, `BezierSegment`, `BezFwdIterator`; a `ScaleWeaponSpeed` weapon launches at `MinWeaponSpeed` plus the share of its range band (`MinimumAttackRange` to `AttackRange`, 2D from the shell to the aim point) of the step up to `WeaponSpeed` (`combat::inferno_cannon_lobs_a_short_shot_slowly`). OrientToFlightPath turns the shell along each step (`buildTransformMatrix`: yaw and pitch, `combat::inferno_shell_pitches_along_its_arc`); TumbleRandomly instead gives its physics random pitch, yaw and roll rates up to 1/PI a frame at launch, and the shell spins (`combat::angry_mob_rocks_tumble_in_flight`) | `projectile::Flight`, `Weapon::launch_speed`, `bezier::Segment` |
| Terrain clearance | `PartitionManager::estimateTerrainExtremesAlongLine`, `calcHeights` | `Partition::cache_terrain`, `terrain_extremes_along_line` |
| Ground contact | `PhysicsBehavior::update` → `onCollide(NULL)` → `projectileHandleCollision` → `detonate` | `World::update_physics` landing → `projectile_collide(None)` |
| Bridge decks | the end of `DumbProjectileBehavior::update`: `getHighestLayerForDestination` each step; dropping from a bridge layer to the ground while over that bridge detonates 2 above the deck (`particles::tests::stock_inferno_shell_detonates_on_the_bridge_deck_above_its_target`) | `projectile_bridge_layer` |
| Object contact | `PartitionManager::update` → `processContactList`, `PartitionData::collidesWith` (z-test, `collideTest_*` pairs), `Object::onCollide`, `shouldProjectileCollideWith` (never the launcher or its container; FLAME and PARTICLE_BEAM shots pass already-burned objects) | `Partition::update` contact list → `World::process_contacts`, `projectile::{collides,should_collide}` |
| Damage | `WeaponStore::handleProjectileDetonation`, `dealDamageInternal` radius loop, `distCalcProc_BoundaryAndBoundary_3D`, `getClosestObjects` iterator order; `computeBonus` ORs the shell's own weapon bonus conditions (a projectile's WeaponBonusUpgrade such as AP Rockets, `combat::ap_rockets_strengthen_tunnel_defender_missiles`) into the launcher's flags taken at launch | `radius_damage`, `Partition::in_range` (last encountered first) |
| Pitch limit | `Weapon::isWithinTargetPitch`, `GeometryInfo::calcPitches` | `projectile::within_target_pitch`, used by weapon choice |
| Turret/gun | `Turret` and `AltTurret` blocks, `AIUpdateInterface` turret loop | the turret AI of each block's TurretAIData (`factory::turrets`), whatever the weapon sets ([ATTACK](ATTACK.md#weapons-armor-and-damage)); stock Overlord (`W3DOverlordTankDraw`) and Scorpion use one. `ShotsPerBarrel` must be 1; `DetonateCallsKill` shells die DETONATED instead of being destroyed |

An idle turret checks `getNextMoodTarget(true, true)` independently of the body's
movement state (`TurretAI::friend_checkForIdleMoodTarget`). Its opportunity target
uses normal weapon choice and is dropped when out of range, no longer attackable,
or on a different team; it does not
replace the body's order. This lets the [Hellfire drone](UPGRADES.md#drones) fire
while following its master. Evidence: `base::hellfire_drone_attacks_with_its_master`.

The shell is a real object: it takes the next object ID, its `DumbProjectileBehavior`
and `PhysicsBehavior` run in the sleepy-update heap, gravity acts on it each frame and
the launcher's velocity is added at launch. A shell without a flight path (never
launched) kills itself on its first update like the original `detonate()` without a
weapon. Radius damage skips the shell and its launcher, applies `RadiusDamageAffects`
by player relationship and damages only living objects with a body.

## Evidence

`BezierSegment`/`BezFwdIterator`, the `Matrix3D` launch arithmetic, `GeometryInfo`
bounds and pitches, the 3D distance callback, the terrain-extreme cell walk and
`DumbProjectileBehavior`'s `calcFlightPath`/`update` are ported by reading the source;
`combat::crusader_duel` plays them with stock data. D3DX8 `Vec4Transform` and `Vec4Dot`
follow their documented expressions.

## Collisions

Shells are dirty every frame, so the partition's end-of-frame contact list pairs them
with whatever shares their cells. Only pairs that involve a shell are processed (other
pairs would run physics responses, an open partition boundary): `collidesWith`
(every Sphere/Cylinder/Box pair), the NO_COLLISIONS
status, `Object::onCollide` in contact order and the original re-dirtying of mobile
survivors. A shell collides with its intended victim always and otherwise only with
objects its `ProjectileCollidesWith` mask selects (stock tank guns: enemy structures and
walls; not the launcher, units or its own structures). A destroyed shell no longer
reaches the second object's `onCollide`. A detonation sets NO_COLLISIONS, which also
stops the ground contact (`onCollide(NULL)`) of a missile still falling out its
KillSelfDelay from detonating it a second time.

A shell or missile with `GarrisonHitKillCount` that collides with an occupied garrison
(not `ImmuneToClearBuildingAttacks`) kills up to that many living riders of
`GarrisonHitKillRequiredKindOf` (none of the forbidden kinds), scores each kill for the
launcher and is destroyed without detonating; with no rider killed it explodes as usual.
The Ranger flash-bang (10 kills) clears a building in one hit:
`combat::flash_bang_clears_a_garrison`.

## Projectile streams

`objects/stream.rs` ports `Weapon::newProjectileFired` and `ProjectileStreamUpdate`. A
weapon with ProjectileStreamName creates the stream object after its first projectile,
or again once the old one is gone, one per weapon slot. Each shot moves the stream to
the shooter and adds the projectile to a 20-entry ring, leaving a gap when the target
changes. Every frame the stream drops dead projectiles from the front. With none left
and its owner gone, it deletes itself. Evidence
`combat::dragon_tank_flames_feed_its_projectile_stream`. `stream_points` ports
`getAllPoints` for the game client's [W3DProjectileStreamDraw](GAME.md#particles). Each
missing projectile or gap is a zero point. Near a vehicle owner, each point rises to
its roof.

## Neutron blasts

`objects/neutron.rs` ports `NeutronBlastBehavior`, the die module of the Nuke Cannon's
neutron shell and of the neutron mine's blast object. When it dies, everything alive
within BlastRadius (2D) is hit. Aircraft and airborne targets are skipped unless
AffectAirborne, and allies unless AffectAllies. Infantry dies, every container's
passengers die, and a vehicle that is not a drone loses its crew: a CLIFF_JUMPER dies,
any other becomes DISABLED_UNMANNED, idles, is deselected and joins the neutral
player. A fired weapon's shell without a projectile update (`fireWeaponTemplate`
without a ProjectileUpdateInterface), such as the neutron mine's NeutronBlastObject,
is put at the target position, where its HeightDieUpdate kills it at once. Temp
weapons whose shells fly as DumbProjectileBehavior or MissileAIUpdate remain a
boundary. Evidence `combat::neutron_shell_kills_crews_and_leaves_tanks_neutral` and
`combat::neutron_mine_kills_a_ranger_walking_over_it`. The crewless vehicle loses its
terrain decal (a horde ring) until a crew takes it over
(`combat::neutron_blast_clears_the_crewless_vehicles_decal`).

## Not ported

Shell animation is not presented. Main turret drawing is described in
[MODELS](MODELS.md#original-raw-idle-animation-subset).

## Guided missiles: Tomahawk

The stock USA Tomahawk launcher's `TomahawkMissileWeapon` launches `TomahawkMissile`
objects driven by `MissileAIUpdate` and the THRUST locomotor. Evidence is
source-derived plus
`combat::tomahawk_structure_attack`; no stock executable has been used as an oracle. In
it a produced Tomahawk launcher destroys an enemy power plant with six missiles from
about 400 units away. Missiles are drawn as the static `AVTomahawk_M` model (yaw only).

Infantry launch them too: `combat::missile_defender_squad` has three Missile
Defenders track a Humvee and scatter shots at Rangers. A scattered (non-tracking) shot
that locks re-enters AI_MOVE_TO as `AIStateMachine::setTemporaryState` (the same state,
20-second limit, the main state updating in the frame it ends).

A spent missile without a detonation weapon can keep flying at `MinSpeed` after
`MissileAIUpdate::doKillSelf`. Physics retains finite off-map positions and samples
the terrain edge; it destroys invalid transforms as `PhysicsBehavior::update` does.

### Lifecycle

| Step | Source | Rust |
|---|---|---|
| Aim | `TurretAIAimTurretState::update` pitch branch, `friend_turnTowardsPitch`; recenter/idle-scan pitch | `turret.rs` (`Pitch`, FirePitch only) |
| Pre-attack | `AIAttackFireWeaponState::onEnter/update/onExit`, `Weapon::preFireWeapon`, `getPreAttackDelay` (PER_SHOT, PER_CLIP, PER_ATTACK: no delay while the AI keeps its goal object as the last-fired victim), `getStatus` | `turret::Fire`, `World::weapon_call` |
| Launch | `fireWeaponTemplate` projectile branch, `positionProjectileForLaunch` (pitched launch transform, velocity transfer) | `launch_projectile` |
| Fire | `projectileFireAtObjectOrPosition`: z factor, initial motive force, `buildTransformMatrix`, `aiMoveToObject`/`aiMoveToPosition` | `missile_fire`, `missile_move_to` |
| States | `update`: no-turn distance, PRELAUNCH, LAUNCH, IGNITION, ATTACK(_NOTURN) lock/dive, KILL (BRAKING cheat), KILL_SELF, DEAD | `update_missile` and helpers |
| Move | `AIMoveToState` projectile goal (half height, climb, lead), `AIInternalMoveToState` per-frame quick repath, `getLocomotorDistanceToGoal` (3D), idle entry draw | `missile_update_move`, `missile::quick_path` |
| Locomotor | `doLocomotor`, `locoUpdate_moveTowardsPosition` (projectile braking cheat), `moveTowardsPositionThrust`, `calcDirectionToApplyThrust`, `tryToRotateVector3D`, `locoUpdate_maintainCurrentPosition` | `locomotor.rs` `step_thrust`/`maintain_thrust`, `thrust.rs` |
| Collide | `projectileHandleCollision` (armed, ground rule, `shouldProjectileCollideWith`), `collideTest_*` non-sphere pairs | `missile_collide`, `projectile::collides` |
| Detonate | `detonate`, `handleProjectileDetonation`, `dealDamageInternal` with SELF and NOT_SIMILAR; `MissileCallsOnDie` then kills the missile (UNRESISTABLE, DETONATED) so its die modules run (`combat::emp_patriot_missiles_die_when_they_detonate`) | `missile_detonate`, `blast_damage` |

The missile is created like a shell (next object ID, partition, physics) and its AI
state machine draws its idle offsets on creation; the THRUST locomotor's three
constructor draws follow (the original draws them first; the values are unused by
THRUST, so the generator state matches). Damage uses the weapon's `DeathType`, which
die modules receive (`InstantDeathBehavior` is ported: FX/OCL/weapon choice draws,
OCL creation, destroy). The Tomahawk's own blast skips the missile (NOT_SIMILAR).

The read-only object transform exposes the thrust heading using the yaw/pitch
basis from `Locomotor::tryToOrient3D` / `Matrix3D::buildTransformMatrix`. The game client
keeps that basis through the game-to-view coordinate conversion, so a climbing or
diving missile pitches with its flight rather than drawing level. Synthetic basis
checks and local model preparation exercise this presentation path.

Countermeasure diversion is in [AIRCRAFT](AIRCRAFT.md#countermeasures).

Each update ends by giving the missile the highest layer at or below it
(`getHighestLayerForDestination`). An armed missile that drops from a bridge layer to
the ground while still over that bridge has gone through the deck: it moves 2 above
the deck and detonates there, so a missile aimed under a bridge hits the bridge
(`particles::tests::stock_tomahawk_detonates_on_the_bridge_deck_above_its_target`).

A missile whose subdual damage reaches its health is jammed
(`ActiveBody::onSubdualChange` calling `MissileAIUpdate::projectileNowJammed`) instead of
being disabled: it stops tracking, aims at a random spot within
`DistanceScatterWhenJammed` of its target on the ground, and draws JAMMED. China's ECM
Tank pulses `ECMTankMissileJammer` subdual damage at enemy projectiles, so missiles
inside its radius scatter while those crossing it between pulses still hit
(`combat::ecm_tank_jams_incoming_missiles`).

### Not ported

Water surface
heights. The World records each step's weapon detonations for
the game client's ignition, exhaust and detonation FX ([GAME](GAME.md#particles)). The
thrust and missile arithmetic follows the source; the moving-target lead uses the target's yaw (ground units).

## Base defenses: Patriot battery

The stock USA `AmericaPatriotBattery` guards a base with `PatriotMissileWeapon`
through the ported turret, idle acquisition and missile paths ([MISSILE](#guided-missiles-tomahawk)).
Evidence is source-derived plus `combat::patriot_base_defense`; no stock executable has
been used as an oracle. In it a powered Patriot destroys an attack-moving Crusader with clips of four missiles; once
its power plant is sold it goes dark and a second Crusader destroys it.
In `combat::patriot_assists_a_neighbor` a rear Patriot outside its own range fires
three assisting four-missile clips at a Crusader its neighbor engages. Each assist
draws its LaserToTarget stream ([GAME](GAME.md#particles)); LaserFromAssisted
draws nothing, as in the original, whose `initLaser` parent (the helper) moves its
start onto its end.
`combat::patriot_waits_for_construction` checks an unfinished and interrupted Patriot
through explicit attack orders, then resumes construction and checks firing after
completion. `Object::isAbleToAttack` tests UNDER_CONSTRUCTION from the structure's
construction site, independently of the dozer's CONSTRUCTING model condition;
idle acquisition and assistance share that eligibility gate. `AIAttackState::onEnter`
also rejects unfinished construction before weapon selection.

### Implemented

| Behavior | Source | Rust |
|---|---|---|
| Weapon choice | `WeaponSet::chooseBestWeaponForTarget`: AutoChooseSources (the DEFAULT_SWITCH_WEAPON test is the FROM_AI bit), PreferredAgainst (`isKindOfMulti`: the victim needs every listed kind, so the Comanche missiles' `VEHICLE STRUCTURE` prefers nothing and its ready cannon fires while they reload; `aircraft::comanche_uses_its_cannon_on_buildings_while_missiles_reload`), anti masks; the chosen slot fires when its weapon is in the ported subset ([AIRCRAFT](AIRCRAFT.md#air-attacks)) | `weapon_set::choose`, `definitions` slot candidates |
| Turret pitch | `TurretAIAimTurretState::update`: target pitch `ASin`, `MinPhysicalPitch`, `GroundUnitPitch` scaled by distance over range; idle scan intervals/angles | `turret::desired_pitch` |
| Power | `Energy::addProduction/addConsumption` -> `Player::onPowerBrownOutChange` -> `disableRadar`/`enableRadar` (`m_radarDisabled`: only a disable-proof radar survives a brown-out; `base::brown_out_disables_radar`), then DISABLED_UNDERPOWERED on POWERED objects | `power_brown_out`, `has_radar` |
| Disabled updates | `GameLogic::update`: a disabled object's module runs only if `getDisabledTypesToProcess` intersects (Physics, SlowDeath, FiringTracker, the temp bonus, status damage, poison, propaganda and OCLUpdate helpers: all; BaseRegenerate: UNDERPOWERED; the Spectre and Particle Cannon updates: SUBDUED, UNDERPOWERED, EMP, HACKED; ProductionUpdate: its DisabledTypesToProcess, so the Nuclear Missile Launcher researches unpowered, `base::nuclear_missile_launcher_researches_without_power`; AI and the rest: HELD) | `processes_disabled` |
| Assistance | `Weapon::processRequestAssistance` before each shot at an object; `AssistedTargetingUpdate::isFreeToAssist` and `assistAttack`: a free neighbor temporarily locks AssistingWeaponSlot and attacks with AssistingClipSize as its shot limit | `request_assistance` |
| Shot limit | `privateAttackObject` sets `Weapon::m_maxShotCount` after AIAttackState::onEnter resets it; each shot decrements it and the attack fails at zero, or when the locked entry weapon stops being current | `max_shots`, `attack_enter`/`attack_update` |
| Locks and reloads | `Object::fireCurrentWeapon` releases a temporary lock only on a clip reload (player commands release it as before); ShareWeaponReloadTime copies the fired slot's delay to every slot | `World::fire` |
| Body | `StructureBody` and `HiveStructureBody` as `ActiveBody`; a hive passes its propagated damage types to the closest slave or rider ([ATTACK](ATTACK.md#weapons-armor-and-damage)) | definitions, `World::hive_redirect` |

### Not ported

Flame and damage effects.
