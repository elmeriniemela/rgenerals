# Transports: entering, riding and evacuating

Infantry enter a friendly `TransportContain`, ride out of the
world while regenerating, and leave through its exit paths on evacuation. Evidence is
source-derived plus stock-data gameplay tests; no stock executable has been used as an
oracle. In `transport::ambulance_transport` three Missile Defenders board an
Ambulance and are evacuated through its exit paths. In `transport::humvee_passengers` two Rangers fire from a Humvee's fire points
and die with it; in `transport::humvee_riders_attack_building` a rider fires on the
building its Humvee is ordered to attack.

## Lifecycle

| Step | Source | Rust |
|---|---|---|
| Order | MSG_ENTER `groupEnter` -> `privateEnter` (`canEnterObject`, DONT_CHECK_CAPACITY) | `Message::Enter`, `Ai::enter_object` |
| Approach | `AIEnterState`: AIInternalMoveToState to the container, `ignoreObstacle`, no destination adjustment; CHECK_CAPACITY each frame, and a goal turned enemy (a building the enemy garrisoned first) is attacked from the last command source instead (`getCanAttackObject`, `aiAttackObject`); HELD succeeds; `setAllowInvalidPosition` from enter to exit, so a unit boarding a vessel off the shore may leave legal ground; forced entry only within the container's minor (box) or major radius | `ai.rs` AI_ENTER, `Effects::enter_attack` |
| Contact | `processContactList` -> `OpenContain::onCollide` (enter target, `isValidContainerFor`; no airborne test, so a ground unit boards a hovering LCAC) | `process_contacts` enter pairs, `contain_on_collide` |
| Ride | `addToContain`: out of partition/pathfinder, `onContaining` (DISABLED_HELD, extra slots), `onContainedBy` (unselectable) | `add_to_contain` |
| Regenerate | `TransportContain::update`: `HealthRegen%PerSec` of max health per frame via `attemptHealing` | `update_transport` |
| Fire points | `redeployOccupants`/`putObjAtNextFirePoint` on entry and every container transform change: riders, last first, at the cycling FIREPOINTnn bones (else the container's position) | `redeploy_occupants`, `container_moved` |
| Passengers fire | `isAbleToAttack`/`TransportContain::isPassengerAllowedToFire` (infantry, `PassengersAllowedToFire`, uncontained container); with WeaponBonusPassedToPassengers (the Battle Bus) a rider's `Weapon::computeBonus` adds the container's weapon bonus conditions (`battle_bus_passes_its_frenzy_to_its_riders`); a held rider is not mobile, so its approach fails and an out-of-range attack ends at once (`humvee_rider_drops_an_attack_out_of_range`), but its locomotor still turns it toward the victim (`AIAttackAimAtTargetState`), and an enclosed rider launches from its own transform (`calcProjectileLaunchPosition`) | `passenger_may_fire`, `attack_inputs`, `mobile()`, `turn_held`, `launch_projectile` |
| Attack orders | `groupAttackObjectPrivate`: a player object attack on a container whose passengers may fire also orders each rider able to attack the victim; `TransportAIUpdate::privateAttackObject`, `privateForceAttackObject` and `privateAttackPosition` then pass any player or script order (a single unit's too) to every rider with an AI, skipping a hacked, EMP'd, subdued or paralyzed portable structure; a held rider out of range drops it (`AIAttackAimAtTargetState`), and riders never auto-acquire structures | `Message::DoAttackObject`, `attack_object_order` |
| Held orders | `Object::isMobile` (not IMMOBILE, not disabled; DISABLED_HELD counts): a rider ignores move, attack-move, follow-path, hunt, guard, attack-area and enter orders, so a script wave's riders stay idle and its team goes idle with the transport | `is_mobile` |
| Container dies | `OpenContain::onDie` (DieMux): `processDamageToContained` (UNRESISTABLE share of max health, BURNED or NORMAL death, kill at 100%), `TransportContain::killRidersWhoAreNotFreeToExit`, `removeAllContained` with `scatterToNearbyPosition` (two draws) | `contain_on_die`, `rider_free_to_exit`, `scatter_to_nearby_position` |
| Evacuate | MSG_EVACUATE `groupEvacuate` -> `orderAllPassengersToExit` -> `aiExit` | `Message::Evacuate`, `Ai::exit_object` |
| Exit one | EXIT_CONTAINER buttons hold the riders in contain order up to `getContainMax` (the rest disabled, `populateCommand`); MSG_EXIT: the single selected container, the player's own rider, temporary lock released, `aiExit` | `Message::Exit`, viewer `command_slots` |
| Container sold | `GarrisonContain::onSelling` removes occupants immediately; `OpenContain::onSelling` orders exits | `contain_on_selling`; stock-data `selling_garrison_releases_occupants` |
| Exit | `AIExitState`: `isExitBusy` (ExitDelay, DelayExitInAir), `reserveDoorForExit` (`validMovementTerrain` on the container's layer), `exitObjectViaDoor` (ExitStartNN/ExitEndNN bones cycling, missing bones fall back to the container position, the rider takes the container's layer, `adjustToPossibleDestination`, `aiFollowPath`, goals on `getLayerForDestination`); a transport on a bridge deck unloads onto it (`transport::humvee_unloads_onto_a_bridge_deck`) | AI_EXIT, `exit_via_door` |

Capacity counts `TransportSlotCount` against `Slots` (with extra slots for multi-slot
riders); a full transport turns later arrivals idle. On death, riders not free to exit
are killed, or destroyed outright with `DestroyRidersWhoAreNotFreeToExit`; a death
during a sleepy update queues destruction until that update completes. Physics and
locomotors do not run for riders while out of the world; damage events raised in death callbacks are emitted
at the end of the frame.

`TransportContain::onContaining/onRemoving` sets `LOADED` while at least one
passenger remains. OpenContain-derived garrisons, tunnels and hospitals do not
inherit that setter. `OpenContain::exitObjectViaDoor` sets `DOOR_1_OPENING` for
`DoorOpenTime`, then `update` replaces it with the latched `DOOR_1_CLOSING`.
Zero duration leaves door conditions alone, as required by payload transports.
These authoritative conditions feed primary and plain auxiliary draw bindings.
Source-derived local integration: the headless viewer test
`transport_conditions_follow_loading_doors_and_rappel_exit` checks boarding,
last-passenger exit and the Chinook/Humvee door closing latches.

The command bar supplies the original structure inventory for garrisonable buildings
without a CommandSet: ten occupant slots, Stop and Evacuate. Occupant buttons use
the rider's localized name and portrait; clicking one orders that rider to exit.
Source-derived local integration: `idle_workers_garrison_inventory_and_moab_buttons`
checks distinct Ranger/Missile Defender portraits, single exits and evacuation.

## Portable turrets

`OverlordContain` creates its `PayloadTemplateName` objects on the carrier's first
update. The Avenger's laser turret stays in the partition and pathfinder while
held, follows the carrier's fire point and orientation, and independently acquires
and attacks aircraft. `ExperienceSinkForRider` routes kill experience to the carrier;
carrier death kills and removes the turret. Source-derived and local integration
evidence: `combat::avenger_turret_shoots_down_aircraft` checks firing, movement,
experience and destruction through stock definitions and attack orders.

`OverlordContain::onCapture` gives the turret its carrier's new owner. The original
does not pass the carrier's disabled states on: area EMP and Leaflet Drop (INFANTRY
or VEHICLE only) reach the turret only by their own scans, and a turret hacked or
EMP'd itself cannot attack (`Object::isAbleToAttack`; `combat::subdued_patriot_stops_firing`
covers the SUBDUED part of that check).

