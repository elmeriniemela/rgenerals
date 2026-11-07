# Transports: entering, riding and evacuating

Infantry enter a friendly `TransportContain` (the stock USA Ambulance), ride out of the
world while regenerating, and leave through its exit paths on evacuation. Evidence is
source-derived plus a stock-data scenario; no stock executable has been used as an
oracle.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/ambulance-transport.json --paused
```

Two Missile Defenders (one badly wounded) board an Ambulance, regenerate inside and
are evacuated through its rear and side exit paths. In
`scenarios/humvee-passengers.json` two Rangers fire from a Humvee's fire points and die
with it.

## Lifecycle

| Step | Source | Rust |
|---|---|---|
| Order | MSG_ENTER `groupEnter` -> `privateEnter` (`canEnterObject`, DONT_CHECK_CAPACITY) | `Message::Enter`, `Ai::enter_object` |
| Approach | `AIEnterState`: AIInternalMoveToState to the container, `ignoreObstacle`, no destination adjustment; CHECK_CAPACITY each frame; HELD succeeds; close-enough forced entry | `ai.rs` AI_ENTER |
| Contact | `processContactList` -> `OpenContain::onCollide` (enter target, `isValidContainerFor`) | `process_contacts` enter pairs, `contain_on_collide` |
| Ride | `addToContain`: out of partition/pathfinder, `onContaining` (DISABLED_HELD, extra slots), `onContainedBy` (unselectable) | `add_to_contain` |
| Regenerate | `TransportContain::update`: `HealthRegen%PerSec` of max health per frame via `attemptHealing` | `update_transport` |
| Fire points | `redeployOccupants`/`putObjAtNextFirePoint` on entry and every container transform change: riders, last first, at the cycling FIREPOINTnn bones (else the container's position) | `redeploy_occupants`, `container_moved` |
| Passengers fire | `isAbleToAttack`/`TransportContain::isPassengerAllowedToFire` (infantry, `PassengersAllowedToFire`, uncontained container); a held rider is not mobile, so it fights only in range | `passenger_may_fire`, `attack_inputs`, `mobile()` |
| Container dies | `OpenContain::onDie` (DieMux): `processDamageToContained` (UNRESISTABLE share of max health, BURNED or NORMAL death, kill at 100%), `removeAllContained` with `scatterToNearbyPosition` (two draws) | `contain_on_die`, `scatter_to_nearby_position` |
| Evacuate | MSG_EVACUATE `groupEvacuate` -> `orderAllPassengersToExit` -> `aiExit` | `Message::Evacuate`, `Ai::exit_object` |
| Exit | `AIExitState`: `isExitBusy` (ExitDelay), `reserveDoorForExit` (`validMovementTerrain`), `exitObjectViaDoor` (ExitStartNN/ExitEndNN bones cycling, `adjustToPossibleDestination`, `aiFollowPath`) | AI_EXIT, `exit_via_door` |

Capacity counts `TransportSlotCount` against `Slots` (with extra slots for multi-slot
riders); a full transport turns later arrivals idle. Physics and locomotors do not run
for riders while out of the world; damage events raised in death callbacks are emitted
at the end of the frame.

## Not ported

A held rider's pursue/approach states (it simply cannot fire out of range),
`killRidersWhoAreNotFreeToExit` for airborne containers, model-condition fire-point
redeploys, `PassengersInTurret`, transport attack orders passed to passengers,
`GoAggressiveOnExit` attitude
(the mood matrix is not ported), exit bones without numbers on
multi-path models, enter/exit wanters, stealth garrisons, enemy-held
containers, airborne transports (`DelayExitInAir`, Chinook), collision responses
between units, door animation and sounds.

## Assault transports

`InitialPayload` riders are created and loaded on the transport's first update (Troop Crawler,
Listening Outpost). `AssaultTransportAIUpdate` (Troop Crawler) never sleeps: its DEPLOY damage
weapon's shot designates the target; healthy riders that were aboard before the order get out,
attack it (allowed to chase as a player's order would) and wounded ones (below
MembersGetHealedAtLifeRatio) climb back in; riders boarding after the order stay inside. With the
target gone an attack order calls the members back, an attack-move resumes. Attacking with no
eligible members idles the crawler (`isAttackPointless`). A player order forgets the members (stop
calls them back first); a member that takes another order leaves the list. If the crawler dies, the
members outside take over its attack. Members' `GoAggressiveOnExit` stays unported.

## Rider change

`RiderChangeContain` (Combat Bike) only takes its listed riders. A rider entering swaps the bike to
the same-named template variant built from that rider's `WEAPON_RIDERn` weapon set and takes the
rider's command set; leaving restores the default set, makes the bike unselectable and kills it
(TOPPLED) after ScuttleDelay. Not ported: the rider's model condition, status bit and locomotor
set, the veterancy hand-over, and swapping a rider for another (`aiEvacuateInstantly`).

## Garrisons: occupying civilian buildings

Infantry garrison a `GarrisonContain` structure (the stock `CivilianBunker01`), take it
over, fire from its garrison points with the GARRISONED weapon bonus and burst out on
evacuation. Evidence is source-derived plus a stock-data scenario; no stock executable
has been used as an oracle.

### Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/garrison-bunker.json --paused
```

