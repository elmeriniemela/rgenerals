# Attack states

The original non-turret aim/fire state sequence (`AIAttackAimAtTargetState`,
`AIAttackFireWeaponState`) runs inside AI_ATTACK_OBJECT in the object world
([OBJECTS](OBJECTS.md#message-and-frame-loop)); turreted vehicles add the turret AI
below. A failed weapon choice (including target pitch) ends the attack normally;
a selected weapon whose firing path is unported still records a boundary.

## Ground-position attacks

`MSG_DO_FORCE_ATTACK_GROUND` reaches `AIGroup::groupAttackPosition`,
`privateAttackPosition` and AI_ATTACK_POSITION. Ctrl+left click on empty ground
in the game client sends this message. The gun keeps attacking the fixed location until
stopped, replaced by another order or out of ammunition; it never adopts an object
standing there as a direct-hit victim. A rifle without a damage radius hits nothing,
while shells and missiles explode through the shared projectile and splash code.

| Step | Source | Rust |
|---|---|---|
| Dispatch | `GameLogicDispatch::MSG_DO_FORCE_ATTACK_GROUND`: busy groups temporarily lock primary; permanent locks win | `World::dispatch` |
| Group | `AIGroup::groupAttackPosition`, `TransportAIUpdate::privateAttackPosition`: occupants with a ground weapon in range receive the point; enclosing garrisons test their best free fire point | `objects/attack_position`, `group_attack_position`, `passenger_can_attack_position` |
| Goal | `AIUpdateInterface::privateAttackPosition`: clear the old path, clip a player goal, no goal object | `Ai::attack_position`, `attack_position_order` |
| Weapon | `WeaponSet::chooseBestWeaponForTarget(NULL)`: locked slot, otherwise primary | `choose_position_weapon` |
| Attack | `AIAttackState`, `outOfWeaponRangePosition`, `AIAttackApproachTargetState`: aim/fire, LOS, maximum/minimum range and a fixed-position attack path | shared attack machine and `motion::Approach` |
| Turret | `TurretAI` aims at the position and uses its normal pre-attack/reload timings | positional inputs to the shared turret machine (internal target ID 0 denotes a point) |
| Shot | `Weapon::privateFireWeapon`, `fireWeaponTemplate`: position target without a primary victim | `World::fire_at`, shared projectile launch and blast damage |
| Contain | `GarrisonContain` chooses a fire point toward the target position; `AIGroup::groupIdle` forwards stop when the building has no AI of its own | `objects/contain`, stop dispatch |
| Runway jet | `JetAIUpdate::aiDoCommand`: hold the position order through takeoff, return when empty | `JetCommand::AttackPosition` |

Evidence is source-derived behavior plus local integration: installed `play` tests
`combat::crusader_force_fires_out_of_range_then_stops`,
`ranger_force_fire_at_a_point_has_no_direct_victim`,
`tomahawk_force_fire_from_inside_minimum_range`,
`transport::garrison_force_fire_and_stop` and `aircraft::raptor_force_fire_sortie`.
The Crusader case replaces an in-progress move and continues after its splash victim
is gone. No graphical review or stock-executable comparison has been performed.

`MSG_DO_FORCE_ATTACK_OBJECT` (Ctrl+click on an object) releases temporary weapon locks
and runs `groupForceAttackObject` (`groupAttackObjectPrivate` forced, near to far) into
AI_FORCE_ATTACK_OBJECT, the same AIAttackState machine. Its forced condition list only
reorders CANNOT_ATTACK, which the port passes for any living target, so friends and
neutrals are attacked like enemies. `combat::crusader_force_attacks_its_own_power_plant` covers it.
A jet's queued force attack resumes as a plain attack (JetCommand::Attack).

A weapon with a ContinueAttackRange attacks the closest object it may attack near the
position instead (see [Mine clearing](#mine-clearing)). A Ctrl+click is a force attack only
when `canAnyForceAttack` passes, which asks only the first selected unit
(`canObjectForceAttack`: isAbleToAttack, then ATTACK_NEW_TARGET_FORCED against the object,
or the ground anti mask and, for immobile units, range against the point; a Stinger Site
asks its slave closest to the target, the Firebase its closest rider, and an unarmed
container whose passengers may fire asks its riders); otherwise the click selects as
usual. A contact weapon (attack range under a cell) with no quick path to the position
attacks the first spot within 100 that it can path to (`findPositionAround`). While Ctrl
is held, the cursor follows `evaluateForceAttack`'s hints. A possible force attack shows
ForceAttackObj or ForceAttackGround, and INVALID_SHOT (no anti mask for the target, a
fixed unit out of range, or no weapon) shows GenericInvalid. A unit that cannot attack at
all sends no hint, so the cursor keeps its last shape
(`cursor::tests::context_and_pending_command_cursors`).
A DEPLOY weapon fired at a position is an ordinary shot (`beginAssault(NULL)`).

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
upgraded missiles, passengers firing and pitch need separate support rather than being
folded into the gun path.

The source path is `GameLogicDispatch.cpp::MSG_DO_ATTACK_OBJECT` →
`AIGroup::groupAttackObjectPrivate` → `AIUpdateInterface::privateAttackObject` →
`AIAttackState` → `AttackStateMachine` → aim/fire states. The command dispatcher
resolves the victim and selected group, releases temporary weapon locks, and
uses `CMD_FROM_PLAYER`. Group code handles membership/target ordering; private
attack sets the goal/source, enters attack state, then sets max shot count.
The object world implements this command/group/outer-state subset; see
[OBJECTS](OBJECTS.md#message-and-frame-loop).

The implementation covers the child state transitions and selected callbacks:

| Original path | Implemented behavior | Scope |
|---|---|---|
| `StateMachine.cpp` | Initialization, update, entry/exit, ordinary and sleeping transitions, first matching condition, terminal codes and recursion guards | Owned non-reentrant callback bindings; goals/locks and callback-triggered state changes remain open |
| `AIStates.cpp::AttackStateMachine` | Aim success enters Fire; Fire success/failure enters Aim; Aim failure exits | Chase/approach and range predicates: see the sections below |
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

The state machine's transition/update/entry/initialization methods and the
non-turret AI attack branches are ported from the source; a synthetic test covers
stop, dead targets and reengagement, and the stock-data gameplay tests cover the
integrated path.

## Approach and chase for ground movers

Ground movers (see [MOVEMENT](MOVEMENT.md)) use the full non-turret
AttackStateMachine graph: AIM/FIRE carry the original object conditions in order
(`outOfWeaponRangeObject` → CHASE, `wantToSquishTarget`, `cannotPossiblyAttackObject`),
CHASE is AIAttackPursueTargetState, and APPROACH is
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
`adjustToPossibleDestination` near the victim, ignores the victim as
an obstacle and, being a non-final goal, takes `computeQuickPath`'s straight
two-node path when the line is passable. Auto-acquired human Rangers fail the
original non-contact chase gate when targets leave range. Outside AI_GUARD_RETALIATE,
a computer player's unit that is not hunting fails the approach to an airborne
aircraft instead (`combat::computer_infantry_does_not_chase_aircraft`), and an object
that is not mobile (a held rider) fails it in `computePath`. An assault transport's
deployed riders may chase (`isAllowedToChase`).

CHASE passes straight to APPROACH without a turret. With one, `canPursue` lets the
attacker pursue a victim moving away from it (not within its close range, slower than
its own locomotor but at least a tenth of that speed): it paths onto the victim's
current position, matches the victim's physics speed once in clear range (95% when the
goal is already in range), and its initial pursuit sets the temporary mood target so
it keeps firing on the move (`combat::crusader_pursues_a_retreating_battlemaster`).
For a computer player with AIData `AICrushesInfantry`, a crushable victim is pursued
at full speed instead; `wantToSquishTarget` sends a turreted attacker from AIM/FIRE
back to CHASE to run down such uncontained infantry unless they carry
DONT_AUTO_CRUSH_INFANTRY.

Contact weapons (`isContactWeapon`: undersized range under one cell, such as
Colonel Burton's knife) follow the original approach: the attacker ignores its
victim as an obstacle, keeps an exact destination with ten cells of extra path
distance, and `computeAttackPath` paths to the victim's center (jamming it into a
last node within three cells, failing on a path under one cell) with the
locomotor's no-slow-down flag set until the locomotor changes. In-range contact
approaches succeed without the view test, `outOfWeaponRangeObject` skips it, and
an auto-acquired human contact attacker still approaches.
`combat::burton_knife_attack` covers the knife button on stock data. A contact weapon
attacking a position paths there the same way, so a Bomb Truck ordered onto open ground
drives around a building and detonates at the spot.

`combat::ranger_move_attack` exercises it on stock data; its expectations
assert the move/stop, approach, first shot, return fire and outcome.

Attackers without movement (KINDOF_IMMOBILE structures such as the Patriot battery
and Fire Base) use the KINDOF_IMMOBILE graph: AIM/FIRE carry `outOfWeaponRangeObject`
(or `outOfWeaponRangePosition`) → CHASE and `cannotPossiblyAttackObject`. CHASE is a
FailureState, so the machine exits with failure on the update after the victim leaves
range or the terrain firing line is blocked. The view is always checked as a ground
attacker's. Their aim input is alive-only, as for movers.
`combat::patriot_drops_a_tank_that_leaves_range` covers it on stock data. A
`LeechRangeWeapon` (Burton's knife) skips both tests once it has wound up or fired
(`hasLeechRange`) until the attack exits (`clearLeechRangeModeForAllWeapons`), so
`combat::burton_knife_stab_lands_on_a_ranger_walking_away` lands the stab on a Ranger
that walks off mid wind-up. A PORTABLE_STRUCTURE that can attack and is not IMMOBILE (a
rider such as the Overlord's Gattling Cannon) uses the same aim and fire tests, but its
chase is a ContinueState that hands back to aim once `inWeaponRangeObject` holds again:
the rider keeps its target while it is out of range and fires when it returns, as
`combat::overlord_gattling_cannon_waits_for_a_target_to_return` shows.

## Turning to aim

`AIAttackAimAtTargetState::update` asks `getWhichTurretForCurWeapon` every frame. A
current slot outside every turning turret's ControlledWeaponSlots (the Toxin Tractor's
sprayer, or any slot of a zero-rate turret) aims with the body:
`getRelativeAngle2D` to the victim against the weapon's `AcceptableAimDelta` (at least
0.035 rad); outside it the AIM state sets `setLocomotorGoalOrientation` (every ported
locomotor turns in place) and `onExit` clears the goal it set. `doLocomotor`'s ANGLE goal
runs `locoUpdate_moveTowardsAngle`: `rotateObjAroundLocoPivot` toward a point 1000
units along the angle at the turn rate, then `handleBehaviorZ`. Objects without a
locomotor in the world (structures, transport riders) keep the scenario's explicit
angle inputs. `combat::ranger_move_attack` shows a Ranger turning to face its target
before its first shot.

## Idle acquisition and return fire

`AIIdleState::update` calls `getNextMoodTarget(true, true)`: ForceIdleMSEC,
MoodAttackCheckRate, one signed half-rate RNG offset per idle entry, and the initial
sleep offset kept when the mood sleep is shorter. AutoAcquireEnemiesWhenIdle (`Yes`,
`Stealthed`, `NotWhileAttacking`, `ATTACK_BUILDINGS`) and the vision range times the
human or AI GuardOuterModifier come from the catalog; a unit using a special ability
acquires nothing, and a contained unit adds its container's bounding radius. A
computer player's PASSIVE unit only answers whoever last damaged it (not a healer).
Human units only take targets already in weapon range and in clear fog; movement worlds
also check terrain and structure LOS. Default priorities use FASTER_GCO radius/COI
order, strict boundary distance, first-encounter ties and the original
first-successful-radius exit. Acquisition issues CMD_FROM_AI before locomotor
processing and does not interrupt player orders.

On a turreted weapon's first approach to its victim (`AIAttackApproachTargetState`,
`m_isInitialApproach`) every mood check may hand the turret a temporary target, so a
Crusader shoots enemies it passes on the way; aiming at the victim takes the turret
back (`combat::crusader_turret_fires_at_passing_enemies_on_its_approach`).

Retaliation mode: `Player::m_logicalRetaliationModeEnabled` starts off, and every 30th
frame the local client's `Player::update` posts MSG_ENABLE_RETALIATION_MODE when it differs
from the options menu's Retaliation checkbox (on by default). Replays and scenarios carry
the message like any other. With the mode on, at the end of `ActiveBody::attemptDamage`, even when the
victim died, a hit on a human player's object by an enemy that is not an airborne target,
within AIData `MaxRetaliationDistance` (bounding circles) and not on a drone, calls its
own and allied units within `RetaliationFriendsRadius` plus its radius. Each that is idle
(a jet with a pending command is not), mobile, not a drone or CANNOT_RETALIATE, not
stealthed undetected, not using an ability and able to attack the damager gets
`aiGuardRetaliate(damager, its own position)` from the AI; a parked jet takes off for it.
AI_GUARD_RETALIATE runs AIGuardRetaliateMachine (`ai/guard.rs`): it starts attacking
the aggressor, never pursues beyond the standard guard range of its post and gives up on
an aggressor outside the aggressor radius or after GuardChaseUnitsDuration; its scans
reject buildings like idle acquisition; once its idle scan finds nothing it leaves the
machine for AI_IDLE. A human unit's AI-sourced attack chases its victim while retaliating.
`combat::idle_friends_retaliate_against_an_attacker`: an idle Crusader beyond reach
joins the fight, the attacker dies and it drives back to its spot; without the
message it stays idle (`combat::friends_stay_idle_until_retaliation_mode_is_enabled`).
Only worlds with a
player registry have human players. The guard crate states end at once, since
`checkForCrateToPickup` clears the crate it then looks up.

Acquisition needs an attached partition; LOS geometry is supplied by movement.
Evidence: source-derived partition radius tables, synthetic timing/RNG,
strict-range/tie/radius, return-fire and retaliation-exit tests, and the stock-data
gameplay tests above. This is source-derived/local integration, not stock executable
verification.

## Weapons, armor and damage

Weapon cadence (inter-shot delay, clip size, reload replacing the delay), armor
coefficients, overkill clipping and NORMAL death run in the object world through
the attack states (ATTACK) and the scheduler ([SCHEDULER](OBJECTS.md#sleepy-update-scheduler)).
Gameplay tests such as `combat::crusader_duel` and `combat::ranger_move_attack` exercise
them. Every unported Behavior module of
a template is a stub ([OBJECTS](OBJECTS.md)).

A weapon's ShockWaveAmount, ShockWaveRadius and ShockWaveTaperOff (MOAB, nukes, fuel-air
and Aurora bombs, demo traps, bunker busters) shove every blast victim after its body is
damaged, dead or alive (`Object::attemptDamage`): one with physics that is neither an
airborne target nor a PROJECTILE is pushed along the source-to-victim vector (straight up
without a source), tapered linearly to TaperOff at the radius, lifted as hard as it is
pushed, scaled by `1 - ShockResistance`, spun by three -1/0/1 draws unless it sticks to
the ground, and stunned (STUNNED_FLAILING). A stunned object's locomotor does not move it;
landing swaps the condition for STUNNED, and settling below half a unit per frame clears
both. A stunned bounce kills it when it lies upside down, is off the map, or is on a
cliff or in water its locomotor cannot cross (`testStunnedUnitForDestruction`). Evidence
`abilities::gla_demo_trap_shockwave_throws_a_tank`.

### Damage estimates and special damage

`ActiveBody::estimateDamage` drives weapon choice (`chooseBestWeaponForTarget`) and
`getAbleToUseWeaponAgainstTarget`, which tries every slot from TERTIARY down (only a
locked one). A weapon with `AllowAttackGarrisonedBldgs` or SURRENDER damage estimates a
nominal 1 against an occupied, clearable garrison (so a flash-bang Ranger may target
one); then subdual damage needs a `SubdualDamageCap`, KILL_GARRISONED estimates a
nominal 1 against an occupied garrison that is not `ImmuneToClearBuildingAttacks`
(the Fire Base, China Bunker, GLA Palace) and 0 otherwise. SNIPER damage estimates 0 against a
structure under construction, so a Pathfinder has no weapon for an unfinished Stinger Site
and its attack fails on entry
(`base::pathfinder_cannot_snipe_a_stinger_site_under_construction`). A KILL_GARRISONED hit
changes no health: the first floor(amount) living riders are killed, each kill scored
for the shooter, and the emptied structure reverts to its owner. So the Microwave Tank
clears a garrison one rider per shot with `MicrowaveTankBuildingClearer` and subdues
other structures with `MicrowaveTankBuildingDisabler` until the body heals the subdual
damage. SubdualDamageHelper heals SubdualDamageHealAmount SubdualDamageHealRate frames
after the last hit and every rate frames after that, unclamped below zero as in the
original, so a fresh attack first climbs out of the overshoot. From a hit to the next heal
step the target takes TINT_STATUS_GAINING_SUBDUAL_DAMAGE's blue (over 150 frames, below
the disabled gray; `presentation::tests::stock_subdual_hits_tint_until_the_heal_starts`).
Evidence: `combat::microwave_tank_clears_garrisons_and_subdues_structures`.
Becoming subdued (`ActiveBody::onSubdualChange`) orders a container's passengers idle (a
hacker packs up first), and an internet center that recovers orders its hackers to hack
again (patch 1.01; `combat::subdued_internet_center_idles_its_hacker_until_it_recovers`).
Its MicrowaveDisableStream laser draws with every shot
([GAME](GAME.md#particles)), and FireSoundLoopTime loops its fire sound.
Projectile garrison hit kills (the flash-bang) are described in [PROJECTILE](PROJECTILE.md).

### Weapon locks

`WeaponSet::setWeaponLock` makes a slot current and keeps it through weapon choice.
LockWeaponCreate's `onBuildComplete` locks `SlotToLock` permanently (the Ranger's
rifle); a temporary lock (laser missiles, a dead laser's PRIMARY) never replaces a
permanent one, and attack, move, guard, enter and stop orders release only temporary
locks. A new weapon set (WeaponSetUpgrade) refills every slot's clip and releases every
lock unless the set has `WeaponLockSharedAcrossSets`, so a Ranger with flash-bangs keeps
its rifle until switched. The player's SWITCH_WEAPON button (MSG_SWITCH_WEAPONS) locks
its `WeaponSlot` permanently for every selected member; it shows active while that slot
is current. FIRE_WEAPON arms a targeting click: MSG_DO_WEAPON_AT_LOCATION/_AT_OBJECT
lock the slot temporarily (`setWeaponLockForGroup`, unlike other orders without releasing
temporary locks first), give the attack-position or attack-object order and set
`MaxShotsToFire`; emptying the clip releases the lock. The button is available while the
slot holds a weapon (its reload clock is not shown). Evidence:
`combat::ranger_flash_bang_stays_locked`, `combat::weapon_buttons` (Ranger flash-bangs,
Comanche rocket pods). A USES_MINE_CLEARING_WEAPONSET button is available without a
weapon in its slot while the unit lacks the mine-clearing set, and its press sends
MSG_SET_MINE_CLEARING_DETAIL ([Mine clearing](#mine-clearing)). A button with no target
option (the Bomb Truck's Detonate Now) sends MSG_DO_WEAPON with the press: the slot locks
and every member attacks its own location (`groupAttackPosition(NULL)`;
`abilities::bomb_truck_detonates_now`). The switch plays the unit's mode voice
([GAME](GAME.md#audio)).

### Damage-type integration

| Lifecycle | Original source | Shared path |
|---|---|---|
| Select weapon damage type | `WeaponTemplate` constructor / DamageType field | Catalog → `Definitions` |
| Load ordered coefficients | `ArmorTemplate::clear`, `parseArmorCoefficients` | Default ArmorSet → full table |
| Adjust and subtract health | `ArmorTemplate::adjustDamage`, `ActiveBody::attemptDamage` | `World::fire` → victim body |
| Death and cleanup | `Object::kill`, ActiveBody onDie / die modules | Existing `on_die`, deferred destruction |

Acceptance covers ordered defaults/overrides, negative coefficient clamping,
armor bypass, different victim tables, unsupported special body paths, death/removal, replay and shared-client agreement.
Healing, subdual, garrison kills and status damage require separate body
behavior and reject; turret/weapon-set swaps, projectiles and area damage remain open.
DAMAGE_KILLPILOT (`ActiveBody::attemptDamage`) does no damage and nothing else of the
hit happens: a vehicle that is not a combat bike goes DISABLED_UNMANNED to the neutral
player, a moving bike (RiderChangeContain) is destroyed, and a stopped one drops its
rider, who dies. The kill is scored. A hero's KILL_PILOT weapon only counts as able to
attack while it is not on PRIMARY (WeaponSet's "surgical fix" for Jarmen Kell), and
CommandButton `WeaponSlot` selects the slot. `recordVehicleSniped` is not kept.
`Object::setDisabledUntil(DISABLED_UNMANNED)` on a non-drone (the snipe, a neutron
blast or a script) plays SplatterVehiclePilotsBrain. A template with a CARBOMB weapon
set (the civilian vehicles) then blows up, its last damager scoring the kill. Any other
vehicle drops to REGULAR with no experience, and its first AutoHealBehavior's upgrade
is undone (`undoUpgrade`): a triggered one re-executes at the next
`updateUpgradeModules`, a StartsActive one never does
(`abilities::sniped_vehicles_lose_their_veterancy_or_blow_up`).
Any infantry without REJECT_UNMANNED may enter an unmanned vehicle
(`canEnterObject`'s special case). Touching the vehicle it was sent into
(`PhysicsBehavior::onCollide` with its ignored obstacle) clears DISABLED_UNMANNED.
The vehicle then defects to the infantry's team and takes over its script name,
and the infantry is destroyed (`abilities::script_jarmen_kell_hunts_with_his_vehicle_snipe`).
`canEnterObject` refuses every DISABLED_SUBDUED target.

The generated `DamageType` bindings and ordered `ArmorTable` replace the scalar
SMALL_ARMS projection. Damage is selected by the shooter's type and the victim's
default armor; missing/unrepresentable armor records a boundary instead of assuming
100%. Target-only tables now participate in the diagnostic configuration CRC, so
old checksum identities change.
Installed tests
also wrap stock HumveeGun/DozerArmor in a synthetic actor to check COMANCHE_VULCAN;
positioned turret weapons still reject. These are synthetic/source-derived and
stock-data integration checks, with no stock-executable evidence.

| Acceptance case | Automated evidence |
|---|---|
| Defaults, overrides, all type bindings and stock values | Armor/projection tests; installed armor-table spot checks |
| Typed victim lookup, immunity, bypass and normal kill/removal | Synthetic object-world damage/death tests |
| Unknown/special types, bad tables and numeric overflow | Catalog/projection and object-world rejection tests |
| Stop/reengage, competing orders, invalid targets | Existing command/attack regressions; `combat::humvee_turret_attack` stop |
| Ranger arithmetic and draws; fresh replay | Object replay and installed gameplay tests |

## Weapon range geometry

Attack range checks use the original 2D boundary-distance and range predicates
below, for every object-world attacker ([PARTITION](PARTITION.md) owns positions).

### Original semantics

`Weapon.cpp` defines both `ATTACK_RANGE_IS_2D` and `RATIONALIZE_ATTACK_RANGE`.
The latter subtracts one quarter of a 10-unit pathfind cell from maximum and
minimum ranges, then clamps negative results to zero. RANGE bonuses are explicitly
neutral. The effective stock maximum is 97.5, minimum zero.

`PartitionManager::distCalcProc_BoundaryAndBoundary_2D` subtracts XY positions,
forms the squared center distance, takes `sqrtf`, subtracts the sum of bounding
circle radii and clamps overlapping edges to distance zero. It also scales the
XY direction by the edge-to-center distance ratio; Z is zero even when positions
have different elevations. Preserve those operations instead of replacing the
query with a center-distance comparison. The weapon rejects values below minimum
squared range and accepts values equal to maximum squared range.

Thus the stock center-distance boundary is **111.5 = 97.5 + 7 + 7**. At the authored
X origin 950, the target boundary is X 1061.5.

### Evidence

The 2D distance routine, the object/object distance wrapper, the template
maximum/minimum queries and the object/object Weapon predicate are ported from the
source; bridge/contact/structure paths are excluded. Stock-data gameplay tests exercise
them through every attack (for example `combat::ranger_move_attack`).

## Targeting

Idle units choose targets with `AI::findClosestEnemy` and its partition filters, so
tanks, vehicles and (when the mood allows) structures are acquired like infantry
were. Evidence is source-derived logic plus stock-data gameplay tests; no stock
executable was used. In `combat::crusader_victory` the enemy Humvee acquires the
Crusader and shoots back.

### Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Closest enemy | `AI::findClosestEnemy`, `PartitionManager::getClosestObject` | `objects/targeting.rs::find_closest_enemy` |
| Filters | live map enemies, reject buildings unless `ATTACK_BUILDINGS` or a computer player's unit (base defenses pass), within attack range of any weapon slot (human players' AI scans; `combat::idle_quad_cannon_shoots_down_a_comanche`), line of sight (mood scans), possible to attack; AIHuntState asks for none of the optional filters | same order |
| Possible to attack | `WeaponSet::getAbleToAttackSpecificObject`, `getAbleToUseWeaponAgainstTarget`, `getVictimAntiMask`, `Weapon::estimateWeaponDamage` | `able_to_attack`, `victim_anti_mask`, `estimate_weapon_damage` |
| Weapon masks | `Anti*` weapon fields, `m_totalAntiMask` | `weapon_set::ANTI_*`, `Definitions.anti` |

Human automatic acquisition uses [fog visibility](PARTITION.md#shroud-and-fog),
and targets pass [stealth detection](#stealth) and occupied-garrison checks.
Mood scans also apply PartitionFilterInsignificantBuildings when AIData
`AttackIgnoreInsignificantBuildings` (stock Yes): civilian structures with a contain
module are skipped unless garrisoned. Team common targets:
[SCRIPTS](SCRIPTS.md#team-hooks-and-sequential-scripts).

An object is an AIRBORNE_TARGET while its last AIUpdate left it higher above the terrain
than its locomotor's `AirborneTargetingHeight` (default INT_MAX: never); the status
refreshes only after an awake AIUpdate's locomotor step, and only airborne targets take
the anti-airborne masks. A landed or low-flying aircraft is a ground target.

### Point-defense lasers

The Avenger's anti-air lasers (`AvengerAirLaserOne`/`Two`) belong to its
`AmericaTankAvengerLaserTurret`, carried by
[OverlordContain](TRANSPORT.md#portable-turrets). The turret acquires and attacks
aircraft independently of the tank's point-defense lasers and target designator.

PointDefenseLaserUpdate (Paladin, Avenger) scans every `ScanRate` frames within
`ScanRange` (2D) for the closest enemy of its `PrimaryTargetTypes`, else
`SecondaryTargetTypes`, preferring targets within the weapon's attack range; an
anti-air-only laser skips targets that are not airborne, and a stealthed undetected
target is skipped unless disguised. Between scans it fires its own weapon at the tracked
target once per `DelayBetweenShots`, as a fresh weapon whose FireFX, sound and laser
play. A target that leaves range, or dies, is dropped and
the next scan comes within three frames (a random draw, at once on 0); until then the
original keeps firing at a target that left range. `PredictTargetVelocityFactor` changes
nothing, as in the original. A Paladin's laser (100 LASER a second) leaves a passing
Tomahawk missile 20 of its 100 health, so one Paladin does not stop them. Evidence:
`combat::paladin_laser_hits_each_tomahawk_missile_once`.

With a non-default `AttackPriorityInfo`, findClosestEnemy walks the in-range
candidates near to far: priority 0 is skipped, a container takes its riders' highest
priority, and each candidate's priority drops by distance / AttackPriorityDistanceModifier
(at least 1); the highest wins and a tie goes to the higher unmodified priority.

## Attack-move

`MSG_DO_ATTACKMOVETO` sends every selected unit that can attack to the clicked point in
`AI_ATTACK_MOVE_TO`; units that cannot attack plainly move. While marching, a unit
scans for targets with its mood (`AIUpdateInterface::getNextMoodTarget`), stops to kill
what it finds in a nested `AIAttackMoveStateMachine`, then resumes toward the goal.
Evidence is source-derived logic plus `combat::crusader_attack_move`; no stock
executable was used. In it a produced Crusader attack-moves past two enemy Humvees and a
power plant: it stops twice to destroy the Humvees (staying in `AI_ATTACK_MOVE_TO`),
keeps going, idles at the destination and never shoots the structure. In play, Ctrl plus
right click on the ground issues the command.

### Original path and implemented subset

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

A player's goal is clipped half a partition cell inside the map
(`setGoalPositionClipped`), and the order clears the current weapon's shot limit
(`combat::orders_past_the_map_edge_are_clipped`).

Targeting during the march is the shared `getNextMoodTarget` (passive and sleeping moods,
stealth, common team targets) and the mood matrix's alert/aggressive move conversion also
applies to waypoint paths. The nested crate pick-up state always ends at once, as in the
original (`checkForCrateToPickup` clears its crate before looking it up). A player's attack-move
reaches a runway jet or a hacking Hacker through their aiDoCommand gates (take off or
pack first, holding the order). As in `AIGroup::groupAttackMoveToPosition`, passengers
are not ordered.

## Guard

`MSG_DO_GUARD_POSITION` makes every selected unit guard the clicked point in `AI_GUARD`.
The unit returns to the point, scans for enemies within its inner guard range, attacks
what it finds, chases for a limited time, hits back at attackers and returns again.
Evidence is source-derived logic plus `combat::crusader_guard`; no stock executable was
used. In it a produced Crusader guards (600, 520): it shoots the Humvee 215 units away
(inside the 270-unit inner circle, outside weapon range), drives back to its post and
ignores a second Humvee 445 units away. In play, Alt plus right click on the ground
guards it.

### Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Command | `MSG_DO_GUARD_POSITION`, `AIGroup::groupGuardPosition`, `privateGuardPosition` | `Message::DoGuardPosition`, `Ai::guard_position` |
| State | `AIGuardState::onEnter/update/onExit`: build the machine, `initDefaultState`, then `setState(AI_GUARD_RETURN)` (the return state therefore enters twice) | `Bound::guard_enter/update/exit` |
| Machine | `AIGuardMachine` graph, `AIGuardInner/Outer/Return/Idle/PickUpCrate/AttackAggressorState` | `ai/guard.rs` |
| Scan | `lookForInnerTarget`: closest enemy by 2D center distance from the guard point | `World::guard_target` |
| Retaliation | `hasAttackedMeAndICanReturnFire`, `ActiveBody` last-damage bookkeeping | `World::attacker_to_return_fire`, `record_damage` |
| Attack | `AIAttackState` with `ExitConditions` (outside radius, give-up timer, no unit) | `Bound::attack_enter/update` with `guard::Exit` |
| Aggressor follow | AIGuardAttackAggressorState's `follow` AIAttackState: `AIAttackApproachTargetState::update` keeps CONTINUE while a non-IMMOBILE victim exists, so a guard that chased its aggressor out of range only stops at an exit condition | `attack::Bound` `follow` |
| Settings | AIData `GuardInnerModifierHuman` (1.8), `GuardOuterModifierHuman` (2.2), scan, return-scan and chase times | `ai::GuardData` |

### Trigger-area guards

A stock team's TEAM_GUARD_AREA reaches `doTeamGuardArea` → `groupGuardArea` →
`privateGuardArea` for every member with an AI (`objects/triggers.rs`). Source quirks
kept, covered by synthetic tests:

| Behavior | Source |
|---|---|
| `[Skirmish]My*Perimeter` becomes `Inner/OuterPerimeter<start+1>`; enemy names use the current enemy's index or -1; no match does nothing | `getQualifiedTriggerAreaByName`, `TerrainLogic::getTriggerAreaByName` |
| The first guard command fills `m_guardTargetType[1]`; later ones fill slot 0 before the machine is cleared, the state reads slot 1, and leaving the guard state shifts slot 0 into slot 1 (a retaliating unit is cleared first) | `privateGuardPosition/Area/Object`, `AIGuardState::onEnter/onExit`, `clearGuardTargetType`, `aiDoCommand` |
| An area guard returns to the bounding-box center; the machine's guard position stays zero, so the inner attack exits at once and the outer state chases | `AIGuardReturn/Inner/OuterState::onEnter` |
| Scan: closest enemy inside the polygon within `getRadius` (its half height adds the y bounds), only within GuardEnemyScanRate of the last area change | `lookForInnerTarget`, `PolygonTrigger::updateBounds` |
| Area changes: object creation/destruction and integer-position moves across polygons, testing exits at the previous position, with the compaction loop as written | `Object::setTriggerAreaFlagsForChangeInPosition`, `updateTriggerAreaFlags` |
| AI-owned ranges use `GuardInner/OuterModifierAI` and the team's attitude (alert 1.1, aggressive 1.5, sleep 0); only human units refuse AI-sourced chases | `getAdjustedVisionRangeForObject`, `AIAttackApproachTargetState::onEnter` |

MSG_DO_GUARD_OBJECT and TEAM_GUARD_OBJECT (`privateGuardObject`) guard an object: each
guard state centers on the object's current position, the idle state returns once it
moves more than two cells along an axis from the last seen position (zero in a new
machine), and once it is gone the zero guard point stands in
(`movement::ranger_guards_a_moving_humvee`). The stock Guard buttons only target positions.

A player's guard point off the map moves to the closest map edge along one axis
(`findClosestEdgePoint`, `combat::orders_past_the_map_edge_are_clipped`). A contained
unit's guard and idle scan range is its largest weapon range, without mood factors
(`getAdjustedVisionRangeForObject`). A computer player's sleeping unit ignores every
command except being moved off a build site (`isAllowedToRespondToAiCommands`,
`aiMoveToPositionEvenIfSleeping`). The machine lock of `AIGuardState::update` has no
effect here: no guard state commands its own unit.

`Object::isAbleToAttack` is true for an EnterGuard template, so a guarding Hijacker
(EnterGuard and HijackGuard, the only stock templates setting them) scans for enemy
vehicles that canEnterObject and canHijackVehicle accept instead of targets, and its
inner state is an AIEnterState that walks over and steals one
(`abilities::guarding_hijacker_steals_a_nearby_enemy_vehicle`). A Stinger Site can
attack while one of its soldiers can; a Strategy Center outside Bombardment cannot. The
crate states (guard, hunt, attack-move,
attack-follow, attack-squad) never pick a crate up: `checkForCrateToPickup` clears
`m_crateCreated` before looking it up, so it always finds nothing and each crate
state ends at once, as in the port. Not ported: flying-only prefilters beyond the
AIRCRAFT kind.

## Stealth

`StealthUpdate` sets STEALTHED for innate stealth units once allowed for StealthDelay.
StealthForbiddenConditions (`allowedToStealth`): ATTACKING forbids it while
OBJECT_STATUS_IS_FIRING_WEAPON is set (the attack's fire state, not its approach);
FIRING_PRIMARY, SECONDARY and TERTIARY forbid any firing when all three are named, else
only a named slot that shot this frame or the last; MOVING forbids a physics speed above
MoveThresholdSpeed; RIDERS_ATTACKING forbids it while a container whose passengers may
fire holds an attacking rider; TAKING_DAMAGE forbids it for a frame after damage;
USING_ABILITY forbids it while a SpecialAbilityUpdate sets OBJECT_STATUS_IS_USING_ABILITY
(from its preparation on, after unpacking), so a Black Lotus shows herself while she hacks
(`abilities::black_lotus_shows_herself_while_hacking`). Burton
(FIRING_PRIMARY) stays stealthed while knifing (`combat::burton_stays_stealthed_while_knifing`).
`StealthDetectorUpdate` scans DetectionRange (else the template's VisionRange times the sight
scalar; `combat::spy_drone_reveals_burton_to_a_crusader`) every DetectionRate and
keeps enemies in it DETECTED until the next scan, if they carry every ExtraRequiredKindOf
and no ExtraForbiddenKindOf (a Dozer detects only mines); a sold detector stops for good. A stealthed undetected victim is not a valid
target, ends an attack on it, and is hidden from other players in the game client. Exceptions
(`getAbleToAttackSpecificObject`): a force attack on the source's own unit or on a
DISGUISED disguiser ignores stealth
(`abilities::force_attack_destroys_a_disguised_bomb_truck`), and an undetected
disguiser stays a target unless its disguise passes for a player that is not the
source's enemy (`abilities::a_disguise_does_not_fool_the_disguise_owners_enemies`); the
approach keeps closing on a DISGUISED victim. The game client draws
`calcStealthedStatusForPlayer`'s look for the local player (an observer or a defeated player
is everyone's ally). Allies see the unit translucent: `setEffectiveOpacity(0.5 + sin(phase) *
0.5)` pulses each logic frame between FriendlyOpacityMin and full, its phase stepping by 0.2.
Translucent objects draw after the opaque scene with their alpha override
(`flushTranslucentObjects`). A detected unit gets the additive heat vision pass, emissive
(0.5, 0.2, 0). Every detector scan of a non-mine and every frame a HintDetectableConditions
unit (IS_FIRING_WEAPON or USING_ABILITY) is kept unstealthed, the owner's view only, set it to 1. A look
change sets it to 1 for the detected looks and 0 otherwise, and it fades ×0.8 a frame
until it drops to 0 at 0.001. An enemy sees a detected unit only as that pass, without
its shadow, until the pass fades out (local integration
`stock_detected_pathfinder_pulses_for_its_owner_and_glows_for_the_enemy`). A disguiser (`DisguisesAsTeam`, the Bomb Truck's SpecialAbility on any ground vehicle)
takes the vehicle's template and player (or its disguise's) and stealths; neutrals and
enemies see that model in that player's color instead of nothing (local integration
`stock_disguised_bomb_truck_passes_for_the_copied_players_humvee`). It stealths at once
but swaps its model (OBJECT_STATUS_DISGUISED, DisguiseStarted, DisguiseFX) only halfway
through DisguiseTransitionTime. Coming within RevealDistanceFromTarget of its victim, or
any detection or markAsDetected while disguised, drops the disguise template at once. The
model swaps back (DisguiseRevealedSuccess with a victim, else Failure, and
DisguiseRevealFX) halfway through DisguiseRevealTransitionTime, and stealth ends with the
transition. Each markAsDetected before the swap restarts it, so a truck within reveal
distance of its target keeps the disguise look until it blows up
(`abilities::bomb_truck_keeps_its_disguise_look_while_closing_in`). Detection lasts the StealthDelay, or a
detector's scan interval plus one frame. With OrderIdleEnemiesToAttackMeUponReveal
(Burton, Black Lotus, Jarmen Kell, the Rebels and most stealth units), every idle unit of a
player hostile to the owner that has it within its VisionRange checks its mood at once
(`setWakeupIfInRange`, source-derived). A new object first stealths StealthDelay frames
after its creation, and again StealthDelay frames after the last frame it was not allowed
to. The delay is added as an unsigned frame, so the UINT_MAX default (only the Combat
Cycles leave it) wraps to the frame before and stealths at once.
Nothing contained in a non-garrison container stealths. A Combat Cycle (`UseRiderStealth`)
takes its first rider's StealthDelay, forbidden conditions, reveal order and
CAN_STEALTH (`calcStealthOwner`): it stealths with Jarmen Kell or a camouflaged Rebel
aboard, not with a rider that cannot stealth. A STEALTHED unit (detected or not)
without AutoAcquireEnemiesWhenIdle `Stealthed` acquires nothing while idle unless it rides a
container whose passengers may fire (`getNextMoodTarget`;
`combat::stealthed_burton_holds_idle_fire_and_stops`). A StealthUpdate with
GrantedBySpecialPower also allows it (`canAutoAcquireWhileStealthed`): the one every
object inherits from DefaultThingTemplate is, so a unit stealthed only by a GPS
Scrambler keeps acquiring (`combat::gps_scrambled_scorpion_keeps_acquiring_targets`).

`StealthUpgrade` gives CAN_STEALTH, and stealth follows once StealthDelay has passed
without a forbidden condition: Camo Netting stealths the GLA Stealth general's Command
Center the frame after it finishes
(`skirmish::gla_stealth_general_starts_and_camo_nets_its_command_center`). A grant
(`StealthUpdate::receiveGrant`) stealths at once. A RiderChangeContain passes it to its
rider, and a disguiser refuses it. A temporary grant counts down each frame and ends
when it runs out or the unit takes a player order
(`objects::stealth::tests::temporary_stealth_grant_runs_out`). A STEALTHED supply center
with GrantTemporaryStealth grants it to a unit with a StealthUpdate that docks there or
leaves its SupplyCenterProductionExitUpdate. A unit that has permanent stealth is skipped,
unless it is already on a temporary grant. No stock gatherer of the Stealth general has a
StealthUpdate, so stock data grants nothing; the original would dereference a missing
module on the exit path. `GrantStealthBehavior` grows its radius by RadiusGrowRate each
frame up to FinalRadius, grants permanent stealth to allies of its KindOf and then
destroys itself. During a disguise transition the game client's opacity runs
|1 - 2 factor|: it fades out to nothing at the model swap and back in, whatever the stealth
look (`presentation::tests::stock_bomb_truck_fades_through_its_disguise`). Each grant
flashes the unit as selected (`flashAsSelected` without a color), every frame it stays in
the growing radius. The grantor's RadiusParticleSystemName starts at its position when it
appears and is destroyed with it
(`particles::special::tests::stock_gps_scrambler_marker_shows_its_radius_system`). Not
ported: the Avenger/IR effects.

A detector's scan also takes garrisons holding a STEALTH_GARRISON rider
(PartitionFilterStealthedOrStealthGarrisoned). Each stealthy rider of such a garrison
counts as a find. A rider of another player the detector is not allied with is marked
detected for DetectionRate + 2 frames, so the garrison stops passing for its original
owner (`transport::a_detector_exposes_a_stealth_garrison`).

Each `StealthDetectorUpdate` scan ends with its IR feedback. Every stealthed find starts
the IRGridParticleSysName system 17 above the detector, snapped down to 12 units. Then,
for a detector the local player sees at least partly (and that is not another player's
stealthed object), the IRBrightParticleSysName system (after a find) or
IRParticleSysName, and the IRBeaconParticleSysName beacon, attach at the
IRParticleSysBone pristine position, and LoudPingSound (after a find) or PingSound
plays. With a start index of 0 only the bare bone name is looked up, so the Troop
Crawler's and Listening Outpost's IRFX01 bone is missed and the default offset
(-1.66, 5.5, 15) applies. Their stock data names only the IRLenzflare beacon
(`particles::tests::stock_troop_crawler_pings_its_ir_beacon`).

## Minefields

`objects/minefield.rs` ports `GenerateMinefieldBehavior` and `MinefieldBehavior`. The
generator lays its mines once, when its upgrade triggers (the Bunker's Upgrade_ChinaMines)
or at death with GenerateOnlyOnDeath. An Upgradable field that has been laid replaces its
mines with UpgradedMineName once the object has Upgrade_ChinaEMPMines; the original
hard-codes that name. BorderOnly lays one border at DistanceAroundObject (GameData
`StandardMinefieldDistance`). SmartBorder lays rings that start at the object's bounding
radius plus the mine's radius and step one mine diameter while the ring is below
DistanceAroundObject. Box borders follow the object's own rotated rectangle, and other
borders (or every border with AlwaysCircular) are circles. Neighbouring mines are one
diameter apart. Jitter takes two random draws per mine and one more for its orientation.
No mine goes in water (the pathfind cell's WATER kind stands in for `isUnderwater`) or on a
cliff where the highest layer is the ground, nor mostly under a structure. Scooting mines
take the highest layer at their spot and settle one above a bridge deck
(`combat::cluster_mines_land_on_a_bridge_deck`).

A mine holds NumVirtualMines charges. Contact by a relationship in DetonatedBy (ENEMIES
NEUTRAL by default) fires DetonationWeapon. The checks run in this order: the
three-slot immunity list, workers (unless WorkersDetonate), scooting, a unit clearing
mines with an ANTI_MINE weapon, and RepeatDetonateMoveThresh. Each blast costs health
down to the next charge, but never below 0.1. Damage and healing set the charge count
from health (healing rounds down, damage rounds up and detonates the difference). A mine
with no charges is masked, and one that cannot regenerate dies. After its creator dies,
a mine drains (StopsRegenAfterCreatorDies) and its AutoHeal stops. ScootFromStartingPointTime
moves a new mine out from its creator's centre with gravity. Evidence: synthetic
`objects::minefield::tests::smart_circular_border_lays_rings_of_touching_mines`, local
`combat::china_bunker_mines_go_off_under_an_enemy_ranger`. Once the mines are placed,
the generator plays its GenerationFX on itself (the ClusterMinesBomb's
WeaponFX_ClusterMineImpact; local integration
`installed_team_preparation::stock_cluster_mines_bomb_plays_its_generation_fx`). Not
ported: footprint-filling minefields (reported as a boundary; no stock generator
fills its footprint), mines on bridge layers and the original's own water test.

A mine is not attackable from CMD_FROM_AI (OBJECT_STATUS_NO_ATTACK_FROM_AI), nor at all
while masked (OBJECT_STATUS_MASKED, drawn in its RUBBLE state).

### Mine clearing

`objects/mine_clearing.rs` ports the WEAPONSET_MINE_CLEARING_DETAIL weapon set and the
DISARM weapons. DozerAIUpdate gives a dozer (or a worker acting as one) the set whenever it
has no task, and takes it away while a task's action goes on; a worker gathering supplies
keeps it. MSG_SET_MINE_CLEARING_DETAIL (the USES_MINE_CLEARING_WEAPONSET button) gives it to
the selected group. A dozer bored with nothing to repair looks for a mine (`findMine`: the
closest enemy or neutral object within BoredRange it may attack from CMD_FROM_DOZER, which
the dozer's mine-only StealthDetectorUpdate must have revealed) and attacks it with one
shot. A DAMAGE_DISARM shot (`Weapon::privateFireWeapon`) disarms a land mine
(`MinefieldBehavior::disarm`: destroyed if it does not regenerate, otherwise left at 0.1
health with no charges, masked, without detonating) and destroys any other mine, booby
trap or demo trap (the original's operator precedence also destroys a land mine that is a
booby trap or demo trap), each with the FireFX at the victim. It spends only ammunition:
no delay between shots, the clip reload once empty. Its damage estimate is 1 against a
mine, booby trap or demo trap and 0 against anything else.

A weapon with a ContinueAttackRange sets OBJECT_STATUS_IGNORING_STEALTH from
AIAttackState::onEnter until the first shot or the end of the attack, so the victim may be
stealthed (the approach still stops at an undetected one). After a shot whose victim is
destroyed, dead or a masked mine, the attack moves on to the closest object of that
victim's player within the range of the original victim position that may be attacked
from the last command source (a player's order continues, an AI's does not reach mines).
An attack-position order with such a weapon searches the same way around the position,
ignoring stealth, and attacks what it finds; with nothing there it fires one shot at the
spot. Evidence: local `combat::dozers_disarm_china_cluster_mines`. Not ported: the
academy's mines-cleared count: its advice is never given, as the original reads the local player's mine count while `Object` records mines on the neutral player.

## Firestorms

A projectile weapon's HistoricBonusCount/Radius/Time/Weapon (`dealDamageInternal`) keeps
one detonation history per weapon template, shared across units. A detonation fires
HistoricBonusWeapon from the shell at its position, and clears the history, once
HistoricBonusCount detonations fall within HistoricBonusRadius (2D) of it inside
HistoricBonusTime. Otherwise it joins the history. The history expires after
HistoricBonusTime rather than GameData's HistoricDamageLimit; with the stock limit the
longer, the same entries count. Every temp weapon's FireOCL (`fireWeaponTemplate`)
creates its list at the firing object. This covers firestorms, fire, poison and
radiation fields from death and creation weapons, and crashing vehicles' debris. A
weapon without DamageType defaults to EXPLOSION.

`objects/firestorm.rs` ports `FirestormDynamicGeometryInfoUpdate` over
`DynamicGeometryInfoUpdate`. After InitialDelay the geometry moves linearly from the
initial to the final height and radii over TransitionTime, and back once with
ReverseAtTransitionTime. From the start, every DelayBetweenDamageFrames it deals
DamageAmount FLAME damage (BURNED deaths) to everything its current major radius
reaches (FROM_BOUNDINGSPHERE_2D) that is not more than MaxHeightForDamage above it.
The radius lives in the update's state, not in the object's partition geometry.
Evidence `combat::inferno_cannon_volley_starts_a_firestorm`.

When InitialDelay ends, the firestorm starts its ParticleSystem1..16 on the
ground, ParticleOffsetZ above it, and plays its FXList on the object. Each frame
the systems' sphere or cylinder emission radius follows the current major
radius. When the firestorm first turns back it leaves a ScorchSize scorch
([TERRAIN](TERRAIN.md#trees-and-bushes) owns scorch drawing). Evidence:
`particles::tests::stock_firestorm_starts_systems_tracks_radius_and_scorches`.
Its first effects frame counts for the War School advice
([OBJECTS](OBJECTS.md#war-school-advice)). A temporary weapon's FireOCL follows the firing
object's veterancy level: FireOCL sets every level and VeterancyFireOCL replaces one, in INI
order (no stock weapon sets the latter; synthetic
`definitions::tests::veterancy_fire_ocl_replaces_one_level`). A projectile's detonation OCL is
its REGULAR entry, as the detonating projectile never gains a level.

## Special abilities

`SpecialAbilityUpdate` for capture (Ranger, Red Guard, Rebel, Black Lotus), the Hacker's building
disable, the Black Lotus's vehicle disable and cash theft, the Tank Hunter's TNT, Colonel Burton's
timed and remote charges, the Rebel's booby traps, the Missile Defender's laser-guided missiles and the Helix's napalm bomb. The button's
`canDoSpecialPowerAtObject` checks its target (structures, vehicles, cash generators, relationship,
stealth, friendly riders; a disguised vehicle counts as seen). The Hacker's right click instead
uses `canDisableBuildingViaHacking`, which also takes an uncapturable tech building that is not
IMMUNE_TO_CAPTURE (the Supply Drop Zone) and refuses unfinished, unseen-stealthed or apparently
friendly ones. The unit walks to its target (`aiMoveToObject` ignoring it as an
obstacle, so the destination is not adjusted; a position by `aiMoveToPosition`) until the 2D
bounding-sphere distance is within StartAbilityRange; a range under a quarter cell (Burton's 0)
also needs the unit to collide with its target, otherwise ApproachRequiresLOS needs the target in
line of sight within that range less a quarter cell (the Ranger's capture effectively closes to
2.5). With NeedToFaceTarget it then idles and faces the target (AI_FACE_OBJECT or
AI_FACE_POSITION); unpacking starts the next frame and cuts the face state short, while the
locomotor goes on turning to the last facing goal. It unpacks (UnpackTime with the variation draw),
starts preparation (the power's recharge starts here: `UpdateModuleStartsAttack`) and triggers once
PreparationTime ends; a PersistentPrepTime repeats the trigger (the Hacker's 333 ms pulses), others
pack (PackTime) and finish, fleeing FleeRangeAfterCompletion (`aiMoveToPosition`, a temporary
move for a busy unit). A new player order (the last command source is no longer the AI), the
target's death, a colleague's capture, a hidden target or, for a capture, moving stops it;
AbilityAbortRange (with the same contact test) aborts preparation. Triggering awards
AwardXPForTriggering and its skill points. Each SpecialAbilityUpdate module runs on its own;
starting the capture, charge, booby trap or Black Lotus hacks stops the others of that list.
`ControlBar` grays a ready ability button whose ability is within range of its target
(`isPowerCurrentlyInUse`; a zero-reload power stays usable while packed or packing), and
Burton's detonate button while he has no remote charge.
`abilities::burton_faces_his_target_and_grays_his_buttons` covers facing and the buttons.

Effects: the captured building defects (production refunded, power and team moved, new shroud
look; a garrisonable building only ejects its riders); DISABLED_HACKED lasts EffectDuration (a hacked
object's modules except physics and slow death stop, its buttons are restricted, a hacked power
plant's production and an upgraded plant's bonus leave until it recovers at the end of the frame
its time runs out); cash theft moves up to $1000. The Hacker's internet hacking is in
[PRODUCTION](PRODUCTION.md#internet-hacking).

Charges: the SpecialObject is created at the unit (a full persistent list refuses), and
`StickyBombUpdate` sticks it to the target (its producer): at the bomber's feet by a structure, on a
vehicle's roof (OffsetZ) following it; a dying target takes it along. TNT and timed charges die at the
end of their LifetimeUpdate and their slow death fires the charge weapon; Burton's no-target
button detonates every remote charge. A booby trap marks its structure BOOBY_TRAPPED and goes off
(GeometryBasedDamageWeapon, radii grown by the structure's bounding circle, every object in range)
when the structure dies, is entered, or an enemy starts capturing or charging it. Its
GeometryBasedDamageFX plays at the structure with the grown secondary radius as the callers
radius of its UseCallersRadius particles (`abilities::charges`). A charge list
holds at most MaxSpecialObjects, one per target and none on a target of the other charge kind;
remote charges vanish with Burton. Laser-guided missiles (enemy vehicles only, aborted on a
structure or hidden target and beyond AbilityAbortRange) lock the SECONDARY weapon temporarily and
attack the target on every 500 ms pulse; leaving the ability locks PRIMARY. Move, attack-move,
attack, enter, evacuate and hack orders release temporary locks first; guard and stop orders
keep them, so a stopped or guarding Jarmen Kell still snipes drivers
(`abilities::guarding_jarmen_kell_keeps_his_vehicle_snipe`). Leaving AI_HUNT releases them too. LoseStealthOnTrigger and PreTriggerUnstealthTime reveal the unit
for its StealthDelay.

The Helix's napalm bomb (a position or a structure/vehicle) flies the Helix over the spot, and its
PersistenceRequiresRecharge pulse drops a NapalmBomb from the Helix whenever the power has
recharged (every ten seconds) until it gets another order; the bomb falls and its HeightDieUpdate and
death weapon do the damage.

The Missile Defender's laser-guided missiles and the hacks (Hacker, Black Lotus capture, vehicle
and cash hacks) create their SpecialObject when preparation starts (LaserBeam,
BinaryDataStream) as a logic object and init its laser (`SpecialAbilityUpdate::initLaser`):
from SpecialObjectAttachToBone (the client follows the owner's bone) to the target's center.
The laser-guided and vehicle-hack lasers re-init to a moving target every preparation frame.
The objects go when preparation ends (`endPreparation`), or with the ability's exit; the
game client draws them with their W3DLaserDraw and LaserUpdate systems while they exist
(`particles::special::tests::stock_hacker_draws_his_data_stream_while_hacking`).

What the player sees and hears: the unit shows UNPACKING while unpacking, RAISING_FLAG through an
infantry capture's preparation, FIRING_A while a hack types, and PACKING while packing; each clears
when its time ends or the ability stops, and the animation is stretched to that time
(`setAnimationCompletionTime`; inside a transition toward a plain state the time splits by
the two clips' natural durations, `draw_state::tests::completion_time_splits_over_a_transition`). UnpackSound, PackSound, TriggerSound and PrepSoundLoop (for the
whole preparation) play at the unit; the stock Ranger names none of them. A successful pack plays
VoiceTaskComplete (the Black Lotus's own completion voices). With DoCaptureFX the target flashes in
the capturer's house color, saturated by SelectionFlashSaturationFactor (`flashAsSelected`, added
to its lights and fading over four frames), with the DefectorTimerTickSound; the flashes speed up
as the preparation runs out. When an infantry or Black Lotus capture starts, the local victim hears
EVA BuildingBeingStolen. The Black Lotus's cash theft moves up to 1000 of the victim
owner's money (counted as earned) with the green GUI:AddCash above her, the red
GUI:LoseCash above the target and EVA CashStolen for the victim
(`ingame::tests::stock_lotus_cash_steal_floats_green_and_red_text`). Any capture or hack started against the local player plays
an infiltration radar event, `RADAR:Infiltration` and RadarNotifyInfiltrationSound
(`tryInfiltrationEvent`), and a finished capture plays EVA BuildingStolen. Every
`Object::defect` (captures, car bombs, defecting drones and parked aircraft) between
playable sides (PlayerTemplate PlayableSide) raises the infiltration event again against
the old owner for an object on the radar, plays VoiceDefect and flashes the object with
DefectorTimerTickSound. A finished capture defects for one frame
(ObjectDefectionHelper): the next frame the still-undetected defector flashes white
with DefectorTimerDingSound. Every defect then kicks a container's riders out unless it is a tunnel or an Overlord without a
bunker, defects the airfield's parked aircraft (see [AIRCRAFT](AIRCRAFT.md)) and hands the
structure's own mines to the new owner (synthetic
`railed::tests::a_captured_transport_kicks_out_its_riders`).

The flee never heads back toward one of the unit's own mines. If its owner has a
KINDOF_MINE object within the flee range of the goal (Burton's and the Tank Hunter's
charges, China's mines), the unit flees the flee range straight away from the closest
one instead (`abilities::burton_flees_away_from_his_own_charge`).

A planted charge plays its StickyBombCreated sound, then UnitBombPing every second
(`StickyBombUpdate::m_nextPingFrame`). A timed charge's pings land on the whole seconds
before it blows; a remote charge pings from a second after planting
(`abilities::planted_charges_ping_their_countdown`).

`isObjectShroudedForAction` refuses a human player's non-script enter, hijack, car bomb,
sabotage and object-targeted special power (capture, hacks) against a target that is
fogged or shrouded to that player (no cell it touches is clear): `canEnterObject` in
`privateEnter` and every AIEnterState frame, `canDoSpecialPowerAtObject` in
`groupDoSpecialPowerAtObject`, and the game client's context commands
(`fog::infantry_cannot_enter_a_building_in_the_shroud`). `canGetRepairedAt`,
`canGetHealedAt`, `canRepairObject` and `canResumeConstructionOf` test it too, for
the order's source (a dozer's own repair scan and repair upkeep are CMD_FROM_AI).

### Sabotage

The Saboteur's `Sabotage*CrateCollide` modules (BuildingPickup) run when he touches the
enemy building he was sent into (`enter`, or a script's SABOTAGE_BUILDING hunt: the goal
object test of `executeCrateBehavior`). Every valid module runs, then he is spent. A
power plant (FS_POWER) leaves its owner with no production for SabotagePowerDuration
(`Energy::m_powerSabotagedTillFrame`: build times slow down, the power scripts and the
AI see no power, and every energy change browns out until the frame after it). A
command center or superweapon restarts each special power's recharge. A supply center
moves up to StealCashAmount to the Saboteur's owner (counted as earned, with the green
`GUI:AddCash` above the Saboteur and the red `GUI:LoseCash` above the center). A barracks, war factory or airfield (not a carrier) is hacked for
SabotageDuration. An Internet Center and its hackers are hacked, and each of the owner's
Internet Centers loses its spy vision until then (`setDisabledUntilFrame`). A fake
building takes unresistable damage of its maximum health (DETONATED). The victim flashes
and plays MiscAudio SabotageShutDownBuilding, SabotageResetTimeBuilding or
MoneyWithdrawSound, and the local victim hears RadarNotifyInfiltrationSound and EVA
BuildingSabotaged (CashStolen after a theft). Evidence `abilities::gla_saboteurs`. Not
ported: the unused SabotageSupplyDropzoneCrateCollide.

### Hijacking and car bombs

The Terrorist's `ConvertToCarBombCrateCollide` and the Hijacker's
`ConvertToHijackedVehicleCrateCollide` use the same collide path and goal test. The base
test refuses only the neutral player's objects (`isNeutralControlled`), so civilian
cars qualify. A car bomb needs a vehicle (not an aircraft or boat, not a car bomb yet)
whose CARBOMB weapon set best matches and is not in use. A booby trap on it goes off
first and cancels the conversion if either dies. Otherwise the vehicle takes the
CARBOMB set and defects to the Terrorist's player (`Object::defect` with no detection
time: production refunded, AI idle, VoiceDefect, the flash and DefectorTimerTickSound).
Before defecting it plays the module's FXList (FX_MakeCarBombSuccess) on the car. It
also takes his map name, vision range, shroud range and veterancy level, and he is
spent. A changed vision range scales the AI's mood and guard ranges with it, keeping
their guard modifiers (`AI::getAdjustedVisionRangeForObject`).

A Hijacker takes an enemy ground vehicle: not IMMUNE_TO_CAPTURE, a drone or one already
hijacked, and a transport only when empty. It joins his player (`setTeam`), idles and
drops its dozer tasks. HijackDriver plays, the local victim hears EVA VehicleStolen, and
both take the higher veterancy level. Without an EjectPilotDie he is spent. Otherwise
`HijackerUpdate` keeps him held inside the vehicle, out of the partition and pathfinder
and hidden, following it and its level. The vehicle gets his shroud range. Once it is
gone he steps out where it last was, idle, in his ParachuteName container if it was
airborne. Evidence `abilities::gla_car_bomb_and_hijacker` and local integration
`installed_team_preparation::stock_car_bomb_takes_the_terrorists_vision_and_plays_its_fx`.
The radar's remove and re-add needs nothing here: the radar reads each owner every
frame.

### Angry Mob

The nexus's SpawnBehavior (AggregateHealth) spawns the members. Each frame
`computeAggregateStates` gives the nexus and its members the highest veterancy level
among them, and sets the nexus's health to the members' share of SpawnNumber full-health
members (ImmortalBody: at least one hit point). AIGroup passes a group's attack, attack
position and stop orders to the slaves of a spawner without SlavesHaveFreeWill
(`orderSlavesToAttackTarget` as a forced attack, `orderSlavesToAttackPosition`,
`orderSlavesToGoIdle`).

`MobMemberSlavedUpdate` decides every 16th frame. Its first wait is drawn at creation.
- **Strayed beyond MustCatchUpRadius:** if the nexus moves, the member takes SET_WANDER
  when ahead of it, SET_PANIC when behind, and heads for the nexus's goal unless its own
  goal is within five cells of it. If the nexus is still, the member panics back to it.
  Beyond three radii a crisis counter runs: past a third of CatchUpCrisisBailTime it
  heads straight for the nexus, past all of it the member dies.
- **Moving together:** one draw in eleven each picks WANDER, PANIC or NORMAL.
- **Standing:** a stopped nexus stops it. Otherwise the member may take its own mood
  target, within the Squirrelliness share of self-tasking members (`maySpawnSelfTaskAI`,
  only after the nexus's own AI chose its last command). Failing that it attacks the
  nexus's last victim.
- **No nexus left:** the member dies.

Members exit by budding (ExitByBudding), paced by the nexus's own
QueueProductionExitUpdate: its InitialBurst exits at once, then one per ExitDelay. While
SpawnBehavior's InitialBurst lasts, a nexus trained at a structure sends the member out
of that structure's door. Otherwise the member appears on the member nearest the nexus
(2D), or on the nexus without one, and moves off that spot. Every due spawn of a
map-placed nexus is due at once (`m_replacementTimes` stores `runtimeProduced`), so
only the exit pacing spreads it out. `onSlaverDamage` makes members go prone only
through a ProneUpdate, which no stock member has.

The mob selects as one. When the owner has any member selected,
`computeAggregateStates` adds the other members and the nexus to the selection. A
pointed-at member's hint and health bar are its nexus's. A selection of one nexus and
its IGNORED_IN_GUI members shows the nexus's command set (`evaluateSoloNexus`). Other
multi-selections leave members out.

Evidence `abilities::gla_angry_mob_follows_and_attacks`,
`abilities::gla_angry_mob_buds_members_after_its_burst` and
`input::tests::stock_angry_mob_selects_together_as_its_nexus`.

### Weapon cooldown OCLs

`FireOCLAfterWeaponCooldownUpdate` watches one WeaponSlot every frame. The Toxin
Tractor's spray uses it to leave a poison field. A frame counts as valid when that slot
is the current weapon and `testUpgradeConditions` passes on the object's and player's
upgrades. Its upgrade mux differs from an upgrade module's: a module with only
ConflictsWith holds until a conflict completes. Upgrade_Veterancy_HEROIC switches the
tractor to the stronger field.

- **Counting:** each valid frame after a shot adds one (the first records the start
  frame).
- **Run ends:** a valid frame on which the weapon could have fired but did not runs the
  OCL once MinShotsToCreateOCL shots are counted. So does the slot ceasing to be current
  while the upgrades still allow it.
- **Lifetime:** OCLLifetimePerSecond milliseconds per second since the start, capped at
  OCLLifetimeMaxCap. It replaces the created objects' LifetimeUpdate range
  (`doStuffToObj`'s lifetimeFrames).

A change of validity resets the count. Evidence
`abilities::gla_toxin_tractor_leaves_a_poison_field`.

### Battle Bus

UndeadBody's `startSecondLife` runs after the hit is taken, including its damage
modules and fear roll. It draws the usual weighted roll among the applicable
slow-death modules, with no overkill since the hit is clipped to the health left. A
plain SlowDeathBehavior picked here is a boundary. A BattleBusSlowDeathBehavior
picked here begins the first death:
- **The throw:** FXStartUndeath and OCLStartUndeath, the AI idles, acceleration
  cleared and the 2D velocity scrubbed. `applyShock` adds ThrowForce upward, less
  ShockResistance. `applyRandomRotation` turns bouncing on and adds the Shock maxima
  times integer draws of -1, 0 or 1 (`GameLogicRandomValue`), unless the unit sticks
  to the ground.
- **Passengers:** they take PercentDamageToPassengers of their maximum health
  (`processDamageToContained`).
- **Landing:** from ten frames on, the first frame not above the terrain lands it.
  FXHitGround and OCLHitGround run, SECOND_LIFE is set, the AI idles, physics stops
  and the bus is held (DISABLED_HELD).
- **Empty hulk:** every 15 frames a hulk with EmptyHulkDestructionDelay checks its
  passengers. Empty, it starts the delay; refilled, it clears it. Once the delay has
  passed it is killed with PENALTY damage and an EXTRA_4 death, which its own
  DeathTypes exclude.

A real death ends the first death and is the ordinary slow death. Evidence
`abilities::gla_battle_bus_second_life`.

### Demo traps

`DemoTrapUpdate` uses the trap's weapon slot as its mode. At creation it takes the
VETERAN weapon set and temporarily locks DefaultProximityMode's slot (proximity or
manual). The SWITCH_WEAPON buttons lock another slot. The update runs every frame:
- **Detonation slot locked:** the trap goes off at once.
- **Manual slot locked:** it waits.
- **Proximity slot locked:** every ScanRate frames it scans TriggerDetonationRange
  (2D) and goes off for any living, uncontained enemy on the ground that is not of
  an IgnoreTargetTypes kind. A dozer attacking with a DISARM weapon does not set it
  off. Without AutoDetonationWithFriendsInvolved, a friend in range ends the scan.

Going off fires the DetonationWeapon (when built and unsold), then kills the trap.
With DetonateWhenKilled, a trap killed any other way goes off too. The stock trap has
no DetonationWeapon: its SlowDeathBehavior's FINAL weapon does the blast. A slot counts
for the lock when it holds any weapon (`m_weapons[slot]`), the trap's DummyWeapon too.
Evidence `abilities::gla_demo_traps`.

## Deploying units

`DeployStyleAIUpdate` (Nuke Cannon, Sentry Drone) runs before the AI every frame (it never sleeps):
an attack whose victim or position (`getCurrentVictimPos`) is within range, or a unit idling in
guard (`isInGuardIdleState`), starts DEPLOY (UnpackTime, condition UNPACKING), and a path while
deployed starts UNDEPLOY (PackTime, PACKING); either reverses mid-way keeping its progress. With
TurretsMustCenterBeforePacking and a turret on the current weapon, a deployed unit ordered to move
first recenters the turret (ALIGNING_TURRETS, still DEPLOYED) and packs once it rests in its
natural position; a new attack in range redeploys at once. While (un)packing or aligning, the AI
holds the temporary AI_BUSY state (the turret goes on updating) and the locomotor goal is cleared.
With TurretsFunctionOnlyWhenDeployed the weapon is chosen but cannot fire until READY_TO_ATTACK.
`combat::sentry_drone_deploys_to_guard_and_fire_at_the_ground` covers guarding, a ground attack
and packing. With ManualDeployAnimations (the Nuke Cannon) the MANUAL UNPACKING and
PACKING clips are posed by progress (`Drawable::setAnimationFrame`): unpacking shows
PackTime minus the frames left, packing the frames left, so a reversal runs the clip
back from the same pose (`combat::nuke_cannon_poses_its_unpacking_by_progress`).

## Weapon coverage

Every template keeps all of its WeaponSets and ArmorSets in INI order, each with its
`Conditions` bits (the last line; NONE or none is the empty mask). Each object holds its
WeaponSetFlags and its body's ArmorSetFlags; setting or clearing a flag reselects the set
with `SparseMatchFinder::findBestInfoSlow` (most matching bits, then fewest bits the flags
lack, then the first set). A different weapon set starts its weapons with full clips
(`WeaponSet::updateWeaponSet`, below); an armor set takes effect at once. Health comes from the
body module alone, and `Armor = None` (or no ArmorSet) passes damage unadjusted.

A set holds its PRIMARY, SECONDARY and TERTIARY weapons (`WeaponTemplateSet::m_template`).
Its lead slot, PRIMARY or else the first named slot (the Battle Bus's SECONDARY, a
Demolition unit's TERTIARY suicide), always fires and is the current slot of a new set;
another named slot fires when its weapon is in the ported subset and deals primary or
secondary damage, else it only takes part in weapon choice. Weapons start from the `WeaponTemplate` constructor: zero damage (the Scud
Storm's missile does the harm), a zero AttackRange (`DummyWeapon`) and ANTI_GROUND, with
ranges up to the stock 1,000,000 sentinels. A set outside the ported subset loads without
weapons, records a `weapon set:` boundary when an object selects it, and appears in
`rgenerals-cli sim factory --json`'s `definition_failures` (the same for `armor set:`); the stock
report lists none. Weapons without a projectile
that have a damage radius or SUICIDE go through `fire_blast`, `dealDamageInternal`'s direct path,
at the victim or (`DamageDealtAtSelfPosition`) the shooter; a non-primary slot may have
PrimaryDamage 0 (the Toxin Tractor's sprayer); a named victim always takes the primary
damage, and a blast whose source no longer exists filters no victim by relationship. A
weapon without a projectile or laser (`LaserName`) whose `WeaponSpeed` takes a frame or more
to cross the 3D distance to its aim deals its damage that many frames later (the ceiling;
`WeaponStore::setDelayedDamage`, dealt after `processDestroyList`), at its victim's
current position while the victim exists: the Humvee gun, for one
(`combat::humvee_bullets_take_time_to_land`). A laser with `ScatterRadius` or (at infantry)
`ScatterRadiusVsInfantry` draws a miss distance and angle: past its damage radius the beam
burns the ground at that point instead of naming the victim (the Laser General's tanks).
Their guns' MinTargetPitch/MaxTargetPitch also hold (`isWithinTargetPitch` limits every
pitch-limited weapon, not only projectiles).
`DelayBetweenShots` ranges draw per shot; `ProjectileDetonationOCL` runs when the shell
detonates; `AutoReloadsClip = NO` never refills. `ImmortalBody`, `HighlanderBody` and `UndeadBody`
(the killing blow starts the second life at full `SecondLifeMaxHealth`, sets ARMORSET_SECOND_LIFE
and rolls a slow death, [Battle Bus](#battle-bus))
bound damage in `hit`. `HiveStructureBody` (`attemptDamage`) passes a
`PropagateDamageTypesToSlavesWhenExisting` hit from an existing shooter to the slave
(SpawnBehavior order), else the rider, closest to it in 2D; with none, a
`SwallowDamageTypesIfSlavesNotExisting` type deals nothing and the shot still counts. Both lists
read as `INI::parseDamageTypeFlags` (each line starts from ALL; NONE clears and continues);
`combat::stinger_site_passes_rifle_fire_to_its_soldiers` covers a Stinger Site. `Turret` and
`AltTurret` give the AI TURRET_MAIN and TURRET_ALT (`m_turretAI`): each takes the attack target
when it controls the current slot and runs its own idle scan, and a block without
TurretTurnRate turns at DEFAULT_TURN_RATE with no controlled slots unless listed
(`combat::turret_without_a_turn_rate_aims_at_the_default_rate`); turrets accept
`NaturalTurretAngle` and `FiresWhileTurning`; the Strategy Center's gun fires only under
Bombardment.
`Object::preFireCurrentWeapon` starts pre-attack only when the next shot is at most
one frame away, preserving the clip reload before the next wind-up. The local
stock-data `combat::tomahawk_structure_attack` test covers the attack path; the
headless [missile visibility check](MODELS.md#condition-models)
also checks the seven-second reload against the live ammo counter.

An unturreted weapon winds up its `PreAttackDelay` when `AIAttackFireWeaponState` enters
(`preFireCurrentWeapon`); leaving the state cancels the wind-up (`combat::burton_knife_attack`).
`ScatterTarget` offsets, scaled by `ScatterTargetScalar`, are drawn at random without
replacement per clip and turn each shot into a ground shot at the offset
(`Weapon::privateFireWeapon`, `rebuildScatterTargets`);
`combat::comanche_rocket_pods_spread_over_their_scatter_pattern` covers the rocket pods.
A turret whose weapon fired within three frames aims alternately at either side of its
target by `TurretFireAngleSweep`, at `TurretSweepSpeedModifier` times its turn rate, and
counts as aligned within the sweep (`TurretAIAimTurretState`; synthetic
`turret::tests::a_firing_turret_sweeps_across_its_target`, as no USA unit sweeps).

The alt turret's drawn pose is in [MODELS](MODELS.md).
