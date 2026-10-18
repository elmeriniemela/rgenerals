# Helicopter aircraft (Comanche)

USA Airfields produce Comanches at their helipad; the helicopter lifts off with its
HOVER locomotor and flies where ordered. Evidence is source-derived plus a stock-data
scenario; no stock executable has been used as an oracle.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/comanche-airfield.json --paused
```

## Lifecycle

| Step | Source | Rust |
|---|---|---|
| Queue | `ParkingPlaceBehavior::shouldReserveDoorWhenQueued`/`hasAvailableSpaceFor`: PRODUCED_AT_HELIPAD needs no space; runway aircraft are rejected (not ported) | `queue_unit` |
| Exit | `reserveDoorForExit` -> DOOR_NONE_NEEDED (no door animation); `exitObjectViaDoor`: HeliPark01 bone position and Z rotation, then `aiMoveToPosition` to the rally point, else the bone | `production::Exit::Helipad`, `exit_helipad`, `heli_park` |
| Lift off | `JetAIUpdate::aiDoCommand` -> `getProducerLocation`: no reserved parking space, so air locomotion is allowed and LOCOMOTORSET_NORMAL chosen before the move | `ModuleData::AiUpdate { jet }` |
| Fly | HOVER locomotor and aircraft paths ([LOCOMOTOR](LOCOMOTOR.md#airborne-hover-chinook)) | shared |
| Update | `JetAIUpdate::update` never sleeps; `ParkingPlaceBehavior::update` runs every frame (empty healing list) | scheduler |

`JetAIUpdate` loads only for `NeedsRunway = No` PRODUCED_AT_HELIPAD templates; in that
subset its takeoff/landing flags, pending commands, return-to-base and reload states
are never entered, so it behaves as the base AI.

## Not ported

Runway jets (parking spaces, runways, taxi, takeoff/landing, return to base, reload),
landing on an airfield (`doLandingCommand`) and parked healing, the minimum-height draw
offset, JETEXHAUST conditions, lockon, `HelicopterSlowDeathBehavior` and air attacks
(next task). The Comanche is a static model (no rotor animation); its canopy's
environment mapping is drawn with stored UVs and later material passes are skipped.
