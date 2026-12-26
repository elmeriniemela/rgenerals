# Object and module foundation

Scenarios are schema-2 object worlds on `rgenerals_sim::objects::World`.

## Object factory

`rgenerals-scenario` `factory.rs` builds simulation templates from the stock catalog
([DEFINITIONS](DEFINITIONS.md)) in `Object::Object` order:
- **Helpers come first:** SMC; status and subdual damage unless there is an
  `InactiveBody`; repulsor when AIData enables it and the object is
  `CAN_BE_REPULSED`; defection unless the object is shrubbery; weapon status,
  firing tracker and temp weapon bonus when a weapon slot names an existing
  weapon.
- **Then every template behavior**, including those copied from
  `DefaultThingTemplate`.

`World` applies `newObject`'s `BuildVariations` draw, `allocateObjectID` (or an
explicit setup ID, which advances the allocator), each constructor's effects as
modules are created, and then `registerObject`.

Constructor effects are ported literally for the 45 behavior classes that the
generator detects calling `setWakeFrame`, `GameLogicRandomValue[Real]`,
`GameClientRandomValueReal` or `calcSleepDelay` directly. Each wake packs the
`getUpdatePhase()` that is virtual-dispatched inside that constructor. For
example, `FiringTracker` keeps NORMAL from `ObjectHelper` because its own
FOREVER wake is a no-op. A unit test fails if a generated constructor class has
no port.