Short of rubble, the carrier's body damage state passes to its lone rider
(`onBodyDamageStateChange` through `ActiveBody::setDamageState`, one below the
state's threshold health), so the turret looks as damaged as the tank. A carried
portable structure with its own contain, the China Battle Bunker, takes the
carrier's contain queries (`getRedirectedContain`). Riders ordered into the
Overlord enter the bunker, and the Overlord's capacity, pips and exit buttons are
the bunker's. Evacuating the Overlord empties the bunker. The bunker's infantry fire
when the Overlord's PassengersAllowedToFire allows it and the Overlord is not
contained (TransportContain asks its Overlord or Helix carrier). An Overlord
without a bunker shows no pips. When the Overlord dies its bunker is killed, and the
bunker's own onDie hurts and frees its riders. The Overlord places its own contain
list, the bunker, at FIREPOINT01 whenever it moves or turns
(`containReactToTransformChange`); with PassengersInTurret the bone turns about the
turret bone by the logic turret angle (`getSingleLogicalBonePositionOnTurret`), and
the bunker takes the carrier's heading plus that angle. A standing Overlord also
places it again when its weapons' firing states, ATTACKING or damage state change
(`OpenContain::monitorConditionChanges`; other model conditions change only with
movement or are not tracked by the logic), so firing carries the bunker round with the
turret. Evidence:
`transport::overlord_battle_bunker_takes_the_overlords_riders`,
`overlord_bunker_rides_behind_its_turned_turret`,
`standing_overlord_bunker_follows_its_firing_turret` and the local
`templates::tests::overlord_fire_point_sits_behind_its_turret_bone`. Not ported:
creation during `onObjectCreated` rather than the first update. A stealthed
Overlord or Helix grants stealth to a portable structure it contains
(`OverlordContain::onContaining`, `HelixContain::onContaining`). The structure's
own StealthUpdate then governs it, so the rule is source-derived only: no stock
portable structure has a StealthUpdate. On capture (any `setTeam`, a hijack included)
the front of the Overlord's own contain list, its portable structure, changes sides
with it (`OverlordContain::onCapture`; evidence
`transport::hijacked_overlord_takes_its_bunker_along`). Any other change of owner
idles the object (`Object::onCapture`), and a TransportContain (RiderChange,
InternetHack and RailedTransport included) orders its riders out with CMD_FROM_AI,
or removes them all at once when the vehicle is DISABLED_UNMANNED
(`TransportContain::onCapture`; evidence `abilities::sniped_transport_puts_its_riders_out`).
A loaded transport cannot be hijacked at all. Point-defense
lasers and the target designator are covered in [ATTACK](ATTACK.md#point-defense-lasers).

## Helix

China's `HelixContain` is a TransportContain with one portable structure. The Gattling
Cannon, Propaganda Tower and Battle Bunker upgrades create theirs through an
ObjectCreationUpgrade whose OCL has ContainInsideSourceObject. That OCL option puts a
creation into its source's contain, and destroys it when the contain refuses it (this
also loads the Overlord's upgrades). The Helix's first portable structure is only
told the Helix is its container: it stays in the world outside the contain list, takes
the Helix's position and heading every update, fights by itself, changes owner with
the Helix and dies with it. Passengers get the GARRISONED weapon bonus. Only infantry
may fire out, with PassengersAllowedToFire or the Battle Bunker's PassengersFireUpgrade,
and nobody fires from a contained Helix. Evidence
`aircraft::helix_gattling_cannon_rides_and_fires`. Each carrier damage state change
other than rubble sets the portable structure's (`onBodyDamageStateChange`,
`ActiveBody::setDamageState`). A Helix's PayloadTemplateName list (no stock Helix
has one) is created on the carrier's team like the Overlord's. Creating it marks the
payload made, so a Helix or Overlord never creates an InitialPayload. A HelixContain
with `ShouldDrawPips = No` (the Spectre Gunships) shows no container pips.

