# USA unit production

`MSG_QUEUE_UNIT_CREATE` / `MSG_CANCEL_UNIT_CREATE` drive the original `ProductionUpdate`
of the single selected producer; `MSG_SET_RALLY_POINT` sets where its units gather.
The cost leaves the player's account when the entry is queued, the head entry advances
one frame per update, and on completion the unit is created through the shared object
factory, placed by the producer's exit module and sent along the exit path. Three
producers are covered: the supply center (Chinooks, which are also forced into the
truck's wanting state and gather by themselves), the barracks (Rangers) and the war
factory (a Humvee, with the door animation gating creation). CLI and viewer share the
authoritative world. This is a bounded milestone 5 increment.

## Lifecycle

| Trigger | Ordered behavior | Original source |
|---|---|---|
| Queue | Producer must be the single selected object with a `ProductionUpdate`. `canMakeUnit`: player maximum (live objects plus queued entries of every living producer), command set contains the template, `canBuild` (buildable status, object prerequisites), queue room (`MaxQueueEntries`), money. Then withdraw `calcCostToBuild`, apply `QuantityModifier`, append. Rejections change nothing. | `GameLogicDispatch.cpp` `MSG_QUEUE_UNIT_CREATE`; `BuildAssistant::canMakeUnit`/`isPossibleToMakeUnit`; `Player::canBuild`/`canBuildMoreOfType`; `ProductionUpdate::queueCreateUnit` |
| Update | Every frame (always `UPDATE_SLEEP_NONE`): leave the construction-complete state after its duration; only the head entry gains a frame; percent = frames / `calcTimeToBuild` (current power) × 100; at ≥ 100 create every remaining object, then drop the entry. | `ProductionUpdate::update` |
| Doors | With `NumDoorAnimations = 1` each update first advances DOOR_1 (opening → waiting open → closing, by frame counters; nothing holds it open). A finished entry opens a closed door, keeps a waiting door open, and creates its objects only while the door is waiting open; meanwhile its percentage keeps growing ("overbuilding"). | `ProductionUpdate::updateDoors`, `update` |
| Exit | New object at the producer transform of `UnitCreatePoint` on the ground, producer orientation, footprint/locomotor/truck registration, then `AI_FOLLOW_EXITPRODUCTION_PATH` (producer ignored as obstacle, may path through units, flyers never adjust the goal). Path: supply center — the transformed `NaturalRallyPoint`, then the rally point unchanged; default exit — the natural point pushed two cells further out (original inverse-square-root normalization), then the rally point only after `adjustDestination` succeeds for a ground mover. Supply trucks get `setForceWantingState(true)`. | `SupplyCenterProductionExitUpdate`/`DefaultProductionExitUpdate::exitObjectViaDoor`, `getNaturalRallyPoint`; `AIUpdateInterface::privateFollowPath`; `AIFollowPathState`; `SupplyTruckAIUpdate` |
| Rally point | No selection needed; the point is accepted only when a quick path exists from the producer for a `BasicHumanLocomotor` unit. | `MSG_SET_RALLY_POINT`, `doSetRallyPoint` |
| Cancel | Same player; first entry with the ID is refunded (wrapping unsigned deposit) and removed. | `MSG_CANCEL_UNIT_CREATE`; `ProductionUpdate::cancelUnitCreate` |
| Producer death | Every entry is refunded in order. | `ProductionUpdate::onDie`, `cancelAndRefundAllProduction` |

Producers built by a dozer get their queue at creation, so a finished barracks, supply center or war
factory produces like a placed one (`scenarios/base-expansion.json`).

Unit creation happens inside a scheduler update, so `Scheduler::register` accepts a
registration while an update runs (`GameLogic::registerObject` pushes and sifts up like
any other; the running update's finish still rebalances the root).
Objects created during play share per-template host specs (geometry, physics, movement,
truck) that the world keeps after `enable_*`, and use the same registration code as setup.

Airfields produce helipad aircraft and park runway jets through `ParkingPlaceBehavior`
with four per-space doors ([AIRCRAFT](AIRCRAFT.md)).

`TransportAIUpdate` (the Humvee) loads as the base AI: its only overrides forward attack
orders to passengers and answer exit checks, and nothing can be contained yet.

## Demos

```bash
cargo run --release -p rsage-viewer -- scenarios/supply-production.json --paused
cargo run --release -p rsage-viewer -- scenarios/barracks-production.json --paused
cargo run --release -p rsage-viewer -- scenarios/war-factory-production.json --paused
```

The HUD shows money and each expectation. The supply center model is not drawn (its
materials are unsupported); produced Chinooks and Humvees are static models, produced
Rangers use the shared animation clips.

## Evidence and boundaries

Source-derived reading with stock data; no stock-executable oracle. Stock-data tests check
the withdrawn cost, progress arithmetic, the exit tick, order and middle-entry cancel,
rejected orders (unaffordable, template outside the command set, unknown cancel ID, full
queue), two simultaneous producers, force-wanting autopilot with real deposits, and
lockstep replay; the barracks scenario's Rangers reach the rally point and kill an enemy
on a player order, an unreachable rally point is ignored, and the factory door delays the
Humvee until the calculated frame; the headless viewer matches the CLI every tick.

Detached, free-willed one-shot `SpawnBehavior` now spawns the supply center's free
Chinook through its normal exit, polling every 15 frames after construction. It
notifies the AI before exiting; paid production notifies after exiting. The spawn
costs nothing and survives its parent's death; other SpawnBehavior modes remain
stubs. Economy work orders and scenarios: [SCRIPTS](SCRIPTS.md#economy-production-lifecycle).

Not ported: the `Queue`/`SpawnPoint` exit modules, door
model conditions and `UseSpawnRallyPoint`, a produced Crusader drives (tread locomotor) and fires
its shell gun ([PROJECTILE](PROJECTILE.md)), upgrades in the queue, sold/disabled/special-power producers,
`MaxSimultaneousLinkKey`, handicap and faction cost/time modifiers, `onUnitCreated`
score/script callbacks (AI economy notifications are ported), create-module `onBuildComplete`, veterancy/stealth grants
and audio. Producer-death refunds follow the source but have no scenario that kills a
producer. Locomotor construction draws after the AI's creation draws, as for setup
objects. Sources: [SOURCE_INDEX](SOURCE_INDEX.md); coverage: [PARITY](PARITY.md).
