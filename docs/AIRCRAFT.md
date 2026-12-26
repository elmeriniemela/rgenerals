# Helicopter aircraft (Comanche)

USA Airfields produce Comanches at their helipad; the helicopter lifts off with its
HOVER locomotor, flies where ordered and attacks ground targets with both weapons. Evidence is source-derived plus the stock-data
`aircraft::` gameplay tests; no stock executable has been used as an oracle.

## Lifecycle

| Step | Source | Rust |
|---|---|---|
| Queue | `ParkingPlaceBehavior::shouldReserveDoorWhenQueued`/`hasAvailableSpaceFor`: PRODUCED_AT_HELIPAD needs no space; a runway aircraft reserves its parking space's door when queued and is refused without a free one ([parking](#runway-jets-parking)) | `queue_unit` |
| Exit | `reserveDoorForExit` -> DOOR_NONE_NEEDED (no door animation); `exitObjectViaDoor`: HeliPark01 bone position and Z rotation, then `aiMoveToPosition` to the rally point, else the bone | `production::Exit::Helipad`, `exit_helipad`, `heli_park` |
| Lift off | `JetAIUpdate::aiDoCommand` -> `getProducerLocation`: no reserved parking space, so air locomotion is allowed and LOCOMOTORSET_NORMAL chosen before the move | `ModuleData::AiUpdate { jet }` |
| Fly | HOVER locomotor and aircraft paths ([LOCOMOTOR](LOCOMOTOR.md#airborne-hover-chinook)) | shared |
| Update | `JetAIUpdate::update` never sleeps; `ParkingPlaceBehavior::update` runs every frame (empty healing list) | scheduler |

Until ordered to land ([Landing at an airfield](#landing-at-an-airfield)) a helicopter's
`JetAIUpdate` takeoff/landing flags, pending commands and reload states stay unused
(the Comanche never returns to base when idle), so it behaves as the base AI. Locomotor sets are literal: every
`chooseLocomotorSet` change constructs the set's locomotor (with its random draws), so
`onObjectCreated` switches to SET_TAXIING and `getProducerLocation` (first command or
update) back to SET_NORMAL; a JetAIUpdate never does ground movement.

## Air attacks

| Step | Source | Rust |
|---|---|---|
| Weapon slots | `WeaponSet`: every slot whose weapon is in the ported subset keeps its own `Weapon` state (clip, next-shot frame, reload); `chooseBestWeaponForTarget` sets the current weapon, which fires, ranges and pre-attacks | `SlotWeapon`, `Definitions::slot`, `Object::current_slot`/`slots` |
| Idle reload | `FiringTracker::shotFired`/`update`: `AutoReloadWhenIdle` after the last shot forces `reloadAllAmmo(TRUE)` | `shot_fired`, `update_firing_tracker` |
| Approach | `computeAttackPath`: an airborne flyer does not pathfind; `Weapon::computeApproachTarget` (90% of the range along the 2D boundary vector) and, for HOVER, `Pathfinder::adjustTargetDestination`; a one-leg path | `AttackQuery::approach_target`, `adjust_aircraft_target_destination`, `compute_attack_path` |
| View | `outOfWeaponRangeObject` and the approach skip the obstacle view check unless doing ground movement | `attack.rs`, `motion.rs` |
| Aim | A zero-rate turret falls through to the body's aim (`AIAttackAimAtTargetState`); a locomotor with a nonzero MinSpeed (WINGS) cannot turn in place (`m_canTurnInPlace`), so it steers explicitly at the victim every frame and keeps that goal on exit | `Ai::set_turret`, `Turret::turns`, `AttackTarget::turn_in_place` |
| Missiles | Per-slot `WeaponLaunchBone` launch data; the missile starts from the flying launcher's transform | `ProjectileSpec::extra_launch`, `launch_projectile` |

`aircraft::comanche_attack` covers both weapons;
`aircraft::raptor_steers_at_its_victim_between_missiles` lands all four Raptor missiles
on a Crusader off the takeoff line; a missile launches through the launcher's whole
transform, its pitch and bank included. Not ported: contact weapons. An aircraft inside its weapon's
minimum range retreats to the far side of the victim at the mean of both ranges plus
both radii, clipped one cell inside the map (`computeApproachTarget`,
`clipToTerrainExtent`); `aircraft::raptor_too_close_to_its_target_flies_past_before_firing`
covers it.
The Comanche turns its body to aim ([ATTACK](ATTACK.md#turning-to-aim)).
`TurretAI::setTurretTargetObject` accepts only the selected weapon's controlled
slot: the Comanche's fake turret controls its cannon, not its missiles.
Local integration `aircraft::comanche_repeated_attack_and_move` covers repeated
infantry attacks, targets behind the helicopter and interrupted missile attacks.

## Runway jets: parking

Runway jets (`NeedsRunway`, the Raptor) load their JetAIUpdate with the
JetAIStateMachine states.

| Step | Source | Rust |
|---|---|---|
| Spaces | `buildInfo`: NumRows x NumCols spaces from RunwayNParkMHan/RunwayNParkingM/RunwayNPrepM bones, runways from RunwayStartN/RunwayEndN (world = airfield transform); `purgeDead` | `parking_spec`, `parking_state` |
| Queue | `queueCreateUnit`: a runway aircraft reserves a space's door (`reserveDoorForExit`) or is refused; cancel unreserves it | `queue_unit`, `reserve_door_for_exit`, `unreserve_door_for_exit` |
| Doors | ProductionUpdate's four `DoorInfo`s: opening/waiting/closing per door, `setHoldDoorOpen` while a jet holds its space | `update_doors`, `set_hold_door_open` |
| Exit | `exitObjectViaDoor`: the space takes the new jet, `reserveSpace`/`calcPPInfo`, created in its hangar at the hangar bone's heading, then `aiFollowExitProductionPath([parkingSpace])` | `exit_parking`, `reserve_space`, `pp_info` |
| Producer location | Holding a space at its airfield: no air locomotion, the taxiing set | `jet_producer_location` |
| Taxi | `JetOrHeliTaxiState(FROM_HANGAR)` over `AIMoveOutOfTheWayState`: path [position, parking space], ultra-accurate locomotor (double turn rate, 0.5 extra friction) | `ai/jet.rs`, `Motion::enter_out_of_the_way`, `Path::preset` |
| Orient | `JetOrHeliParkOrientState`: placed on the space, turned to its heading | `jet_orient_update` |
| Reload | `JetOrHeliReloadAmmoState`: the longest reload biased by emptiness, clips refilled in proportion | `jet_reload_update` |
| Delete | `JetAIUpdate::onDelete` releases the space | `destroy` |

`aircraft::raptor_takeoff` covers two Raptors filling spaces 1 and 2. Each JetAIUpdate
update lifts the drawable (`setInstanceMatrix`) to MinHeight above the terrain while the
jet is in a JetAIUpdate state, on the ground, without air locomotion or on a carrier deck,
so parked and taxiing jets sit on the tarmac; the airfield's landing-deck offset is
added to MinHeight. Weapons with
`AutoReloadsClip = RETURN_TO_BASE` stay OUT_OF_AMMO when empty.

## Runway jets: takeoff and flight

| Step | Source | Rust |
|---|---|---|
| Order while parked | `JetAIUpdate::aiDoCommand`: without air locomotion (or while taking off/landing) a move or attack order is stored as pending and the machine goes to TAKING_OFF_AWAIT_CLEARANCE. Player, script and skirmish-AI orders all pass it: team recruiting and reinforcement moves, waypoint paths, area and team attacks, guards and stops (`aircraft::script_area_attack_launches_a_parked_raptor`) | `jet_gate`, `order_held`, `JetCommand` |
| Clearance | `JetAwaitingRunwayState`: `reserveRunway` for the space's runway (busy: next in line) | `jet_await_runway_update`, `reserve_runway` |
| Taxi | `JetOrHeliTaxiState(FROM_PARKING)`: (turn point from `intersectInfiniteLine2D`,) runway prep and start | `jet_taxi_enter`, `intersect_infinite_lines` |
| Pause | `JetPauseBeforeTakeoffState` (`AIFaceState` toward the runway end): wait for jets taxiing to takeoff, TakeoffPause, runway transfer to the next in line | `jet_pause_update` |
| Takeoff | `JetTakeoffOrLandingState`: WINGS set with lift 0 growing with the squared runway fraction, precise-Z/ultra-accurate, AIFollowPathState to the runway end and approach point; exit releases the runway (and the space unless kept) | `jet_takeoff_*`, `Follow::enter_with` |
| Pending | Idle (not reloading): the stored order runs | `jet_idle_update` |
| WINGS | `moveTowardsPositionOther` with MinSpeed slowdown, `maintainCurrentPositionWings` circling the maintain position, `handleBehaviorZ` toward the goal height under PRECISE_Z_POS, ultra-accurate lift (2x net accel, 3x lift cap, negative lift), `m_maxSpeed` | `locomotor.rs` |

`aircraft::raptor_takeoff` covers a parked Raptor ordered east.

## Runway jets: sortie and return

An attack order takes off, closes and fires; a jet too close flies to the opposite side
(`computeApproachTarget`'s retreat). When every RETURN_TO_BASE weapon is empty the attack
state fails (`isOutOfAmmo`: every weapon spent) and an idle jet runs RETURNING_FOR_LANDING to the runway approach,
LANDING_AWAIT_CLEARANCE, LANDING (approach, runway end, runway start at reduced speed),
TAXI_FROM_LANDING, the park orient and RELOAD_AMMO; so does `ReturnToBaseIdleTime`, and a
victim lost from the attack state sends it home on its next idle frame
(`notifyVictimIsDead`, `raptor_heads_home_once_its_victim_dies`).
`aircraft::raptor_sortie` covers it. The landing caps the NORMAL locomotor's speed at
MinSpeed (`setMaxSpeed(getMinSpeed())`) until the next locomotor set change, so the jet
brakes down the runway and parks later (`raptor_guard_reloads_and_returns`,
`stealth_fighter_sortie`); a landing broken off keeps the cap until it taxis, as in the
original. The first landing runway reservation has no circling pattern
(CIRCLE_FOR_LANDING is not defined).

Guard position, scripted TEAM_GUARD_AREA and TEAM_HUNT orders also go through
`JetAIUpdate::aiDoCommand`: a parked jet takes off with the order pending, and these
orders set ALLOW_INTERRUPT_AND_RESUME_OF_CUR_STATE_FOR_RELOAD (any other ported order
clears it). A busy jet on such an order whose RETURN_TO_BASE weapons are empty runs
RETURNING_FOR_LANDING with the order as its pending command, reloads, takes off again
and resumes it. `aircraft::raptor_guard_reloads_and_returns`,
`script_raptor_hunt_reloads_and_returns` and `script_raptor_area_guard_reloads_and_returns`
cover the three orders. Object guards and AICMD_GUARD_RETALIATE (a retaliating jet)
are resumed the same way, as aiDoCommand lists all five.

Stop (AICMD_IDLE) also goes through `aiDoCommand`: while taking off, landing or turning
into its space the jet stores it as pending, while reloading it finishes reloading first,
and an airborne jet (not helipad-produced) clears its orders and runs
RETURNING_FOR_LANDING. `aircraft::stopping_a_raptor_sends_it_home_and_lets_it_park`
covers stops during takeoff and while turning into the space.

Parked healing follows `ParkingPlaceBehavior::setHealee`/`update`: while idle or
reloading, a jet on the ground (no air locomotion) is listed on its producer airfield,
and leaves the list when it is busy or airborne; every `HEAL_RATE_FRAMES` (6) the
airfield gives each listed aircraft HealAmountPerSecond's share as healing.
`aircraft::raptor_countermeasures` pins a damaged Raptor healing to full. A fully
healed parked helipad aircraft takes off again by itself.

## Landing at an airfield

Right clicking one's own Airfield with airborne aircraft selected sends MSG_GET_REPAIRED
when one is damaged (`canGetRepairedAt`: an airborne aircraft at an FS_AIRFIELD), else
MSG_ENTER (`canEnterObject`'s aircraft case: an airborne aircraft at its own player's
airfield where it holds a space or, for runway aircraft, finds a free one; helicopters
therefore land only to be repaired). Both pass `JetAIUpdate::aiDoCommand` (held while
taking off or landing; a parked jet ignores its own airfield and otherwise takes off
first), then `privateEnter`/`privateGetRepaired` run `doLandingCommand`: a runway jet
reserves a space, a helipad aircraft picks a spot with `findPositionAround` within ten
times the airfield's bounding radius; the airfield becomes its producer (a space at
another one is released) and it runs RETURNING_FOR_LANDING. Helipad aircraft use
`HeliAIStateMachine`: the clearances succeed at once, the park orient is skipped, and
HeliTakeoffOrLandingState steers explicitly (precise height) between the spot and
ApproachHeight above it, within 3 units; landing ends on the taxiing set, then
RELOAD_AMMO and parked healing; taking off releases the space unless it is kept.
Evidence: `aircraft::damaged_comanche_lands_at_the_airfield_for_repair` and
`raptor_ordered_onto_its_airfield_lands`. JetOrHeliReturnForLandingState flies to
the runway approach or helipad spot without adjusting the destination
(`setAdjustsDestination(false)`). As in the original, a runway jet brakes toward
MinSpeed at only its Braking rate, so it often ends the landing path (judged in 2D)
still high above the runway end and sinks slowly under the taxi state's
ultra-accurate friction before taxiing (`raptor_countermeasures`,
`aurora_sortie_outruns_patriot`). The landing state plays MiscAudio
AircraftWheelScreech once the jet comes within 0.25 of the ground (plus the deck offset). Fast diagonal returns come from the
`getForwardSpeed2D` quirk ([LOCOMOTOR](LOCOMOTOR.md)).

## Losing the airfield

| Step | Source | Rust |
|---|---|---|
| Parked jets | `ParkingPlaceBehavior::onDie` (`killAllParkedUnits`): occupants on the ground, or taking off or landing even aloft, are killed | `kill_all_parked_units` |
| Rehome | `JetOrHeliReturnForLandingState::onEnter` with a dead or sold producer: clear it, then `findSuitableAirfield` (closest allied, finished, unsold FS_AIRFIELD where a space can be reserved; its filter reserves a space at each airfield it accepts on the way) | `jet_rehome_for_landing` (run where the state is entered), `suitable_airfield` |
| Return | No airfield: RETURN_TO_DEAD_AIRFIELD flies (adjusting the destination) to `m_producerLocation`, the airfield's position at the jet's first update | `jet_dead_airfield_return_enter` |
| Circle | CIRCLING_DEAD_AIRFIELD: no locomotor goal (WINGS circling), OutOfAmmoDamagePerSecond x max health per second (unresistable), a new airfield search every 30 frames that sets the producer and goes idle | `jet_circling_*`, `Effects::{out_of_ammo_damage, rehome}` |
| Mid-landing | Awaiting clearance, landing and taxiing skip their step without an airfield; the park orient fails, leaving the jet idle on its taxiing locomotor | `ai/jet.rs` |

Evidence: `aircraft::raptor_rehomes_after_losing_its_airfield`,
`raptor_without_an_airfield_circles_until_destroyed`, `parked_raptor_dies_with_its_airfield`.

## Aircraft carriers

`FlightDeckBehavior` replaces the carrier's AIUpdateInterface and parking place. Its
bones come from the default model's pristine transforms; spaces are sorted runway 1
space 1, runway 2 space 1, runway 1 space 2, and so on.

| Step | Source | Rust |
|---|---|---|
| Payload | `buildInfo`: one PayloadTemplate aircraft per space at its bone, owned by the carrier's player, produced by it and marked DECK_HEIGHT_OFFSET | `deck_build_payload` |
| Deck height | DECK_HEIGHT_OFFSET raises the jet's physics ground and the locomotor's airborne test by LandingDeckHeightOffset; friction applies while taxiing; the instance lift also applies on the deck; a deck jet dies its ground death even aloft; it cannot enter an airfield at or below the deck height | `deck_ground_offset`, `update_physics`, `run_locomotor`, `on_die`, `can_enter` |
| PPInfo | `calcPPInfo`: the space is both prep and parking spot; the takeoff exit and landing approach lie 0.75 of each strip beyond it at ApproachHeight plus the deck height; the runway holder starts at its space | `deck_pp_info` |
| Runways | `reserveRunway`: takeoff only from a front space, landing from any space of the runway | `deck_reserve_runway`, `deck_runway_available` |
| Taxi | `JetOrHeliTaxiState` on a deck: from the hangar along the creation bones after the first (or straight to the new space when reassigned), to takeoff only if the runway start differs, after landing along the taxi bones to the best space; TO_PARKING and FROM_HANGAR keep appending a better space; a jet awaiting takeoff moves up when it can | `jet_taxi_enter`, `jet_taxi_to_parking_enter`, `jet_taxi_update`, `jet_await_runway_update` |
| Best space | `calcBestParkingAssignment`: the first free space ahead on the jet's runway without a parked jet in between; the check purges pending landings of jets ahead that cannot give up their space | `deck_best`, `deck_promote` |
| Cleanup | Every ParkingCleanupPeriod, one idle or reloading plane per runway moves up into the free space ahead (REASSIGN_PARKING, taxi from the hangar), then HumanFollowPeriod until the next | `update_deck` |
| Replacement | An empty space queues a free PayloadTemplate (one at a time, ReplacementDelay plus DockAnimationDelay apart); it appears at the runway's first creation bone and taxis to the first empty space | `queue_unit_for_free`, `exit_deck` |
| Orders | `aiDoCommand`: a player or script attack, force attack, attack position, attack-move, guard position or stop becomes the designated order; it goes to every jet able to give up its space, through `JetAIUpdate::aiDoCommand` (a parked jet takes off first); the carrier never acts. A forced attack is replayed after takeoff unforced | `Ai::command`, `deck_command`, `deck_order_plane` |
| Launch | Each runway's front jet, in position with a takeoff order, raises the ramp (DOOR_2/3 OPENING), launches after LaunchRampDelay and lowers it after LowerRampDelay; LaunchWaveDelay between waves; a lost attack target clears the order | `update_deck`, `deck_flags` |
| No aircraft | NO_ATTACK while the deck is empty | `is_able_to_attack` |
| Catapult | CatapultFireDelay after each launch, and once on the first update (the frames start at 0), Runway<n>CatapultSystem fires at the runway start (the game client spawns it) | `Notice::DeckCatapult` |
| Death | `killAllParkedUnits` (the carrier is immortal in stock data) | `kill_all_parked_units` |
| Capture | `defectAllParkedUnits` for airfields and decks: grounded occupants defect, airborne ones lose their space and producer; deck height counts as airborne (`isAboveTerrain`); the captured structure's mines defect too | `defect_all_parked_units`, `capture_object` |

Evidence: synthetic `flight_deck::tests::deck_builds_its_payload_and_serves_the_carrier_runways`,
`deck_promotes_a_jet_into_a_freed_space_ahead` and
`carrier_commands_designate_its_aircraft_order` and
`capture_defects_grounded_aircraft_and_frees_the_others` and
`launch_fires_each_runway_catapult_once`; local integration: USA02's scripted carrier
launches, strikes, lands and parks its Raptors.

## Shot down

The Patriot's anti-air slot fires at hovering helicopters through the same per-slot
weapons. `HelicopterSlowDeathBehavior` extends the slow death:

| Step | Source | Rust |
|---|---|---|
| Begin | Base draws, then the blade fly-off draw (`GameLogicRandomValueReal` truncated to frames), spiral start at the current heading, `setMaxLift(-gravity * (1 - FallHowFast))`, `setMaxBraking` | `begin_heli_death`, `Locomotor::set_max_lift` |
| Fall | The dead AI keeps driving a `LocomotorWorksWhenDead` locomotor with no goal (`AIDeadState::update`), so hover lift is capped below gravity | `Motion::works_when_dead` |
| Spiral | Each frame until grounded: pre-rotate by the self spin (ping-ponging between Min/MaxSelfSpin every SelfSpinUpdateDelay), motive force along the orbit angle, damping; blade FX and OCL when the timer runs out, at BladeBoneName in the dead copter's RUBBLE state model (the Comanche's AVComanche_D) | `update_heli_death` |
| Crash | At ground + 1: hit-ground OCL and DISABLED_HELD; after DelayFromGroundToFinalDeath the final OCL, the FinalRubbleObject at the copter's transform, destruction | `update_heli_death`, `create_rubble` |

`aircraft::patriot_comanche` covers the fall and crash.

`JetSlowDeathBehavior` (Raptor, Aurora, Stealth Fighter, the power planes): a jet that
dies not significantly above the ground (parked, taxiing) runs `OCLOnGroundDeath` and is
destroyed at once, whatever its death type. In the air the slow death begins: the initial
OCL, `setMaxLift(-gravity * (1 - FallHowFast))` and `setMaxTurnRate(0)` on the current
locomotor, so it keeps flying its heading while it falls (the original's lift order: a
negative maximum beats the zero floor). Each frame it rolls at RollRate (scaled by
RollRateDelta), runs the secondary OCL once DelaySecondaryFromInitialDeath has passed while
still airborne, and on touching the ground runs the hit-ground OCL and starts PitchRate;
DelayFinalBlowUpFromHitGround later the final OCL and destruction. Each OCL comes with
its FX list (`FXOnGroundDeath`, `FXInitialDeath`, `FXSecondary`, `FXHitGround`,
`FXFinalBlowUp`, doFXObj), as do the helicopter's: FXBlade and OCLBlade at the
BladeBoneName bone (its pristine default-model position through the copter's
transform), FXHitGround and FXFinalBlowUp
(`stock_comanche_crash_plays_its_death_fx`, local integration). Evidence:
`aircraft::raptor_shot_down` (the ground death has no test). The roll and pitch are
simulated but drawn yaw-only. Until it hits, a falling helicopter takes the highest
layer over it (`getHighestLayerForDestination` at z 99999) and a falling jet the
layer closest to its height (`getLayerForDestination`; within 1 above a deck counts
as down), so both crash on bridge decks (local stock-data gameplay
`aircraft::comanche_shot_down_over_a_bridge_crashes_on_the_deck`).

## Countermeasures

`CountermeasuresBehavior` (USA jets after Upgrade_AmericaCountermeasures) is an
upgrade-muxed update module:

| Step | Source | Rust |
|---|---|---|
| Report | `fireWeaponTemplate`: a SMALL_MISSILE projectile fired at a victim with an upgraded module and an AI reports itself; with flares available or active, an EvasionRate draw marks it to divert after MissileDecoyDelay and, with none active, sets the reaction frame (now + ReactionLaunchLatency) | `report_missile` |
| Volleys | `update`: purge removed flares; airborne, with flares left, the exact reaction frame launches a volley, then every DelayBetweenVolleys; ReloadTime refills after it is spent | `update_countermeasures` |
| Flares | `launchVolley`: VolleySize flares over ±VolleyArcAngle around the heading at the jet, given its velocity and a motive force of speed x VolleyVelocityFactor (-10 when nearly still) | `launch_volley` |
| Diversion | `MissileAIUpdate::update`: on the frame, `m_noDamage` and a move to the newest live flare (`calculateCountermeasureToDivertTo` never steps past a live flare); a no-damage detonation only runs the weapon's OCL | `update_missile`, `countermeasure_to_divert_to` |
| Reload | `JetOrHeliTaxiState(TO_PARKING)::onEnter` refills the flares | `Effects::reload_countermeasures` |

The flare's `CountermeasureFlareLocomotor` (HOVER, negative PreferredHeight, Extra2DFriction)
loads with the other airborne locomotors. Evidence: `aircraft::raptor_countermeasures`.
A jet on its SUPERSONIC set reports no missiles. Subset: with an empty flare list the
original's out-of-range iterator is not reproduced.

## Attack and return locomotor sets

`JetAIUpdate::chooseLocomotorSet` overrides every set choice (`effective_set`): without
air locomotion the taxiing set, else AttackLocomotorType while `m_attackLocoExpireFrame`
is set, else ReturnForAmmoLocomotorType while `USE_SPECIAL_RETURN_LOCO` is set, else the
requested set. Each update (`jet_attack_locomotor`) an attacking jet pushes the attack
expiry to now + AttackLocomotorPersistTime and the attackers' miss expiry to now +
AttackersMissPersistTime, clears them once passed, and re-chooses the set. The
out-of-ammo return sets `USE_SPECIAL_RETURN_LOCO`; only the idle-timer return clears it,
so a reloaded Aurora also takes off on its SLUGGISH set. The takeoff and landing states
read the set with air locomotion already allowed (`flying_set`).

While the miss window lasts, `getSneakyTargetingOffset` is the 2D heading times
SneakyOffsetWhenAttacking (`sneaky_offset`): shots at the jet aim at that point beside
it instead (no victim, no scatter or homing), and `shouldProjectileCollideWith` lets
nothing collide with it. An airfield holding the intended victim's parking space does not
stop projectiles either. Evidence: `aircraft::aurora_sortie_outruns_patriot` (SUPERSONIC
attack, Patriot misses, SLUGGISH return and reload) and `aircraft::stealth_fighter_sortie`
(normal sets; a built Stealth Fighter needs SCIENCE_StealthFighter).

A dying helicopter or jet whose last collision (`PhysicsBehavior::m_lastCollidee`) was
shrubbery crashes as if it had hit the ground (`hitATree`);
`aircraft::comanche_shot_down_over_palms_crashes_into_them` covers it.

## Not ported

JetAIUpdate's lock-on (LockonTime, its cursor and tick sound; no stock jet sets
LockonTime). The attached smoke trail and the death loop
are the game client's. The Comanche uses condition-selected
rotor clips, including its damaged model; its canopy's environment mapping is drawn
with stored UVs and later material passes are skipped.

## Bunker Buster missiles

`BunkerBusterBehavior` remembers its missile's victim and acts on missile death
after `UpgradeRequired` is owned. The Stealth Fighter's Airfield upgrade enables
`Upgrade_AmericaBunkerBusters`: garrison and tunnel occupants are forced out and
take 100 damage using `OccupantDamageWeaponTemplate`'s damage and death types.
`ShockwaveWeaponTemplate` fires from the victim, or the missile if the victim is gone.
Without the upgrade,
ordinary missile damage leaves the occupants inside. Source-derived and local
integration evidence: `aircraft::stealth_fighter_busts_a_bunker` buys the upgrade
through its command button and compares upgraded and ordinary sorties.
`DetonationFX` plays on the victim (else the missile) before the shockwave, and
`CrashThroughBunkerFX` plays on a missile killing itself in the bunker on frames
where the frame number modulo `CrashThroughBunkerFXFrequency` is 1
(`aircraft::bunker_buster_plays_its_crash_and_detonation_fx`). The seismic terrain
heave is compiled out of the original (`DO_SEISMIC_SIMULATIONS`). `CaveContain`
occupants are not ported; no stock template has a CaveContain.

## Payload delivery

`objects/payload.rs` ports the `DeliverPayload` nugget, `DeliverPayloadAIUpdate`,
`ParachuteContain`, `HeightDieUpdate`, and weapons fired by name
(`FireWeaponUpdate`, `FireWeaponWhenDeadBehavior`, `FireWeaponWhenDamagedBehavior`,
the `FireWeapon` nugget). Stock
Paradrop, Daisy Cutter/MOAB, A-10 missile and supply-crate runs deliver through them.
FireWeaponUpdate's isOkayToFire holds the weapon on a site under construction and for
ExclusiveWeaponDelay after the object's own last shot (`getLastShotFiredFrame`, 0
before any; the Microwave and ECM tanks). An OCLSpecialPower with
OCLAdjustPositionToPassable (Paradrop, Rebel Ambush) first moves a location target to
the nearest clear ground-layer pathfind cell within 500 (`findPositionAround` with
FPF_CLEAR_CELLS_ONLY), so a drop aimed over water lands on the nearest bank
(`aircraft::paradropped_rangers_land_on_a_bridge_deck`).
The transport flies on its own locomotor and physics: it starts at its preferred height
(StartAtPreferredHeight) and, with StartAtMaxSpeed, at full speed. Its state machine
issues AI moves:
approach `moveTo` (failing if the AI idles), deliver (DOOR_1 opening, DoorDelay, then
one exit per DropDelay), consider a new approach `2.2 × minTurnRadius` ahead, recover
from off the map at the closest edge point, and head off map (self-destruct, or fly
1.2 extent diagonals ahead, ultra-accurate, refusing commands, killed when it must turn
back). Each exit gets DropVariance and DropOffset. A parachute with ParachuteDirectly
gets the delivery target as its landing override; any other item with an AI moves to
the transport's `moveTo`. Items carry the transport's velocity with
InheritTransportVelocity. A visible payload gets the transport's velocity times its
mass as a motive force and ExitPitchRate times its center of mass offset as a pitch
rate. Payloads with `Locomotor = SET_NORMAL None` ignore the move ("a lot of bombs don't
have locomotors"). `TransportContain` releases a rider at its `ExitBone` (the planes'
WeaponA01 bomb bay, a pristine default-model bone through the plane's transform;
`templates::tests::transport_planes_have_their_exit_bone`), facing like the container
(`OrientLikeContainerOnExit`) and, with `KeepContainerVelocityOnExit`, with the
container's velocity times the rider's mass as a motive force and ExitPitchRate times
its center of mass offset as a pitch rate. So a Fuel Air bomb or Leaflet canister glides
on to the target and pitches down. `HeightDieUpdate` kills its object, after
InitialDelay and outside any container, once it is below TargetHeight above the terrain
(with TargetHeightIncludesStructures, the bridge deck under it or the tallest structure
within its bounding circle) and, with OnlyWhenMovingDown, lower than last frame;
SnapToGroundOnDeath (or being below the terrain) puts it on the ground. The Fuel Air
bomb dies 50 above the ground; its gas, created there, dies at 40 and its
SlowDeathBehavior detonates. Evidence: `aircraft::fuel_air_bomb_detonates_over_its_target`.
`update`'s dive logic runs before the AI: within DiveStartDistance (2D) of the target
the transport is diving until DiveEndDistance (3D) with a precise Z position; the dive
plays its StartDive per-unit sound there (the A-10's A10ThunderboltDive). While its
physics velocity climbs under 5 it temporarily locks StrafingWeaponSlot and fires it
when ready, at a point sweeping from the target ahead by the dive ratio (the A-10's
Vulcan), and each such frame plays StrafeWeaponFX at that point whether or not the
weapon fired (the A-10 strike's FX_DamageTankStruckSmallArms). A `FireWeapon` delivery fires the transport's current weapon, when ready, at the
target plus DropOffset for each payload item and destroys the item (`DeliveringState::update`;
only the unreferenced SUPERWEAPON_NapalmStrike list sets it). HeightDieUpdate's
DestroyAttachedParticlesAtHeight is not modelled: only the four bomb gases set it, and
they have no draw module and no particle system attached by their ignite FX, so there is
nothing to destroy. Temp weapons deal blast
damage at once. Delivered objects set the `SpecialPowerCompletionDie` creator (see
[SCRIPTS](SCRIPTS.md#faction-script-calls)). The nugget's DeliveryDecal of
DeliveryDecalRadius shows at the target from `deliverToPosition` until
HeadOffMapState (`killDeliveryDecal`), only to the owner when
OnlyVisibleToOwningPlayer (the Daisy Cutter case of the Spectre test below).

`FireWeaponWhenDamagedBehavior` fires, at the object's own position, the weapon of its
current body damage state: a reaction weapon when a hit of one of its DamageTypes
lowers its health by at least DamageAmount, and a continuous weapon every frame it is
ready. Each weapon keeps its own clip and between-shot delay, reloaded from the
object's creation (`reloadAmmo`). Stock Chemical and Pharmaceutical factories leak
poison fields once damaged; the Battleship's bogus target and avalanche chunks also use
it. Evidence: `combat::damaged_chemical_factory_leaks_poison`. Not ported: an upgrade
that activates the behavior after creation does not wake its continuous weapons (every
stock user StartsActive).

`ParachuteContain::update` holds while the canopy is aboard. It fudges a start height
less than two ParachuteOpenDist above the ground. It opens once the canopy has moved
ParachuteOpenDist from there; the test is `fabs`, so an ejected pilot thrown upward
opens on the way up. On opening it plays ParachuteOpenSound and moves the canopy's AI to
the landing override, ultra-accurate and without destination adjustment, or else to a
clear spot within 100 (`findPositionAround`). Each frame it chooses the free-fall or
parachute locomotor set (FreeFallLocomotor brakes at 0, which the original accepts).
After opening, the landing override's 2D CloseEnoughDist is 10. The canopy sways on the
locomotor's pitch/roll stiffness and damping, from random PitchRateMax/RollRateMax
rates, damped by LowAltitudeDamping once the rider is within 20 of the ground. The sway
is the drawable instance matrix (`calcSwayMtx`) of the canopy, about its PARA_COG, and
of the held rider. The rider hangs from PARA_ATTCH by its PARA_MAN, clamped above the
ground; both are pristine default-model bones, and the per-condition model is ignored.
Each frame the canopy and its rider take the highest layer at or below the canopy, so
they land on bridge decks. An empty canopy dies, and so does a ground-layer canopy
within KillWhenLandingInWaterSlop (10) of a water surface. The ground collision
(`onCollide(NULL)`) releases the rider and kills the canopy (its SlowDeathBehavior
sinks it). `onRemoving` places the rider. The rider hunts for a skirmish AI and idles
for a human. On the ground layer within the slop of a water surface it drowns
(`DAMAGE_WATER`, DEATH_FLOODED; `aircraft::paradropped_ranger_over_water_drowns`). It
dies off the map or on a cliff, water or impassable cell of its layer, so a deck over
water is safe. Objects without a
mover (canopies, mines, debris) keep their own layer for physics (`Object::m_layer`).
Local stock-data gameplay `aircraft::paradropped_rangers_land_on_a_bridge_deck`.
`ParachuteContain::onContaining` gives the rider `FREEFALL`; opening the canopy
replaces it with `PARACHUTING` on rider and parachute. Removal on landing clears
both rider conditions. If an airborne canopy dies, `ParachuteContain::onDie`
releases its rider before the inherited death filter, applies `FreeFallDamagePercent`
(default 50%) of maximum health as `FALLING` damage with `SPLATTED` death and the
original attacker's identity, then wakes the rider's fall physics. Physics supplies
`DISABLED_FREEFALL` and `FREEFALL` until ground contact, applies landing damage and
clears the fall state. Deleting a canopy destroys any riders still contained.
The shared primary/auxiliary draw path consumes these flags.
Source-derived synthetic tests in `objects::payload::tests` cover airborne release,
maximum-health damage, attacker attribution, death filters, landing and deletion;
`physics::fall_flags_override_ground_sticking_and_clear_on_landing` covers both
fall flags. Stock AmericaParachute is `UNATTACKABLE`; ordinary attacks cannot
trigger this destruction path. Source-derived local integration: the headless game client test
`pilot_conditions_follow_canopy_opening_and_landing` follows a stock veteran
Comanche's pilot through the two descent phases and ground release;
`aircraft::veteran_comanche_pilot_parachutes_down` covers ordinary canopy landing.
Evidence: source-derived with stock-data `play` tests
`aircraft::command_center_strike_powers` (A-10, Paradrop, Daisy Cutter through their
Command Center buttons; the A-10's missiles fly at the target's given height, which
the original's GUI takes from the terrain), `aircraft::leaflet_drop_disables_enemies`
and `aircraft::supply_drop_zone`.

`SmartBombTargetHomingUpdate` retains the delivery target and, each frame, multiplies
the bomb's horizontal distance from it by `CourseCorrectionScalar` (stock MOAB
0.99), preserving its height for the falling physics. `aircraft::moab_homes_onto_its_target`
researches MOAB at the Strategy Center, calls the Command Center's power and checks
the falling bomb's correction and blast (source-derived and local integration).

## Spectre Gunship

The Command Center's Spectre power deploys its aircraft, selects it, inserts it
into an orbit, fires its cannons and departs when OrbitTime expires. Right click
with the ship selected to redirect its fire. The destination is constrained to
AttackAreaRadius minus TargetingReticleRadius around the original power location;
it does not move the orbit's center. Science, construction, disable and shared
recharge checks use the existing special-power command path. The deployment update
stays awake each frame until sold, under construction or dead, as in the source.

| Step | Original source | Rust |
|---|---|---|
| Deploy | `SpectreGunshipDeploymentUpdate::initiateIntentToDoSpecialPower`: chosen map edge, preferred height, heading toward the target, producer, power triggers and selection | `objects/spectre::initiate_spectre` |
| Insert | `SpectreGunshipUpdate::initiateIntentToDoSpecialPower`: PANIC set, AllowInvalidPosition and UltraAccurate, create and paralyze the cannon | `start_spectre`, shared locomotor/physics and precise airborne paths |
| Orbit | `SpectreGunshipUpdate::update`: blend radial and counterclockwise tangent directions with the clamped insertion slope; enter NORMAL and start the orbit timer inside GunshipOrbitRadius | `update_spectre` |
| Acquire | Live enemies on the same map status, detected, visible, attackable and far enough from the ship; closest bounding sphere in the reticle first; only non-human controllers search the wider attack area | `spectre_target` |
| Cannons | Each HowitzerFiringRate frame: order the cannon to attack the victim or current strafe point, fire a fresh howitzer after the follow counter passes HowitzerFollowLag; while firing, advance the strafe point by StrafingIncrement | shared object/position attack, turret and projectile launch paths |
| Attach | `HelixContain` keeps a portable structure separately from its passenger list, non-enclosed and in the partition, positions and orients it every update, mirrors body damage states and kills/deletes it with the carrier | `HelixPortable`, `update_helix_portable`, damage/death/delete callbacks |
| Redirect | `MSG_DO_SPECIAL_POWER_OVERRIDE_DESTINATION`, `setSpecialPowerOverridableDestination`: update the cursor destination while active and enabled | shared message dispatch and game client right click |
| Depart | Clean up the cannon, fly forward on PANIC until outside the border-inclusive extent, destroy the ship | `update_spectre`, ordinary destruction removes selection |

Quirks retained: the howitzer's random XY offsets are integer draws; target acquisition
uses the global frame modulo, not time since insertion; the strafe/follow logic depends
on a configured particle template even though particles are not drawn. Script-forced
initialization sets only the initial center and retains the other targeting coordinates.
The deployment module's extra off-map offset (`m_gunshipOrbitRadius`) is neither
initialized nor parsed in the source; that undefined offset is taken as zero.

Evidence is source-derived behavior and local integration in installed `play` tests:
`aircraft::spectre_gunship_deploy_retarget_and_depart` (including science/recharge
rejection, constrained retargeting and cleanup), `spectre_gunship_shot_down_cleans_up_its_cannon`
and `spectre_gunship_ai_acquires_across_the_attack_area`. The AI targeting check disables
its base/unit construction through scripts to isolate the power.

The owner sees the AttackAreaDecal around the initial target and the
TargetingReticleDecal at the constrained destination (`createRadiusDecal` with
OnlyVisibleToOwningPlayer) until departure. Each howitzer shot plays the HowitzerFire
unit sound, and an accepted redirect plays the ship's VoiceAttack for its local
owner (`setSpecialPowerOverridableDestination`). The ship banks with its WINGS
locomotors' client physics. HelixContain never encloses its portable structure
(`isEnclosingContainerFor`), so the cannon sees and is drawn outside the ship. Its
W3DDependencyModelDraw names AttachToBoneInContainer CHASIS, which AVSGunship lacks,
so it takes the ship's logic transform, draws only while the ship does and imitates
its stealth look. Evidence: local integration
`installed_team_preparation::stock_spectre_shows_decals_banks_and_carries_its_gun`.
A dying ship's update stops (`isEffectivelyDead`), so its decals stay at the
opacity of the frame it died. The Helix's passengers and PayloadTemplateName are
covered in [TRANSPORT](TRANSPORT.md).

## Leaflet Drop

The B-52 drops a `LeafletContainer` (its `Locomotor = SET_NORMAL None` is an empty set, as
in `parseLocomotorSet`). `LeafletDropBehavior` takes its start frame (creation + Delay)
and, before it, its update sleeps forever, so the stock canister acts only in `onDie`
when `HeightDieUpdate` kills it 5 above the ground: `doDisableAttack` gives every enemy INFANTRY or VEHICLE
within AffectRadius (bounding sphere, from the canister's position) DISABLED_EMP for
DisabledDuration. A disabled unit keeps its existing orders but does not run them;
`Object::isMobile` rejects new move orders until recovery. Evidence:
`aircraft::leaflet_drop_disables_enemies`. In the game client the canister's first update
attaches its LeafletFXParticleSystem, and disabled units darken as
[GAME](GAME.md#playing) describes.

## EMP

`objects/emp.rs` ports `EMPUpdate`. A pulse object (from a weapon's detonation OCL or a
power) takes its frame at creation. At StartFadeTime it disables, and at Lifetime it
dies. Its targets are the objects within EffectRadius (bounding sphere, 3D) that are
vehicles, structures or SPAWNS_ARE_THE_WEAPONS. A pulse whose producer's victim is
airborne affects only airborne targets. A non-hardened aircraft in the air is killed
outright. A structure must be a faction structure, and DoesNotAffectMyOwnBuildings
spares its owner's. With DoesNotAffect ALLIES, allied units are spared. Each victim gets
DISABLED_EMP for DisabledDuration. A missed aircraft victim within the radius check
(lengthSqr against radius * 2 or 40², as the original compares) is disabled anyway.
DISABLED_EMP and the Leaflet Drop run `onDisabledEdge` on both edges, as does every other
disabled type ([PARTITION](PARTITION.md#shroud-and-fog)): a pulsed power plant loses its
production and an Internet Center its spy vision until it recovers. The
Superweapon general's Patriot pulses a Humvee from the first hit and keeps it there
(`combat::emp_patriot_disables_a_humvee`). The pulse draws grow from StartScale 5% a
frame toward a target drawn between TargetScaleMin and TargetScaleMax. Until
StartFadeTime it holds StartColor's tint (saturated: color times 2, less 1), and then
attacks toward EndColor (times 5, less 2.5) over the rest of its life. Each victim gets
at least 15 DisableFXParticleSystem emitters, SparksPerCubicFoot of its footprint times
its height (at most 10). Each is placed at random within the footprint under a dome as
tall as the victim, waits 1..=100 frames and lives DisabledDuration less 30 frames. A
downed aircraft takes the disabled tint (`particles::tests::stock_emp_pulse_scales_tints_and_sparks_its_victim`).

## Cash Hack

`CashHackSpecialPower` (China's Command Center): fired at an object, the power triggers
at the victim, and then up to MoneyAmount of the victim owner's money moves to the
firing player. That is the amount of the first UpgradeMoneyAmount science the player
holds, if any. It counts as money earned. A disabled Command Center cannot fire it.
The green GUI:AddCash floats 20 above the Command Center and the red GUI:LoseCash 30
above the victim. Evidence `base::china_cash_hack_steals_from_the_enemy`.

## Battleship bombardment

`FireWeaponPower` (the campaign and shell map battleships): once its ReloadTime has
passed, firing the power triggers it, reloads every weapon at once (`reloadAllAmmo`) and
gives the AI an attack on the spot or object with at most MaxShotsToFire shots
(`abilities::battleship_bombardment_fires_three_shots`). Its AIUpdate sets
`TurretsLinked`: the attack's aim state gives every turret the target (the AltTurret
too, though it controls only SECONDARY), and each shot at a position fires every
weapon slot in order without a readiness check, so a volley is two shells
(AIAttackFireWeaponState's LINKED TURRETS block). An attack on an object fires only
the current weapon, as in the original; FireWeaponPower's own
`setTurretTargetPosition` adds nothing over the linked aim.

## Missile launcher doors

`objects/launcher.rs` ports `MissileLauncherBuildingUpdate` on China's Nuke Silo. The
door starts opening DoorOpenTime before its power's ready frame (`getReadyFrame`) and is
open once the power is ready. Firing the power (`initiateIntentToDoSpecialPower`) holds it
open for DoorWaitOpenTime, and then it closes over DoorCloseTime, or over half the time
to the next ready frame if that is shorter. Each state sets its DOOR_1 model condition
(OPENING, WAITING_OPEN, WAITING_TO_CLOSE, CLOSING). Like other updates, it does not run
while the silo is disabled, including when it is underpowered. Evidence
`base::nuke_silo_door_opens_before_its_missile_is_ready`. Each switch plays the state's
FXList at the silo (DoorOpeningFX, DoorWaitingToCloseFX and the others, `doFXPos`) and,
for a timed state, stretches the door animation over the frames to its timeout
(`setAnimationLoopDuration`). DoorOpenIdleAudio starts when the door opens and stops
at any other state. Evidence local integration
`installed_team_preparation::stock_nuke_silo_door_plays_its_fx_loop_and_idle_sound`.

## Neutron missile

The Nuke Silo's OCLSpecialPower runs `SUPERWEAPON_NeutronMissile`, whose FireWeapon
nugget fires NeutronMissileWeapon from the silo. `objects/neutron.rs` ports that temp
projectile weapon for a shell with `NeutronMissileUpdate`. Its first update places the
missile at the silo's PRIMARY launch bone (`RockPos`) and credits its kills to the
silo. It then rises on the SpecialSpeedTime curve and flies straight on for
DistanceToTravelBeforeTurning. After that it turns at MaxTurnRate toward the point
TargetFromDirectlyAbove over the target, accelerating by RelativeSpeed against
ForwardDamping. Over that point it drops straight down at half speed. HeightDieUpdate
kills it 100 above the ground, and an armed missile below the terrain detonates.
`NeutronMissileSlowDeathBehavior` then runs its enabled Blast waves. Each wave fires
once after its delay from activation, topples what it reaches and deals EXPLOSION
damage within its outer radius (2D). The damage is full inside the inner radius and
falls off linearly (3D) to the outer, never below the minimum. The radiation field
comes from the slow death's MIDPOINT OCL. Evidence
`base::nuke_silo_missile_destroys_the_target_base`. The launch plays LaunchFX at the
launch bone, then each launch frame IgnitionFX, and the client attaches the fired
weapon's ProjectileExhaust as the warhead arms. The owner sees the DeliveryDecal at the
target from the firing until the missile detonates or dies
(`particles::tests::stock_neutron_missile_launches_with_its_fx_exhaust_and_decal`).
Not ported: the launch bone's animated pose (the pristine bone of the first door
state declaring it is used).
It never collides in flight: the stock NeutronMissile has no PhysicsBehavior, whose
onCollide is the only caller of `projectileHandleCollision`. While it rises over SpecialSpeedTime the drawn
missile shakes along its own Y and Z axes by SpecialJitterDistance, less as it
climbs (logic random draws, as `setInstanceMatrix`). Other temp weapons with a
ProjectileObject report a boundary.

## Supply Drop Zone and crates

`OCLUpdate` runs its list on a timer (the first expiry only starts it), so the Drop Zone's
cargo plane delivers crates onto it. The crates' canopies steer to the zone
(ParachuteDirectly). One that opens within its 2D CloseEnoughDist of the zone ends its
move at once and drifts on the plane's speed; dropped from the bomb bay bone, all six
crates of `aircraft::supply_drop_zone` land on the pad. `CrateCollide`: a crate on the ground (or touching a
structure, with `BuildingPickup`) pays `MoneyCrateCollide` with its upgrade boost, runs
`HealCrateCollide`, `VeterancyCrateCollide` or `SalvageCrateCollide`, then goes.
`UnitCrateCollide` gives the picker's player UnitCount objects of UnitName, each placed
within 20 of the picker (findPositionAround) and facing as it does, with MiscAudio
CrateFreeUnit (`abilities::unit_crate_gives_free_crusaders`). Crates from
`CreateCrateDie` ([OBJECTS](OBJECTS.md#original-path-and-implemented-subset)) use the same
modules. A salvage crate's money floats `GUI:AddCash` in the picker's color 10 above the
crate (`SalvageCrateCollide::doMoney`). A money crate plays MiscAudio CrateMoney on its picker and a heal crate
CrateHeal, and each crate's ExecuteAnimation plays as an InGameUI world animation
(`ingame::tests::stock_money_crate_pickup_plays_its_world_animation`; no stock crate
sets ExecuteFX). `DeletionUpdate` destroys its object at the random wake. The Saboteur's modules are in
[ATTACK](ATTACK.md#sabotage). An OCLUpdate counts its timer one frame later for each
frame its object is disabled. With FactionTriggered (the Reinforcement Pad) the timer
starts only once a playable side controls the object, and restarts whenever control
passes to another one. When it runs out, the controller's Side picks the
`FactionOCL` list. In `aircraft::reinforcement_pad_delivers_its_controllers_faction_tank`,
China's cargo plane comes in from the nearest edge and drops a Battlemaster on the pad.
The pad's DefaultProductionExitUpdate has UseSpawnRallyPoint and no ProductionUpdate:
it keeps a rally point (AUTO_RALLYPOINT) but is not a skirmish AI factory. A human
player's rider whose transport's producer has such an exit lands (ParachuteContain::
onRemoving), is placed at the pad's UnitCreatePoint facing the pad's way and follows
the exit path to the natural rally point plus two cells, then to the rally point; a
skirmish AI's rider hunts instead.
`FloatUpdate`: an enabled float (set by an OCL's FLOATING disposition, because every
stock module says `Enabled = No`) sits on the highest water table under it, and the
game client rocks every floating drawable like a buoy by `sin(frame · 0.0291) · 0.05` yaw
and `sin(frame · 0.0515) · 0.05` pitch. Not ported: ShroudCrateCollide, which no stock
crate uses.

## Particle Cannon

`ParticleUplinkCannonUpdate`: firing starts the beam after BeamTravelTime and it burns for
TotalFiringTime and WidthGrowTime, dealing TotalDamagePulses of DamagePerSecond's share to
everything within the damage radius and leaving the burning remnant object at each pulse.
The radius is half the beam's W3DLaserDraw OuterBeamWidth times DamageRadiusScalar,
with LaserUpdate's linear WidthGrowTime growth and decay. Each remnant's FireWeaponUpdate
fires ParticleUplinkCannonBeamTrailRemnantWeapon every DelayBetweenShots (250 ms) for
its life. Ordinary structures (StructureArmor) take 200% of PARTICLE_BEAM; Command
Centers and the uplink (StructureArmorTough) take 25%, so one complete strike leaves a
4000-health enemy uplink badly damaged but standing. Source-derived local integration:
`aircraft::particle_cannon_burns_down_an_enemy_uplink_over_time`. A
player-fired beam (not COMMAND_FIRED_BY_SCRIPT) starts on its target and is driven: while the
cannon is FIRING or POSTFIRE, MSG_DO_SPECIAL_POWER_OVERRIDE_DESTINATION (right click with the
uplink selected, the `ParticleUplinkCannon` cursor) moves it toward the new point at
ManualDrivingSpeed, or ManualFastDrivingSpeed when the last two clicks came within
DoubleClickToFastDriveDelay, never overshooting; a disabled cannon ignores the click
(`aircraft::particle_cannon_beam_is_driven_onto_a_factory`). A point in the owner's black
shroud is no destination (`ActionManager::canOverrideSpecialPowerDestination`); the click
falls through to the other commands. Firing it
from the shortcut bar selects the uplink, as for the Spectre. Each of TotalScorchMarks
scorch frames, spread over the beam's life, gives the owner a look of RevealRange at the
beam (doShroudReveal then undoShroudReveal, leaving it fogged;
`aircraft::particle_cannon_beam_reveals_what_it_burns`); the scorch and GroundHitFX are
the game client's. Script- and AI-fired beams walk the
SwathOfDeath across the target. The charge-up statuses (CHARGING, PREPARING, ALMOST_READY, READY_TO_FIRE, then FIRING,
POSTFIRE and PACKING) follow the power's ready frame less ReadyDelayTime, RaiseAntennaTime
and BeginChargeTime; the logic publishes them with their sound loops, and the game client draws
their UNPACKING, DEPLOYED and PACKING antenna conditions and client effects
([GAME](GAME.md#particles)). Scripted waypoint paths (`m_scriptedWaypointMode`) come only
from NAMED_USE_COMMANDBUTTON_ABILITY_USING_WAYPOINT_PATH: the beam starts at the path's
closest waypoint and drives on to random linked ones (`fire_particle_cannon_on_path`, synthetic
`scripted_particle_beam_follows_its_waypoint_path`).

## Aircraft draw conditions

JetAIUpdate publishes JETEXHAUST after its producer/idle work and before base AI,
using nonzero physics velocity and ALLOW_AIR_LOCO. Pause-before-takeoff enables
JETAFTERBURNER once; takeoff/landing exits clear it. Interrupting the pause retains
the original flag until another setter changes it. SpectreGunshipUpdate closes its
gun door and enables afterburners during insertion/departure, then opens it and
clears afterburners on entering orbit. HelicopterSlowDeathUpdate sets
SPECIAL_DAMAGED at ground impact. These observations feed every live draw module
without client timers or simulation feedback.

Source-derived local integration: the headless game client test
`usa_takeoff_publishes_exhaust_and_afterburner_conditions` checks parked, takeoff
and airborne flags. Damaged aircraft clip reuse is owned by
[MODELS](MODELS.md#condition-models). Transport flags are owned by
[TRANSPORT](TRANSPORT.md#lifecycle); canopy flags by [payload delivery](#payload-delivery).
Client FX/sounds remain outside this subset.