## Not ported

Spectre's portable-only HelixContain is covered in [AIRCRAFT](AIRCRAFT.md#spectre-gunship).

Model-condition fire-point redeploys of carriers without turret fire points: their
fire points come from the pristine default model (stock damaged models move them by
under a tenth of a unit).

## Chinook transport flight

`ChinookAIUpdate` extends the supply-truck brain with takeoff and landing states.
An idle Chinook lands for active `AIEnterState`/`AIExitState` requests; ground
passengers wait until contact is possible. Landing loses carried supply boxes,
finds a landing position with `findPositionAround` and `adjustToLandingDestination`,
then uses the taxi locomotor. Without waiting passengers it takes off to the normal
locomotor's preferred height. Loaded or requested transports cannot start supplying.

Player evacuation lands first and then orders the passengers out. Other movement
orders take off first. Orders during takeoff or landing are deferred, with the latest
replacing the previous order; their parameters do not alter the executing flight.
Riders cannot exit a flying Chinook, and die if it is shot down before landing.
While the local player sees it clear and it is landing, landed or taking off, the
client starts RotorWashParticleSystem (only the Helix names one) 3 above the ground
under it whenever GameClientRandomValueReal(0, its height over that point) is below 5
(`particles::tests::stock_helix_blows_its_rotor_wash_as_it_lands`).

