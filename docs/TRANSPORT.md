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
(the mood matrix is not ported), initial payloads, exit bones without numbers on
multi-path models, enter/exit wanters, booby traps, stealth garrisons, enemy-held
containers, airborne transports (`DelayExitInAir`, Chinook), collision responses
between units, door animation and sounds.