Every ported module is its own factory-built `ModuleData` variant; the world dispatches
on the variant, never on a module name. `ActiveBody` takes health from its own data and
`AIUpdateInterface` runs the idle/move/attack/dead outer states. Attacks use the object's
current [weapon set](ATTACK.md#weapon-coverage); without one the attack records a boundary and
returns idle. Physics,
production, dock, lifetime, firing-tracker, parking, healing-search, inactive-body and
assisted-targeting variants carry only their tag. Detached one-shot SpawnBehavior
carries its spawn template and uses the supply center exit ([PRODUCTION](PRODUCTION.md)). Their data still comes from host
tables per template, and they idle like stubs in worlds without their system.
Three variants stand for modules without their own port:
- `Delegated`: a world system ports the module from the template's data. These are
  the OCL, cleanup-area, spy-vision and SpecialAbility special powers,
  `SpecialPowerCreate`, the default and supply-center production exits, supply
  warehouse and center registration (the dock hub), `DeliverPayloadAIUpdate`,
  `ParachuteContain`, `SquishCollide` and
  `SubdualDamageHelper` (ActiveBody heals subdual damage) and `ObjectDefectionHelper`
  (`Object::defect` and `goInvulnerable` keep the object's defection timer). The factory's `DELEGATED`
  list is the only place that names them; it gives each a `Delegate` role, and the
  world reads the variant and role, never the name.
- `ClientOnly`: the original effects are client FX, particles or drawable model
  conditions only (`KeepObjectDie`, `TransitionDamageFX` and
  `BoneFXUpdate`/`BoneFXDamage` without OCLs, `RadarUpdate`, `PreorderCreate`,
  `ObjectWeaponStatusHelper`, `ObjectSMCHelper`).
- `Stub`: every other module.

A stub or delegated module is constructed and registered like the original. When
it updates, it does nothing and sleeps forever, so heap order matches the
original only until the first such update. A stub records the boundary
`module: <Name> is not ported` once per module name and world, when the original
module would first act: when its update runs, or, for a module without an update
(create, collide, contain, damage, special power), when its object is created.
`play` tests with `allowed_boundaries` therefore list every stub they reach. AI creation enters idle
and consumes the original offset draw, including stub AI subclasses. Not ported:
- effects reached through other calls and general `onCreate`;
- client Drawable construction (e.g. `W3DPoliceCarDraw`'s client random draw);
- upgrades given in constructors.

`rgenerals-cli sim factory` creates all 2,115 stock templates in one world
and reports ported and stub counts per module type; delegated and client-only
modules count as ported.

Objects have IDs with O(1) lookup, fixed positions, template references, module
data and condition inputs. The scenario's creation order determines module
registration order. Scheduler handles resolve to `{object, slot}` independently
of heap position. Each update returns its own sleep. The outer AI combines
state-machine sleep with the stationary locomotor sleep; full locomotor,
path/turret and broader mood providers remain open. Idle acquisition is scoped
in [ATTACK](ATTACK.md#idle-acquisition-and-return-fire). Synthetic diagnostic sleep modules
test multiple updates per object and heap reordering.

Range, weapon/body arithmetic, attack state and scheduling run together. Damage
uses the target's projected armor and maximum health (coefficient 1.0 for targets
outside that projection). Health zero does not remove the object's modules.
SlowDeathBehavior marks the AI dead; the next scheduled AI update enters and locks
AI_DEAD after running its existing state. Die modules run in behavior order under
their DieMux filters (see the death sections below; kill experience is in
[UPGRADES](UPGRADES.md)). Destruction unregisters updates and leaves an object-table
tombstone without changing other IDs or module handles; IDs are never reused, as in
the original.

Attack callbacks receive a world/ID provider, resolving live target life, range
and weapon readiness. Scenario `aim_inputs` are an explicit synthetic provider
until original facing/locomotor providers are ported. Out-of-range attacks fail
without approaching. State definitions are shared immutable allocations; engage
resets per-object runtime state without rebuilding the graph.

## Templates and presentation

Both hosts use the factory templates. Each template's weapon and armor sets supply
the attack subset's weapon, armor and range data; weapon bonuses are in
[UPGRADES](UPGRADES.md#weapon-bonuses).

Templates keep ObjectReskin's original, so `ThingTemplate::isEquivalentTo` holds for
the same template, a reskin and its original, two reskins of one original, and a
build variation and its parent (every Technical chassis, the angry mob's reskins).
The original's equivalent-template users follow it: countObjectsByThingTemplate
(production prerequisites, script unit counts, auto-reinforcing teams),
PartitionFilterThing (the move-towards-nearest and command-button-on-nearest script
actions), NOT_SIMILAR splash and the matching selections. Map object overrides
(`getFinalOverride`) are not modeled. Synthetic `equivalence_tests`.

A world loads the templates its objects, teams, scripts and starts can reach,
not every template as the original does. Skirmish starts and, in a single player
game, the map's objects and team units add everything their command sets build,
followed through the produced units' own command sets, so a mission's dozer and
factories offer their whole tech tree.

Scenario objects may select module tags (helpers are always created); such a
privileged selection does not claim a complete stock Ranger. The factory check
creates every stock template with its full module list.

Objects expose attacking/aiming/firing and per-slot weapon conditions from
`Object::adjustModelConditionForWeaponStatus`: only the current slot reports; a
shot this frame is FIRING, a non-attacking object is NONE, otherwise
`Weapon::getStatus` maps to PREATTACK, BETWEEN or RELOADING, and a ready burst
weapon that is aiming or firing stays BETWEEN. Pre-attack delays are per slot,
and the remaining pre-attack frames are published for the client loop duration. The
bounded DYING preview uses the first ONCE clip; see the lifecycle scope below.
Client tracks consume those inputs;
no animation clock, skinning, graphics, asset I/O or timing enters the core.

Normal skinning reuses transform, channel-index, position, normal and actor upload
buffers, skips unchanged samples and serializes no expanded byte arrays. Decoded source geometry,
mutable pose workspaces and GPU upload layouts remain distinct representations;
this is not a claim of one physical copy of all mesh data.

## Evidence and commands

Synthetic tests cover multiple objects/modules, returned sleeps, heap reordering,
health zero versus destruction, different target armor, unaligned/outside-range
inputs, invalid templates and condition continuity during reload. Command tests
cover creation draws, selections/ownership, move/stop, idle after a kill,
SlowDeath marking/locking and dead-unit order refusal. Template tests
load two named objects through one catalog and reject the unknown `ChildObject` block.
Reusable sampling retains buffer addresses and matches a fresh sample. Concurrent BIG
reads exercise retained archive handles with synchronized seek/read cursors.

Evidence is synthetic/source-derived/local integration,
**not stock-executable verification or full original AI/module/draw parity**.

The checksum schema `rgenerals-object-world-state-v4` (spatial/physics/locomotor/movement
variants v2) is a diagnostic binary word CRC, not retail snapshot compatibility.
It covers configuration, module identities, scheduler, RNG, objects, messages,
selections/group IDs, outer AI, skirmish economy queues/timers, authored team instances/condition copies,
one-shot spawn state and slow-death
runtime; presentation is excluded.
Checks assert
fixture behavior, events, states and determinism, not checksum values.

## One world

Scenarios carry no system switches. Every terrain scenario enables partition, physics,
movement, construction, supply, veterancy, upgrades, production and (for projectile
weapons or transports) collision for every loaded template, map units included.
Players without a `construction` table start with no money. `victory` stays a
game rule. Awake
`ProductionUpdate` modules on Rangers, Humvees and Ambulances (object upgrades) take
their place in the update order, so outcomes that depended on the old order were
re-baselined.

## Skirmish start

A scenario's `skirmish` table is the lobby ([GAME](GAME.md#game-shell) writes one):
starting cash, the superweapon limit and, per slot, a player, the human's name, a
PlayerTemplate, a 1-based start position, a `MultiplayerColor` and a team. An absent
template, start or color is Random: `lobby::resolve` follows
`populateRandomSideAndColor` and `populateRandomStartPosition` with the scenario seed
(teammates start near their team's first position, others farthest from the taken
ones). Equal teams are allies (`startNewGame`), and with two or more teams
MultiplayerScripts.scb's first list joins the neutral side's scripts. Each slot's color
recolors its models. The superweapon limit makes `DeterminedBySuperweaponRestriction`
templates one at a time, counting `MaxSimultaneousLinkKey` siblings together
(`Player::canBuildMoreOfType`). As `placeNetworkBuildingsForPlayer` /
`placeObjectAtPosition` do, the StartingBuilding is created on `Player_N_Start` (ground
height, PlacementViewAngle) and each set StartingUnit0..9 goes to `findPositionAround`
the `Player_N_Rally` waypoint, else half the building's bounding-sphere radius south
of it (0.7 to 1.3 radii); a mobile unit takes its adjusted pathfinder destination. A
unit with no position is skipped. Money is the template's StartMoney, else the lobby
cash (Player::init). Objects are placed after the map objects, once movement and
construction exist; the building's power counts at once. Their `onBuildComplete`
effects (special powers, supply centers, granted upgrades, weapon locks) run as the
host enables those systems; player stats are a boundary. Tournament Desert has no rally
waypoints. Evidence: `skirmish::skirmish_start` checks the start objects; the playable
skirmish is a game against the stock-script USA AI ([SCRIPTS](SCRIPTS.md#skirmish-ai-base-building));
`lobby::tests` cover the random choices (source-derived).

## Message and frame loop

Commands are recorded GameMessages, dispatched before the update heap at their
frame. `MSG_CREATE_SELECTED_GROUP` maintains each player's selection;
`MSG_DO_ATTACK_OBJECT`, `MSG_DO_MOVE_TO` and `MSG_DO_STOP` route through temporary
AIGroups into the private AI commands. Attack members sort near to far; an
opposing-owned selected member voids the order. Commands clear goals/state,
enter the requested state and wake the AI. Dead/locked AIs and player commands
to a ForbidPlayerCommands AI are refused. A player stop of a CAN_STEALTH unit that
is neither stealthed nor detected and may not acquire while stealthed delays its next
mood check by StealthDelay plus a 0..30 frame draw (groupIdle); spawn slaves are not
stopped with their master.

AI_IDLE enters with the original 0..60 offset draw and mood reset; target
acquisition follows the subset in [ATTACK](ATTACK.md#idle-acquisition-and-return-fire). AI_MOVE_TO keeps its goal but holds position at the
locomotor/pathfinder boundary. AI_ATTACK_OBJECT wraps the child aim/fire machine,
returns idle after a kill or a child-machine failure.
[ATTACK](ATTACK.md) describes the original state path. Boundary notes are diagnostic
and excluded from checksums. CLI/game client headless reports compare AI and selection
state at every tick as well as checksums, conditions and pose preparation. The HUD
shows commands, AI badges and reached boundaries; it claims no original UI parity.

## Map objects

Scenarios with `"map_objects": true` (terrain required) spawn the map's ObjectsList
before their own objects, following GameLogic::startNewGame for a new game:
road/bridge-flagged pieces and entries without a ThingTemplate are skipped,
`handleNameChange` renames apply, landmark bridges and wall pieces are created first on
the neutral team ([TERRAIN](TERRAIN.md#bridges), [walls](TERRAIN.md#walls)); SHRUBBERY
is skipped with trees off; optimized trees, PROP and, when forced to props,
CLEARED_BY_BUILD fluff stay client-side, and every other entry is created in file order on
`validateTeam(originalOwner)` (an obsolete map's missing owner reads as the empty
name, so the neutral team) at map XY with Z plus ground height and the normalized
angle. Map sides become players 1000 + side index; a skirmish validates against its own
teams ([SCRIPTS](SCRIPTS.md#players-and-teams)). The ported property subset is
`objectInitialHealth` (setInitialHealth: that percentage of the body's InitialHealth),
then `objectVeterancy` (setVeterancyLevel of a trainable object),
`objectIndestructible` (ActiveBody rejects damage and healing),
`objectEnabled`/`objectPowered` (script disable bits),
`objectUnsellable`/`objectTargetable` (selling and neutral targeting), `objectSelectable`
(setSelectable: `m_isSelectable`, which otherwise is the template's SELECTABLE; group
selection and the game client's picking read `isSelectable`), `objectAggressiveness`
(setAttitude after creation: Tournament Desert's civilian vehicles sleep,
`skirmish::skirmish_start`), and, before the initial health, `objectMaxHPs`
(setMaxHealth: the maximum and InitialHealth, the current health clipped to it),
`objectRecruitableAI`, `objectStoppingDistance` (at least 0.5), `objectVisualRange`
(script sighting and the mood's vision ranges), `objectShroudClearingDistance` and
`objectGrantUpgrade0..` (giveUpgrade onto the object's own mask). Evidence:
source-derived `body::tests`.
`onBuildComplete` runs as for start objects, and enabling teams runs `setActive` on each
placed object's team. TeamFactory creates other singletons inactive: only the players'
default teams (`setDefaultTeam`) start active, so scripts cannot name an unused one. Every created object goes through `addObjectToPathfindMap` in
creation order, so immobile structures become Pathfinder obstacles
([PATHFINDING](PATHFINDING.md#route-search)); destruction removes them. Map units
move and occupy pathfinder cells like scenario units. Unknown owner teams fall back to
the neutral default team. Skirmish side relationships follow
[SCRIPTS](SCRIPTS.md#players-and-teams). A multiplayer game keeps trees on and forces
fluff to props; a `map_sides` game takes `"map_props": {"trees", "fluff_to_props"}`,
which the game client derives from the detail settings (props, and fluff as logic objects
at High or at Custom with shadow volumes). Local integration:
`installed_team_preparation::shell_map_props_follow_the_detail_level`. A standalone
map-object world without `map_sides` refuses allies/enemies strings and keeps map players neutral to every
other player.
Source-derived synthetic evidence: `objects::map_script_disables_and_indestructible_body_survive_restore`.

Tournament Desert spawns 142 of 784 entries (138 civilian, 4 neutral) before the
scenario Ranger (ID 143 in `movement::ranger_move_map`); 32 structures mark 1,329 obstacle cells. The G overlay paints footprint cells magenta.

## Infantry death lifecycle

ActiveBody's positive-to-zero transition dispatches the applicable SlowDeath
modules in behavior order. DieMux filters death/veterancy/status inputs; the
current weapon path supplies NORMAL, REGULAR and no status bits. The original
DeathTypes/VeterancyLevels parsers start each line at ALL and continue after NONE.
Weighted selection, integer overkill, sink/destruction variance and midpoint draws,
and phase FX choice draws follow the source, including one-entry choices; the chosen
FX list goes to the World's per-step `effects` (`doFXObj` at the object, oriented),
as do InstantDeathBehavior's FX choice and FXListDie's DeathFX (`OrientToObject`,
upgrade activation and conflicts as FireWeaponWhenDead).
At normal LOD speed the chosen module wakes, sinks with HELD physics,
runs midpoint/final choices and queues removal after partition update. A module with a
`FlingForce` (infantry killed EXPLODED) lifts the corpse to at least 1 above the ground and
throws it with a random force (`calcRandomForce` of FlingForce/FlingPitch plus their
variances), falling and bouncing with 0.1 less friction and turned to the throw; its sink,
midpoint and destruction timers wait one frame per frame until it first touches the ground.
A held slave (a Stinger Site's soldier) is first freed from its master
(`SlavedUpdate::onSlaverDie`). The corpse shows EXPLODED_FLAILING in the air and
EXPLODED_BOUNCING once it lands. Evidence: `combat::rocket_killed_ranger_is_flung`. AI death
wakes the state machine, deselects the unit, clears weapon conditions and scrubs
infantry velocity. Destruction unregisters modules, partition, occupancy and goals.

Synthetic timing/draw/filter and lifecycle tests cover
this subset; `combat::ranger_move_attack` covers corpse removal.
Headless game client checks retain survivor tracks by ID and verify the first DYING
ONCE clip, its held final pose, sinking positions and removal against the shared
core. Random clip choice, FX and sounds are the [game client's](GAME.md); HLOD level
switching, which changes draw cost only, is not ported.

## AI state-machine construction draws

`AIUpdateInterface::onObjectCreated` builds an `AIStateMachine`. Its constructor makes the
`AI_ATTACK_MOVE_TO` and the two `AI_ATTACKFOLLOW_WAYPOINT_PATH` states, each owning an
`AIAttackMoveStateMachine` whose `initDefaultState` enters its idle state (one logic draw
of 0..`IDLE_COUNTDOWN_DELAY` each); then the main machine enters `AI_IDLE` (a fourth draw).
Every AI-bearing object therefore consumes four draws at creation (`ai::NESTED_IDLE_MACHINES`).

## Sleepy-update scheduler

The original resident update heap orders every module update in the object world.

### Implemented source behavior

`rgenerals-sim::scheduler` owns stable module slots, packed priorities, heap indices,
resident heap order and the current update handle. Priorities use unsigned
`(min(frame, 0x3fffffff) << 2) | phase`; Initial, Physics, Normal and Final phases
are ordered before comparing equal-frame modules. Constructor priority is zero;
registration replaces a zero next-frame with `max(now, 1)` and packs its phase.
There is no actor-ID or insertion-sequence tie breaker. Equal parent/child values
do not swap, and equal children select the left child. Arbitrary erase replaces
the entry with the last and rebalances upward then downward. Normal dispatch
keeps the module resident and rebalances the root after assigning its next frame.

Wake requests preserve original rules: unchanged wake frames do nothing; self-wakes
while updating are ignored in favor of the update return; at `now > 0`, requesting
`now + 1` for a module already due at `now` preserves that due update. Requests
during object setup can change an unregistered module's priority. `getWakeFrame`
returns a relative delay with minimum one; AI `wakeUpNow` requests one only when
that delay is greater than one. Unsigned frame addition wraps before saturation.
Signed 32-bit update returns of zero or less use the original release fallback
of one frame.

Commands run before module dispatch.

The scheduler enforces source debug preconditions with assertions for invalid
handles, duplicate registration, past wake requests and unsupported mutation
inside an update. Empty heap remake/pop are safe no-ops. Stepping near the terminal
frame horizon is not a supported scenario; scenarios remain bounded to a million
frames. No clock, I/O or instrumentation enters the core scheduler.

### Evidence and inspection

The heap/wake methods and the registration/reschedule fragments follow the source.
The original optimized child rebalance forms pointers beyond the vector bounds; Rust
uses safe indices with the same comparisons/swaps as the author's preserved
index-based alternative in that method. The object-world replay and clone tests and
the stock-data gameplay tests exercise the order; none is stock-executable
verification.

## Death effects and ObjectCreationLists

Destroyed vehicles now run `SlowDeathBehavior` to the end: INITIAL, MIDPOINT and FINAL
phases pick an FX, an `ObjectCreationList` and a weapon (fired as a temp weapon at the
object) with the original logic draws, the FINAL
phase destroys the wreck, and `CreateObject`/`CreateDebris` nuggets create real objects
(hulk, tumbling debris) that bounce, come to rest, die and sink. Evidence is
source-derived: tumbling physics follows PhysicsBehavior's update; lists and death
flow are stock-data gameplay tests. No stock executable was used. In `combat::crusader_duel` both Crusaders die at ticks 929/930; about 60 frames later each wreck is removed and
a hulk plus debris pieces appear (drawn yaw-only, see below), sinking and vanishing
over the next few seconds.

### Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Death flow | `Object::onDie` die modules, `SlowDeathBehavior::onDie/beginSlowDeath/update/doPhaseStuff` | `World::on_die`, `begin_slow_death`, `update_death`, `slow_death_phase` |
| Lists | `GenericObjectCreationNugget::parseObject/parseDebris/reallyCreate/doStuffToObj`, `calcRandomForce` | `ocl.rs`, `objects/ocl.rs`, scenario `ocl.rs` |
| Wreck impulse | `ApplyRandomForceNugget::parse/create` | scenario `ocl::load`, `objects/ocl::create_nuggets` |
| Tumbling physics | `PhysicsBehavior::update/handleBounce/setAngles/applyYPRDamping`, `KillWhenRestingOnGround` | `physics.rs` |
| Structure death | `CreateObjectDie::onDie` (`CreationList`, die-mux exemptions); `BuildAssistant::clearRemovableForConstruction` | die-module arm of `on_die`; `construct` clears dead things |
| Kill | `Object::kill`, `LifetimeUpdate::update`, `InactiveBody::attemptDamage` | `World::kill_object`, `LifetimeUpdate` stub arm |
| Crates | `CreateCrateDie::onDie/testCreationChance/testVeterancyLevel/testKillerType/testKillerScience/createCrate` | `World::crate_die`, `create_crate` |
| Attack nugget | `AttackNugget::create` | `objects/ocl::ocl_attack` |

Quirks kept: `parseDebrisObjectNames` keeps only every other name; an inactive body's
0/0 overkill ratio converts to the x87 integer indefinite (probability weight 1);
the never-initialized `m_originalAllowBounce` is taken as false; `Object::kill` of a
live ActiveBody is the UNRESISTABLE health path with DamageInfo's m_kill, which takes all
remaining health whatever the armor (`hit_or_kill`). The body's damage scalar (Hold the
Line) never adjusts UNRESISTABLE damage
(`base::hold_the_line_does_not_save_killed_units`).

Structures run their `CreateObjectDie` lists the same way (a destroyed power plant spreads debris and, unless it was under construction, two Ranger survivors for a living player). FX and OCL choices draw as the original does; FX playback, sounds and particle systems
are client side and not ported. An uncontained OCL creation takes its
source's bridge layer (PreserveLayer, default on), so a hulk stays on a deck
(`combat::crusader_hulk_stays_on_the_bridge_deck`); ON_GROUND_ALIGNED places its
object on the highest layer at the spot, one above a deck. An OCL `LIKE_EXISTING` creation of an airborne source
may fall (`setAllowToFall`, cleared on its first landing); a `LIKE_EXISTING` structure
(the Sneak Attack) flattens the terrain under it, drops to the flattened height and is
added to the pathfind map. A `CreateObjectDie` with TransferPreviousHealth gives the
first object its list created the dying body's subdual damage, then its missing health
before the killing blow as UNRESISTABLE damage from its last attacker, and every AI's
attack, goal and turret targets move to it (`transferAttack`, also run by
RebuildHoleExposeDie for the hole; TransferAttackers is not parsed and keeps its default
Yes). Evidence `abilities::sneak_attack_tunnel_keeps_its_damage_and_attackers`. Not
ported (recorded as boundaries when reached): PutInContainer other than a parachute,
object collision
response. Shockwave stun is in [ATTACK](ATTACK.md#weapons-armor-and-damage). Landing runs no collide module (all but ParachuteContain ignore the
ground, and parachutes land through their own update); a steep landing faster than
MinFallHeightForDamage's speed deals DAMAGE_FALLING (DEATH_SPLATTED) of the excess speed
times mass and FallHeightDamageFactor (`falling_bodies_take_falling_damage_on_landing`). Debris and hulks draw
with their full tumbling transform; [GAME](GAME.md#particles) owns debris clips.

`ApplyRandomForce` kicks the primary object's PhysicsBehavior with `calcRandomForce`,
then replaces its yaw, roll and pitch rates with draws within ±SpinRate. The force
uses the body's existing mass and wakes physics; it changes neither bounce permission
nor orientation. Calls with a location, a missing primary or a primary without physics
do nothing, matching the source's DEBUG_CRASH-only paths. Evidence: source-derived
behavior with the synthetic `random_force_affects_primary_only_for_the_object_overload`
test and local integration `combat::crusader_destroys_technical` through an attack order.
`FireWeapon` and `DeliverPayload` are covered in [AIRCRAFT](AIRCRAFT.md#payload-delivery).

A generic nugget's creation gets `setInitialHealth` of a MinHealth to MaxHealth draw
after its create modules and before inherited veterancy. `ActiveBody` applies this
percentage to base InitialHealth, so a pilot already promoted by `VeterancyGainCreate`
starts at 100 health even though its veteran maximum is 120. Source-derived behavior
has local integration evidence in `combat::veteran_tomahawk_ejects_a_pilot` and
`aircraft::veteran_comanche_pilot_parachutes_down`.
With `SpreadFormation`, each creation draws a minimum radius between
MinDistanceAFormation and MinDistanceBFormation and is placed by `findPositionAround`
out to MaxDistanceFormation (a failed search keeps the creation point). With
`DiesOnBadLand`, a creation off the map or on a cliff, water or impassable cell is
killed, as a parachute's rider is. FadeIn and FadeOut each play FadeSound at the
source; the drawable fade is client side. The `Attack` nugget, given a secondary
position, temporarily locks WeaponSlot on an AI source and orders an attack on that
position with at most NumberOfShots shots; its delivery decal is client side. Evidence
`abilities::gla_rebel_ambush` and `abilities::gla_scud_storm`.

`CreateCrateDie` crates: a dying object with a crate module tests in turn the killer
not being an ally, CreationChance, VeterancyLevel, KillerType and KillerScience (the
killer's player owns it). Then it picks a CrateObject by contiguous chance, finds a spot
within 5 that only enemy units block, else within 125, and creates the crate at a
random angle for the neutral player. A victim on a bridge deck leaves the crate where it
died, on its layer. With OwnedByMaker the crate goes to the dying
object's player.
`SalvageCrateCollide` (SALVAGER pickers) first gives the armor upgrade, then the two
weapon upgrades (WEAPONSET_CRATEUPGRADE_ONE/TWO) on WeaponChance. It then gives a level
on LevelChance and pays MinMoney to MaxMoney otherwise, playing CrateSalvage or
CrateMoney. A PickupScience crate needs the picker's player to own the science. The
original `checkForCrateToPickup` clears its crate-created flag before looking the crate
up, so its notifyCrate never runs, and that is kept. Evidence
`abilities::gla_salvage_crates`. The crate's W3DScienceModelDraw hides it from an active
local player without RequiredScience (SCIENCE_GLA), whoever owns it; observers see it
(`installed_team_preparation::stock_salvage_crates_show_only_to_gla_players`).

### Pilots

`EjectPilotDie` runs its `AirCreationList` when the dying vehicle is significantly above
the terrain, else its `GroundCreationList` (stock: veteran and better vehicles not
crushed, splatted or hijacked). The nugget's `InheritsVeterancy` gives a trainable
creation the source's level (setVeterancyLevel) and the source's script name, and
`InvulnerableTime` makes it an undetected defector (`goInvulnerable`): until the time
ends or it dies, fires or uses a player-ordered special power (`groupDoSpecialPower*`) it is NEUTRAL to everyone and everyone's ally, so idle units do
not acquire it. `VeterancyGainCreate` raises a trainable creation to at least its
`StartingLevel` when its player has the `ScienceRequired` (or none is named). A
helicopter's death spiral ejects a veteran pilot (`OCLEjectPilot`) when its blades fly
off. An OCL `PutInContainer` creates the container first, puts the first creation in it
(a ParachuteContain takes one rider at a time: `isValidContainerFor` applies OpenContain's AllowInsideKindOf/ForbidInsideKindOf, then needs a transport slot or INFANTRY/PARACHUTABLE) and handles the container last; a contained
creation skips the placement dispositions (its container places it). The parachute
falls and drifts as paradrops do ([AIRCRAFT](AIRCRAFT.md)) without the nugget's force, and
lets the pilot go on landing.

A computer player's idle pilot (`PilotFindVehicleUpdate`, every `ScanRate`) enters the
closest own vehicle within `ScanRange` with at least `MinHealth` of its maximum health
that its `VeterancyCrateCollide` would collide with (`IsPilot`: same player, not on an
airborne locomotor, not a dozer, able to gain a level); without one it walks to its AI
base center once. `aiEnter` accepts such a vehicle without any capacity, and on contact
the vehicle gains the pilot's levels (`AddsOwnerVeterancy`, unscaled), takes his script
name and the pilot is destroyed. A veterancy crate executes only while its own AI is
entering the collider, so only pilots use it. Human players' pilots stay put unless
ordered in; aircraft refuse them. Evidence:
`combat::veteran_tomahawk_ejects_a_pilot`, `combat::ai_pilot_enters_a_vehicle`,
`combat::ordered_pilot_enters_a_tank_but_not_an_aircraft`,
`aircraft::veteran_comanche_pilot_parachutes_down`. The OCL's container gets
`doStuffToObj` after its contents, so the parachute's PhysicsBehavior takes
OCL_EjectPilotViaParachute's RANDOM_FORCE launch. The ejection plays VoiceEject and
SoundEject. Not ported: containers other than a parachute for `PutInContainer` (a
boundary; every stock OCL names a parachute), `EffectRange` above 0 (no stock crate)
and the defector check of player attack orders (the port's orders do not test
relationships).

## Score

Each player has a `ScoreKeeper` (`objects/score.rs`); the construction report's
`earned` and `spent` are its money totals. `onUnitCreated` (produced and start units)
and `onStructureConstructionComplete` (built, start and AI build-now structures, not
rebuild-hole reconstructions, which also add the cost as spent) count INFANTRY/VEHICLE
or STRUCTURE objects with SCORE or SCORE_CREATE as built; the skirmish AI's undone start
Command Center is removed again (`onStructureUndone`) but its cost stays spent; unit
production spends nothing on the score. `scoreTheKill` counts a playable victim's loss,
and for an enemy killer of another player its kill by victim player (SCORE or
SCORE_DESTROY, never under construction). A captured structure counts for its new owner.
`calculateScore` is 100 for each unit and building built or destroyed (of other players)
plus the money earned. Evidence: the `score` checks of
`skirmish::usa_ai_destroys_an_idle_player` and `combat::elite_units_repair_themselves`.
A `ReplaceObjectUpgrade` replacement counts as built when it appears.

## War School advice

Each player has `AcademyStats` (`objects/academy.rs`). They are created on first use,
and a PlayerTemplate `BaseSide` other than USA, China or GLA disables them.
`Player::update` runs `update` every frame, because the original's next-update test is
reversed. Its first call records production for everything the player owns. Each call
then notes money below 1000 before any supply center is built and the longest power
outage. The 1000 is the fallback cost: `findDozerCommandSet` never returns the set it
finds. These hooks record events:
- `recordProduction`: units trained and structures completed.
- `recordUpgrade`: researched upgrades, plus the radar from upgrades with
  AcademyClassify ACT_UPGRADE_RADAR, including GrantUpgradeCreate on a start structure
  but not on a built one.
- `recordSpecialPowerUsed`: ACT_SUPERPOWER powers.
- `recordIncome`: every deposit above zero. Its frame gap is subtracted backwards, so
  any later income wraps it high.
- Captures, generals points spent, garrisons entered, garrisons cleared and battle plans
  chosen.
- Tunnel networks had (recordProduction of a tunnel contain) and units entering one,
  salvage crates collected, disguises taken (`changeVisualDisguise`) and firestorms
  created (their first effects frame).
- Vehicles sniped (KILL_PILOT), for the neutral player whoever sniped them.

Garrisons cleared by a kill inside count for the occupant's player, and those cleared by
a projectile count for the launcher's player.

On the score screen, the game client's `calculateAcademyAdvice` adds the client counts (drag
selections, control groups, double click guard orders and the alternate mouse
setting). It picks one tip, uniformly by client random, from the first of three tiers
that has an applicable one, and shows it in ListboxWarschoolAdvice. The guard tip always
applies (its stat call follows a `return`), and the mine tip never does (the mine
counts are not kept). Nothing records a recovered vehicle, so the unmanned vehicle tip
applies once any vehicle was sniped. Evidence: local integration
`installed_team_preparation::stock_academy_stats_choose_war_school_advice`.

## Toppling

`ToppleUpdate` (trees): a touching object whose `CrusherLevel` is above 1 topples it away
from itself at the crusher's speed (`onCollide`, `applyTopplingForce`). The tree creates
its `StumpName` object (neutral) at once, tips over at `InitialVelocityPercent` of that
speed accelerating by `InitialAccelPercent` while turning its yaw across the fall
direction, bounces back at `BounceVelocityPercent` at the angular limit (just short of 90
degrees) until the rebound is below 0.01, then dies TOPPLED (unresistable, sourceless:
its SlowDeathBehavior sinks and removes it). The drawable follows the tilting transform.
Toppling plays ToppleFX, and each bounce of at least 0.03 plays BounceFX unless the
topple was told TOPPLE_OPTIONS_NO_FX. It also stops SwayClientUpdate's sway and the
drawable's shadows. `ReorientToppledRubble` (statues and walls) stands the dead object
upright again at its fallen top (`presentation::tests::stock_toppled_palm_draws_its_tilt`).
`ToppleLeftOrRightOnly` (campaign fences) topples only to whichever side of the
object's facing is closer, and leaves the pathfinder at once, before it moves.
Evidence: `combat::a_tank_topples_a_tree`. The dam flood: `DamDie` clears DISABLED_DEFAULT on every
WAVEGUIDE, which `WaveGuideUpdate` sets on its own first update. After WaveDelay the wave
follows the `WaveGuide1` waypoint path (a branch or a lone point destroys it) and is destroyed
within ten pathfind cells of its end. Each frame its parabolic front of shape points floods
everything within DamageRadius below PreferredHeight (bridges at any height; bridge towers and
waveguides never) on the side its quirky dot product selects: once per victim it marks FLOODED,
topples it without bounce or FX and deals DamageAmount of WATER damage. A random splash sound
rolls every half second (`wave_guide::tests`, synthetic and source-derived). The water grid
push, spray, shore and bridge particles, the looping sound and the bridge art swap are client
side and not ported; no stock Zero Hour map places the dam. Neutron blasts topple trees ([AIRCRAFT](AIRCRAFT.md)); avalanches
topple shrubs as below.

## Avalanches

`TensileFormationUpdate` (the avalanche chunks) holds each chunk as a pathfinding wall.
At its first update it links to formation members within 1000: walking them in partition
order, each one closer than any before pushes the four-link list, which keeps the last
four. It then turns to a random orientation. Until the chunk is DAMAGED or worse
it sleeps 30 frames; then it starts sliding, leaves the pathfinder and plays CrackSound.
Each sliding frame adds the ground normal's XY times 0.3 plus the steepness to its
inertia, then applies friction 0.95. The chunk moves by the inertia onto the ground,
topples the closest object within its radius when that is a shrub (no bounce), and is
pulled 7% toward each living link's offset, never rising above its last elevation.
Every 30th frame sets the members within 100 and its links DAMAGED
(`ActiveBody::setDamageState`, one below the threshold), which starts them too. Its
FireWeaponWhenDamagedBehavior AvalancheWeapon fires while it is damaged. After 300
frames it turns to rubble (effectively dead) and becomes a wall again. POST_COLLAPSE,
MOVING (the first 200 frames) and FREEFALL (a drop over 0.2 in the first 100) drive the
mist. Evidence: synthetic
`tensile::tests::damaged_chunk_slides_downhill_and_dislodges_its_formation`.

## Collapsing and toppling structures

`StructureCollapseUpdate` dispatches INITIAL FX/OCL at death, waits its randomized
`MinCollapseDelay`/`MaxCollapseDelay`, then dispatches BURST and sinks the drawable.
Each frame subtracts the collapse velocity from its height and subtracts gravity
multiplied by `1 - CollapseDamping` from velocity. `MaxShudder` offsets the drawable;
`MinBurstDelay`/`MaxBurstDelay` and `BigBurstFrequency` select DELAY or BURST effects.
Once the pristine template height has sunk, FINAL runs, the offset resets and
POST_COLLAPSE replaces RUBBLE. The dead object remains as rubble.

`StructureToppleUpdate` falls away from the killer with a ±π/8 variation (random
without a killer). INITIAL and DELAY OCLs, start/delay/angle/done FX and
`DamageFXTypes` follow the original phase order. Angular velocity grows by
`0.02 * sin(angle) * (1 - StructuralIntegrity)` each frame, with integrity multiplied
by `StructuralDecay`. Within π/6 of the ground, `CrushingWeaponName` fires across
the projected building width and length at 25-unit spacing, including the edges;
FINAL OCLs occur at each damage line and at completion. The original lateral-coordinate
quirk is retained. Completed rubble faces the fall direction and remains in place.
Collapse offsets and falling matrices are authoritative saved state, supplied to the
game client independently of presentation timing.

Source-derived synthetic `objects::structure_collapse_phases_keep_rubble_and_restore_in_flight`
checks phase timing, retained rubble and restore during collapse. Local stock-data gameplay
`combat::civilian_tv_station_collapses_to_retained_rubble` destroys AsianTVStation;
`combat::civilian_tower_topples_and_crushes_units_in_its_path` destroys StanWatchTowerTall,
killing a nearby Ranger while one outside its fall survives. A NAMED_SET_TOPPLE_DIRECTION
direction replaces the fall direction (`ScriptEngine::adjustToppleDirection`). The finished topple or
collapse refreshes the body particle systems at the POST_COLLAPSE model's bones and
stops BoneFX in the game client ([GAME](GAME.md#particles)).

## Damage states

An ActiveBody's BodyDamageType follows its health ratio (`calcDamageState`): above
GameData `UnitDamagedThreshold` PRISTINE, above `UnitReallyDamagedThreshold` DAMAGED,
above 0 REALLYDAMAGED, else RUBBLE; an InactiveBody is always PRISTINE. A state
change made by `attemptDamage` or `attemptHealing` (weapons, heal areas, repair,
BaseRegenerate) goes to the World's per-step `transitions` for the damage modules'
`onBodyDamageStateChange`; construction's `internalChangeHealth` records none. From
`MovementPenaltyDamageState` (stock REALLYDAMAGED) on, locomotors use their damaged
speed, turn rate, acceleration and lift, so a dying helicopter's spiral and a really
damaged vehicle both slow (`really_damaged_units_move_at_their_damaged_speed`). A structure
that reaches 0 health is re-added to the pathfinder as rubble cells; it takes
OBJECT_STATUS_NO_COLLISIONS (collisions skip it). Its rubble geometry height
(`setGeometryInfoZ`, stock DefaultStructureRubbleHeight 10) is not kept: its only logic reader,
`getGroundOrStructureHeight` for Z_RELATIVE_TO_GROUND_AND_BUILDINGS locomotors, has no stock
user, and rubble neither collides nor is targeted. TransitionDamageFX only plays FX lists and
particle systems (no stock TransitionDamageFX creates an OCL; one that does stays a
stub), and KeepObjectDie does nothing, so the factory counts them as ported
client-only modules; the game client presents TransitionDamageFX ([GAME](GAME.md#particles)). An object no die module destroys stays dead in place, as in the original;
a death records a boundary only when the object carries an unported die module.
TechBuildingBehavior's death hands the wreck to the neutral player (`setTeam`, then the
new owner's capture score); its CAPTURED condition and pulse FX are client side
(`combat::destroyed_oil_derrick_reverts_to_neutral`).

## Poison

PoisonedBehavior: a POISON hit that lowers health poisons the victim with the hit's
actual damage and death type. Every `PoisonDamageInterval` it takes that dose again as
sourceless UNRESISTABLE damage (no killer, so a poison kill earns no experience) until
`PoisonDuration` after the last dose; a new dose never postpones the running timer, and
healing (attemptHealing) cures it. A poisoned corpse stays poisoned. Evidence:
`combat::poison_keeps_hurting_after_the_attack`, `combat::toxin_tractor`. The green tint is
not presented.

## Subdual and status damage

`ActiveBody` subdual damage accumulates to `SubdualDamageCap` and heals on its rate; an object
whose maximum health is not above it is DISABLED_SUBDUED (modules wait, buttons gray).

`DAMAGE_STATUS` leaves health alone: the armor-adjusted amount is how many msec the
`StatusDamageHelper` holds the weapon's `DamageStatusType` (a new status replaces the old,
the same one restarts the timer), and the hit still counts as damage for retaliation. The
Avenger's designator sets FAERIE_FIRE. `FiringTracker::shotFired` gives a shooter
TARGET_FAERIE_FIRE while its shots hit a FAERIE_FIRE victim (any other shot clears it), and
every bonus change restarts a running weapon delay under the new rate of fire
(`onWeaponBonusChange`). Evidence: `combat::avenger_paints_a_target`. Other statuses are a
boundary (no stock weapon sets one), and status damage from projectiles and blasts is not ported. The laser
beam is not presented.

Continuous fire (`FiringTracker::shotFired`, `speedUp`, `coolDown`): shots in a row at
one victim, or at a new one before the coast runs out, count up. More than
`ContinuousFireOne` sets CONTINUOUS_FIRE_MEAN and more than `ContinuousFireTwo`
CONTINUOUS_FIRE_FAST, the exclusive weapon bonuses the Gattling weapons' `WeaponBonus`
lines scale the rate of fire with. Each shot sets the cooldown frame to the next possible
shot plus `ContinuousFireCoast`; a shot below the current level's count, or the update past
that frame, drops a spinning gun to the CONTINUOUS_FIRE_SLOW model state for a second and
then to rest, and the count starts over. Evidence: `combat::gattling_tank_spins_up_and_down`.

## Crushing

`SquishCollide::onCollide`: a crusher (locomotor `CrusherLevel`) that does not consider the
victim an ally, whose geometry reaches the victim's center while moving toward it, kills it
with DAMAGE_CRUSH and exposes an undetected defector. A victim whose goal is the crusher is
spared while it has a HijackerUpdate or an active TNT SpecialAbilityUpdate. Allies never
reach it (`skirmish::a_crusader_does_not_crush_an_allied_ranger`); `canCrushOrSquish`
compares `CrushableLevel` for crushing.

`CrushDie` (civilian cars) runs only for a DAMAGE_CRUSH death: `crushLocationCheck`
picks the uncrushed crush point (center, or front or back at half the major radius
along the victim's heading) nearest the crusher, and a crushed end turns the other
into a total crush. A crush type with a sound draws the alarm's percent roll; the alarm
plays outside the core. The result sets the FRONTCRUSHED/BACKCRUSHED conditions, which
pick the car's crushed models (`movement::crusader_crushes_a_car`).

## Burning

`FlammableUpdate`: flame and particle beam damage past FlameDamageLimit (reset after
FlameDamageExpiration) sets the object aflame for AflameDuration, dealing AflameDamageAmount every
AflameDamageDelay as flame damage; BurnedDelay marks it burned so it never lights again. The
drawable takes MODELCONDITION_AFLAME while it burns and SMOLDERING once burned (never cleared),
so a burning tree shows its flame bones and then its charred model. The game client tints burning
objects. `FireSpreadUpdate` sleeps until its object lights, then every
MinSpreadDelay to MaxSpreadDelay frames while aflame creates OCLEmbers and sets the closest
unburned, uncontained flammable object within SpreadTryRange (center distance) alight.
`FireWeaponCollide` fires its weapon at whatever touches the object, each contact frame, when it
has no RequiredStatus or is aflame; other status filters and FireOnce are not mapped. Evidence:
`aircraft::particle_beam_lights_trees` (no stock test walks a unit into a burning tree, since
pathing goes around it).

`BaseRegenerateUpdate` heals a structure GameData's BaseRegenHealthPercentPerSecond, three frames
at a time, once BaseRegenDelay has passed since its last damage.

## Checkpoints

`CheckpointUpdate` runs every frame. With the full minor radius it looks within its
vision range for the closest enemy (`AI::findClosestEnemy` with no qualifiers:
living on-map enemies, enemy buildings only as PartitionFilterRejectBuildings allows,
no stealthed undetected objects) and the closest ally (living, not a structure, on
the same side of the map edge). A change sets DOOR_1_OPENING while allies and no
enemies are near, and DOOR_1_CLOSING otherwise. The minor radius then steps 0.333 a
frame toward zero while open, or back to the template's. `setGeometryInfo`
re-registers the gate in the partition, so the narrower gate lets units through.
Evidence: the synthetic `checkpoint_opens_for_allies_and_closes_for_enemies`.

`EnemyNearUpdate` (GLABurningBarrier) biases its scan delay by a constructor draw from
0 to ScanDelayTime and counts it down each frame. At zero it restarts the delay and
searches its vision range with `findClosestEnemy` and CAN_SEE (the filters above plus
PartitionFilterLineOfSight). ENEMYNEAR shows while an enemy is found, so the model
switches to its ENEMYNEAR condition states. Evidence: the synthetic
`barrier_flags_enemies_near_on_its_scan_frames`.