Local integration evidence: `transport::chinook_transport_flight_and_evacuation`
boards Rangers and Missile Defenders, flies them to a new position and evacuates;
`chinook_deferred_orders_and_cancelled_boarding` covers replaced orders during
landing and takeoff plus cancelled boarding; `chinook_shot_down_with_passengers`
covers Gattling fire and rider cleanup. These use stock data through player messages.

Scripted move-and-evacuate (AIMoveAndEvacuateState) locks the machine, moves, then
evacuates and activates the team. The exiting variant then moves back to its start
with AIMoveAndDeleteState, which may leave the map, and is destroyed on arrival. A
Chinook replaces these with its own sequence. It takes off first if it has landed
away from the destination, moves, lands, and drops every rider at once
(ChinookEvacuateState, which also activates the team). It then takes off. The
exiting variant first records its position and, after takeoff, flies back there
with RIDER8 set, without destination adjustment and allowed off the map. Its
ChinookHeadOffMapState hands over to AI_MOVE_TO at once, so it is never destroyed,
and RIDER8 is never cleared. Both are original quirks.

A Chinook without KINDOF_CAN_ATTACK ignores attack orders (ChinookAIUpdate's
privateAttackObject, privateForceAttackObject and privateAttackPosition). The Air Force
general's Combat Chinook (CAN_ATTACK, PassengersAllowedToFire) passes a player's or
script's attack order on to each infantry rider allowed to fire before attacking itself.
Every tenth frame (`frame % 10 == 1`) its riders attacking nothing take on its own victim
(999 shots, CMD_FROM_AI). Its armed riders give it a dummy weapon
(ArmedRidersUpgradeMyWeaponSet), so it acquires victims of its own. Evidence: none
decisive yet (the existing Chinook tests still pass). Takeoff and landing
(ChinookTakeoffOrLandingState) start from the highest healthy layer under the
Chinook (`getHighestLayerForDestination` with onlyHealthyBridges, skipping rubble).
A landing spot is found on the ground proper (`findPositionAround`), and
`adjustToLandingDestination` tests the cells of that spot's layer. The Chinook then
lands on the highest healthy layer under its own height there: a bridge deck above
landable ground. It takes that layer, and takeoff returns it to the ground layer.
The combat drop's ropes fall to the same layer. Under Winding River's deck the
riverbed is water, so a Chinook there lands on the bank, as in the original. This is
source-derived only, since no stock map was checked for a deck over landable ground.
The rotors are the model's looping condition animations
([MODELS](MODELS.md#condition-models)).

### Combat drop

The player COMBATDROP button selects terrain or a visible, eligible container.
`ActionManager::canEnterObject(COMBATDROP_INTO)` permits enemy occupants and ignores
capacity, but rejects subdued targets and faction structures. Only `CAN_RAPPEL` passengers
make the button available and leave the aircraft; other passengers stay aboard.

`ChinookMoveToBldgState` approaches at the normal preferred height or above
the target roof plus `MinDropHeight`. `ChinookCombatDropState` holds the aircraft,
loses carried supply boxes and grows ropes under gravity, capped by `RopeDropSpeed`,
using the pristine `RopeStartNN`/`RopeEndNN` bones. `WaitForRopesToDrop`,
`RopeFinalHeight`, `PerRopeDelayMin` and `PerRopeDelayMax` determine deployment;
`RappelSpeed` controls the riders. `ChinookAIUpdate::aiDoCommand` defers orders before
the base command checks `isMobile`, so orders during the held drop replace the pending
order and execute after the rappellers reach terrain. A dying transport cancels its
outside rappellers' states; passengers still inside follow the transport-death rules.

`AIRappelState` resets physics and clamps descent each frame. A rider aimed at the
terrain descends to the highest healthy layer under it and takes that layer, so it
stops on a bridge deck (source-derived; a stock drop point is moved off the bridge
object first). A rider reaching a
building kills up to two enemy occupants. Killing two also kills the attacker;
otherwise it enters if capacity permits, or scatters to ground and follows an
exit path. Destruction of the target during descent redirects the rider to terrain.
Entry sets `RAPPELLING`; every exit, including interruption, clears it. The shared
draw binding selects the stock Ranger's rappel animation. The headless viewer
test `transport_conditions_follow_loading_doors_and_rappel_exit` checks normal
completion and transport disappearance during descent.

Local integration evidence: `transport::chinook_combat_drop_terrain_and_deferred_orders`
checks the player terrain drop, non-rappelling passengers and latest-order deferral;
`chinook_combat_drop_occupied_building` clears and captures an enemy-held bunker;
`chinook_combat_drop_transport_loss` covers interception and rider survival/cleanup.
These are stock-data `play` tests, not stock-executable comparisons.

A Ranger who kills defenders plays his UnitSpecificFX CombatDropKillFX on the building
(`getPerUnitFX`; twice in `chinook_combat_drop_occupied_building`).
The viewer draws each rope with [W3DRopeDraw](VIEWER.md#particles). Not ported:
bridge landing layers. Ropes use pristine model bones rather than animation-dependent
bone transforms.

## Assault transports

`InitialPayload` riders are created and loaded on the transport's first update (Troop Crawler,
Listening Outpost). `AssaultTransportAIUpdate` (Troop Crawler) never sleeps: its DEPLOY damage
weapon's shot designates the target; healthy riders that were aboard before the order get out,
attack it (allowed to chase as a player's order would) and wounded ones (below
MembersGetHealedAtLifeRatio) climb back in; riders boarding after the order stay inside. With the
target gone an attack order calls the members back, an attack-move resumes. Attacking with no
eligible members idles the crawler (`isAttackPointless`). Any command a player or a script gives the
crawler (`aiDoCommand` without CMD_FROM_AI) forgets the members, an idle calling them back first; a member that takes another order leaves the list. If the crawler dies, the
members outside take over its attack. Riders leaving a `GoAggressiveOnExit` container (Troop Crawler) take the aggressive attitude.

## Railed transports

The GLA ferry (`RailedTransportAIUpdate`, `RailedTransportDockUpdate`, `RailedTransportContain`)
shuttles along the map's `<PathPrefixName>StartNN`/`EndNN` waypoint pairs (up to 32). Its first
update heads for the closest end waypoint; each EXECUTE_RAILED_TRANSPORT (offered while the dock
is open) takes the next pair's start, wrapping, unless someone is loading or unloading. The dock
is shut while a leg runs, which ends within 5 of the end waypoint or when the AI goes idle. The
ferry's locomotor is ultra-accurate and it never sleeps; the player may only execute or evacuate
it. Vehicles and infantry dock with it: within ToleranceDistance of the ferry the docker is
deselected, held, made unselectable, turned to face it and pulled in over PullInsideDuration
until within 6 of its center, then contained. Evacuating (not while travelling, loading or
unloading) takes the riders out one by one at the ferry's position and pushes each to the dock's
exit position over PushOutsideDuration; within 3 of it the rider is released and walks to the
DockWaiting07 bone. The last rider out opens the dock. No rider leaves by itself: like the
original, the contain's exitObjectViaDoor asks its own module for the dock interface and finds
none. A pulled or pushed object shows MOVING until it arrives, so it does not slide
in its idle pose (`railed::tests::railed_dock_pulls_dockers_in_and_pushes_riders_out`).

## Rider change

`RiderChangeContain` (Combat Bike) only takes its listed riders. A rider entering sets the bike's
`WEAPON_RIDERn` weapon set flag (and its RIDERn model condition) and takes the rider's command set;
leaving clears the flag, makes the bike unselectable and kills it (TOPPLED) after ScuttleDelay.
`ArmedRidersUpgradeMyWeaponSet` transports hold WEAPONSET_PLAYER_UPGRADE while an infantry rider
carries a damage weapon that is not a contact weapon (`letRidersUpgradeWeaponSet`). A mounting
rider reveals a stealthed bike for its StealthDelay and hands it its veterancy level (no
level-gain feedback), resetting its own experience; a rider getting off takes the bike's level
back and the bike's experience resets (`setExperienceAndLevel(0)`), so kills made riding stay with
the rider (`transport::combat_bike_rider_takes_its_veterancy_off`). A rider removed from a dead
bike is deleted rather than left as a corpse, and the dead bike keeps its STATUS_RIDERn bit
(mirrored by the WEAPON_RIDERn flag), which selects its die modules: the Terrorist's
SuicideBikeBomb and each rider's debris (`combat::terrorist_combat_bike_rides_slower_and_blows_up_its_target`).
Each rider chooses its locomotor set as it mounts: the Terrorist's SET_SLUGGISH bike is 25% slower. A bike
that scuttles while stopped is IMMOBILE: every later move fails (`AIInternalMoveToState::onEnter`).
Its `AnimationSteeringUpdate` leans the bike into turns: once MinTransitionTime has
passed since its last change, PhysicsBehavior's turning sets CENTER_TO_LEFT or
CENTER_TO_RIGHT, the turn ending swaps that for LEFT_TO_CENTER or RIGHT_TO_CENTER, and
going straight clears it (`movement::combat_cycle_leans_into_a_turn`).
A second rider may enter an occupied bike once its InitialPayload exists (RiderChangeContain
ignores capacity): `onContaining`'s `aiEvacuateInstantly` puts both riders out by the door
without scuttling the bike (`m_containing`), which then keeps the newcomer's weapon set and
command set while riderless, and `addToContain`'s later `onContainedBy` leaves the newcomer
outside yet MASKED, unselectable and believing itself contained
(`transport::combat_bike_second_rider_empties_the_bike`). TransportContain's patch 1.01
fix carries a hero salvager's (Jarmen Kell's) secondary weapon timer between him and a
cliff jumper (`Weapon::transferNextShotStatsFrom`: the next shot frame and reload status,
not the clip), onto the bike after it takes his weapon set and back before it clears, so
mounting never resets the vehicle snipe's reload
(`transport::jarmen_kell_carries_his_snipe_reload_onto_a_combat_bike`).

## Garrisons: occupying civilian buildings

Infantry garrison a `GarrisonContain` structure (the stock `CivilianBunker01`), take it
over, fire from its garrison points with the GARRISONED weapon bonus and burst out on
evacuation. Evidence is source-derived plus `transport::garrison_bunker`; no stock executable
has been used as an oracle. In it three Rangers garrison a neutral bunker, which turns
to their player; they kill three attacking enemy Rangers from inside and are evacuated,
and the bunker reverts to neutral.

### Lifecycle

Entry, evacuation orders and container death reuse the transport path
(TRANSPORT); garrison-specific steps:

| Step | Source | Rust |
|---|---|---|
| Valid container | `GarrisonContain::isValidContainerFor` (allies or neutral owners) | `valid_container_for` |
| Enter | `onContaining`: DISABLED_HELD, OBJECT_STATUS_CAN_ATTACK, WEAPONBONUSCONDITION_GARRISONED, structure position, `recalcApparentControllingPlayer` | `add_to_contain`, `recalc_garrison_owner` |
| Fire points | `update` -> `matchObjectsToGarrisonPoints`/`trackTargets`: attackers take the free point closest to their victim (pristine, damaged or really damaged GARRISONED model FIREPOINTs); `isPassengerAllowedToFire` | `match_garrison_points`, `garrison_point`, `closest_free_point` |
| Stations | `IsEnclosingContainer = No` (the Fire Base): riders stay in the world and drawn; `positionObjectsAtStationGarrisonPoints` keeps each at a STATIONnn bone of the pristine model (first vacancy, reassigned on `redeployOccupants`); leaving drops it to the ground and it walks off from there | `position_at_stations`, `enclosed` |
| Heal | `HealObjects`/`TimeForFullHeal` through `attemptHealing` | `update_transport` |
| Targeted | `PartitionFilterRejectBuildings`: an occupied container that can attack is acquired | `garrison_can_attack` |
| Exit | `exitObjectViaDoor` (EVAC_BURST_FROM_CENTER), `onRemoving` (point, bonus, held; empty -> original owner) | `garrison_exit`, `garrison_on_removing` |
| Attackers | `AIAttackState::update`: a victim whose team changed and is no longer an enemy is abandoned | `attack_update` |

Ground-position commands are covered in [ATTACK](ATTACK.md#ground-position-attacks).
The attacker's container obstacle never blocks its line of fire
(`attackBlockedByObstacleCallback`).

A garrison whose riders are all STEALTH_GARRISON (Pathfinders, Jarmen Kell, Hijackers),
the first not DETECTED, passes for its original owner to players its owner is not
allied with (`m_hideGarrisonedStateFromNonallies`, `getApparentControllingPlayer`):
PartitionFilterRejectBuildings rejects it as a non-enemy structure, even for computer
players; a player may not order an attack on it; capture and hacking refuse it
(`appearsToContainFriendlies`); and the stealth filter of `findClosestEnemy`, the
Spectre and command-button hunts treats a stealth-held container under an enemy
apparent owner as stealthed. Another player's units may still enter a stealth-held
building without a capacity check (`canEnterObject`), and on contact every rider of
another player is detected and ordered out (`OpenContain::onCollide`). The viewer
draws such a building, on the radar too, in its apparent owner's color, and its
GARRISONED model only for a detected first rider or the real owner's allies. Evidence:
`transport::a_stealth_garrison_passes_for_its_neutral_owner` and the viewer's
`stealth_garrison_keeps_its_neutral_look_for_enemies`.

### Mobile garrisons and initial rosters

A `MobileGarrison` (only TrainEngineVerySlow) puts its riders at its own position
each update (`moveObjectsWithMe`) while it is mobile: not IMMOBILE and not disabled.
Evidence: stock-data `movement::mobile_garrison_carries_its_riders_along_the_rails`.
`InitialRoster` (a template and a count, default one) fills the garrison with riders
on its owner's team as it enters the world. Its only stock user, TrainCar04, lists
none. Tunnel entries count for the
[War School advice](OBJECTS.md#war-school-advice).

## Healing: Ambulance, AutoHealBehavior and heal pads

`AutoHealBehavior` modules heal their owner or nearby friends in pulses; the stock USA
Ambulance (`AmericaVehicleMedic`) carries two that start active (infantry, and vehicles
other than aircraft). Evidence is source-derived plus local stock-data integration:
`skirmish::lobby_allies_share_vision_healing_and_victory` checks an allied Ranger's
radius healing from synthetic initial damage. No stock executable is used as an oracle.
Barracks healing has a stock-data test, `base::barracks_heals_infantry`; Emergency
Repair's single-burst marker has `aircraft::command_center_support_powers`.

### Implemented

| Behavior | Source | Rust |
|---|---|---|
| Activation | UpgradeMux: `StartsActive` (`giveSelfUpgrade`, a random first wake in 1..HealingDelay) or a trigger upgrade (`upgradeImplementation` wakes it) | `heal.rs`, `update_upgrade_modules`, factory constructor draws |
| Radius pulse | `update`: allies, alive, 2D center range, damaged, KindOf any / ForbiddenKindOf none, SkipSelfForHealing; iterator order; `SingleBurst` | `update_auto_heal` |
| Whole player | `AffectsWholePlayer`: each pulse heals the owner's living on-map objects of the kinds that are damaged, then sleeps HealingDelay (`whole_player_auto_heal_pulses_every_damaged_owned_object`) | `update_auto_heal` |
| Healing | `pulseHealObject`: `attemptHealingFromSoleBenefactor` for radius modules, `attemptHealing` for self-healing | `heal_from_sole_benefactor`, `heal` |
| Self-heal wake | `onDamage`: radius-0 modules wake after StartHealingDelay or at once past the soonest heal frame | `auto_heal_on_damage` |
| Seeking healers | `AutoFindHealingUpdate::update`: human players' units return at once; a computer player's (or the neutral player's) idle unit at or below NeverHeal searches every ScanRate for the first closest HEAL_PAD in ScanRange, of any owner, and `aiGetHealed`s there (AlwaysHeal is dead code in the original) | `update_auto_find_healing` |
| Heal pads | `HealContain` (an OpenContain without a capacity test): `canGetHealedAt` (allied infantry, hurt, a finished unsold HEAL_PAD), MSG_GET_HEALED and `privateGetHealed` enter it; full-health units may not enter; `doHeal` gives max/TimeForFullHeal a frame, then the rest, and the healed rider leaves by DOOR_1's exit path | `can_get_healed_at`, `get_healed`, `update_transport` |

### Not ported

The heal pad's contain's rally point is
unreachable in stock data: every HealContain barracks also has a production exit, which
`getObjectExitInterface` returns first, so the healed rider walks only its exit path.

## Hazard cleanup

`CleanupHazardUpdate` drives the Ambulance and Biohazard Tech through ordinary AI
attacks with a temporary `WeaponSlot` lock. Their otherwise unselectable cleanup
weapons use the existing projectile, armor, splash, reload and damage path; this
removes poison fields through damage rather than deleting them directly.

| Lifecycle | Original source | Rust |
|---|---|---|
| Creation | `CleanupHazardUpdate::onObjectCreated` caches the unbonused weapon range | `objects/cleanup.rs::cleanup_created` |
| Passive acquisition | `scanClosestTarget` uses the partition's single closest-object query, `CLEANUP_HAZARD` and same-map-status filters, with no ownership filter | `cleanup_scan` |
| Scan and attack | `update` counts down `ScanRate`; `fireWhenReady` preserves the in-range latch and reacquisition delay, then attacks when idle or busy | `update_cleanup`, `cleanup_fire` |
| Area command | `CleanupAreaPower::doSpecialPowerAtLocation` sets the location and `MaxMoveDistanceFromLocation`, then moves there without consuming recharge | `objects/special_power.rs`, `cleanup_area` |
| Area lifecycle | `update` holds `AI_BUSY`, searches within `ScanRange` plus the area radius, abandons the area on a new non-idle player/script order, and returns to the click when no hazard remains | `update_cleanup`, `cleanup_move` |

The original `AIAttackApproachTargetState` prevents human units from chasing targets
acquired by AI commands. Cleanup attacks retain this rule even in area mode: a human
Ambulance reaches the clicked position and cleans within weapon range, but a distant
hazard can keep the area search active without drawing it away. Computer-controlled
cleaners can pursue hazards and return. The original updater does not explicitly
issue idle when the area becomes clear; its `AI_BUSY` hold can remain.

Evidence is source-derived and local integration with stock definitions. Installed
`transport::cleanup_*` gameplay tests cover both cleanup weapons and friendly/enemy
toxin, the human no-chase rule, computer pursuit/return and the area search boundary,
replacement by a player move and reissuing the ability, and losing/replacing a cleaner.
These are headless tests, without stock-executable or user visual comparison.

The spray is drawn by the generic paths: CleanupHazardProjectileStream's
W3DProjectileStreamDraw ([PROJECTILE](PROJECTILE.md#projectile-streams)), the weapon's
FireFX and ProjectileDetonationFX, and its looping FireSound. The area ability has no
sound of its own. The source's forced `WEAPONSET_VETERAN` selection has no effect on these stock units,
which only define a `NONE` weapon set; custom cleanup units with distinct veteran
weapon sets are unsupported.

## Tunnel networks

`TunnelContain` shares one `TunnelTracker` per player: riders are listed on the first living built
tunnel, up to GameData `MaxTunnelCapacity`, and may leave by any tunnel through OpenContain's
exit (`exitObjectViaDoor`: the ExitStart/ExitEnd bones, else the tunnel's position, with the end
adjusted to a free spot; TunnelContain's `scatterToNearbyPosition` is never called). Each
tunnel heals the riders over `TimeForFullHeal`. The last tunnel to die destroys them; otherwise they
move to another tunnel, and selling the last one lets them out. Aircraft stay out.

The tracker keeps a nemesis (`updateNemesis`): the first vehicle, structure, infantry or
aircraft reported while it has none, refreshed when reported again and forgotten 4
seconds later or once dead or undetected stealth (`getCurNemesis`). A tunnel reports an
enemy that damaged it in the last second (`TunnelContain::update`). AI_GUARD_TUNNEL_NETWORK
(`AITNGuardMachine`, from TEAM_GUARD_IN_TUNNEL_NETWORK) walks to the player's closest
tunnel and enters it (the return state is an AIEnterState, and `getEnterTarget` keeps
the tunnel while guarding). Every GuardEnemyScanRate it looks for the team's common
target, the nemesis, a tunnel's own victim or an enemy that damaged a tunnel within the
scan rate (which becomes the team target and the nemesis). A rider then leaves in a hurry
by the tunnel closest to its target; a unit outside attacks until GuardChaseUnitsDuration
ends (`TunnelNetworkExitConditions`), scans once more around itself when its target is
gone, and returns. A rider whose attack starts while inside waits there for the chase
time. Its first idle-scan `m_scanForEnemy` is uninitialized in the original and is taken
as set. The hurried exit (`exitObjectInAHurry`) follows its exit path in a ten-second
temporary state (`doQuickExit`), so the guard state survives it. Crates are not picked
up. Evidence `abilities::script_rebels_guard_in_the_tunnel_network`.