Three Rangers garrison a neutral bunker, which turns to their player; they kill three
attacking enemy Rangers from inside and are evacuated, and the bunker reverts to neutral.

### Lifecycle

Entry, evacuation orders and container death reuse the transport path
(TRANSPORT); garrison-specific steps:

| Step | Source | Rust |
|---|---|---|
| Valid container | `GarrisonContain::isValidContainerFor` (allies or neutral owners) | `valid_container_for` |
| Enter | `onContaining`: DISABLED_HELD, OBJECT_STATUS_CAN_ATTACK, WEAPONBONUSCONDITION_GARRISONED, structure position, `recalcApparentControllingPlayer` | `add_to_contain`, `recalc_garrison_owner` |
| Fire points | `update` -> `matchObjectsToGarrisonPoints`/`trackTargets`: attackers take the free point closest to their victim (pristine, damaged or really damaged GARRISONED model FIREPOINTs); `isPassengerAllowedToFire` | `match_garrison_points`, `garrison_point`, `closest_free_point` |
| Heal | `HealObjects`/`TimeForFullHeal` through `attemptHealing` | `update_transport` |
| Targeted | `PartitionFilterRejectBuildings`: an occupied container that can attack is acquired | `garrison_can_attack` |
| Exit | `exitObjectViaDoor` (EVAC_BURST_FROM_CENTER), `onRemoving` (point, bonus, held; empty -> original owner) | `garrison_exit`, `garrison_on_removing` |
| Attackers | `AIAttackState::update`: a victim whose team changed and is no longer an enemy is abandoned | `attack_update` |

The attacker's container obstacle never blocks its line of fire
(`attackBlockedByObstacleCallback`).

### Not ported

Garrison hit-kill weapons, stealth garrisons (`m_hideGarrisonedStateFromNonallies`),
mobile/non-enclosing garrisons (firebases, stations), `InitialRoster`, immunity to
clear-building attacks, model-condition flags and indicator colors in the viewer, and
academy statistics.

## Healing: Ambulance and AutoHealBehavior

`AutoHealBehavior` modules heal their owner or nearby friends in pulses; the stock USA
Ambulance (`AmericaVehicleMedic`) carries two that start active (infantry, and vehicles
other than aircraft). Evidence is source-derived plus a stock-data scenario; no stock
executable has been used as an oracle.

### Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/ambulance-transport.json --paused
```

A Missile Defender left at 10 health after a fight is healed back to 100 by a produced
Ambulance parked beside it.

### Implemented

| Behavior | Source | Rust |
|---|---|---|
| Activation | UpgradeMux: `StartsActive` (`giveSelfUpgrade`, a random first wake in 1..HealingDelay) or a trigger upgrade (`upgradeImplementation` wakes it) | `heal.rs`, `update_upgrade_modules`, factory constructor draws |
| Radius pulse | `update`: allies (same player), alive, 2D center range, damaged, KindOf any / ForbiddenKindOf none, SkipSelfForHealing; iterator order; `SingleBurst` | `update_auto_heal` |
| Healing | `pulseHealObject`: `attemptHealingFromSoleBenefactor` for radius modules, `attemptHealing` for self-healing | `heal_from_sole_benefactor`, `heal` |
| Self-heal wake | `onDamage`: radius-0 modules wake after StartHealingDelay or at once past the soonest heal frame | `auto_heal_on_damage` |
| Seeking healers | `AutoFindHealingUpdate::update` returns at once for human players and stays awake | stub dispatch |

### Not ported

`AffectsWholePlayer` (noted when reached), computer players' heal-pad search
(`aiGetHealed`), its toxin-cleaning weapon and CleanupHazardUpdate, heal icons and particle systems,
`stopHealing`/`undoUpgrade` callers and RemovesUpgrades.

## Tunnel networks

`TunnelContain` shares one `TunnelTracker` per player: riders are listed on the first living built
tunnel, up to GameData `MaxTunnelCapacity`, and may leave by any tunnel, scattering around it. Each
tunnel heals the riders over `TimeForFullHeal`. The last tunnel to die destroys them; otherwise they
move to another tunnel, and selling the last one lets them out. Aircraft stay out. Not ported: the
tunnel's nemesis tracking.
