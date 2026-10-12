# USA unit production

`MSG_QUEUE_UNIT_CREATE` / `MSG_CANCEL_UNIT_CREATE` drive the original `ProductionUpdate`
of the single selected producer. The first slice is the USA supply center building a
Chinook: the cost leaves the player's account when the entry is queued, the head entry
advances one frame per update, and on completion the unit is created through the shared
object factory, placed by `SupplyCenterProductionExitUpdate`, sent along the exit path
and forced into the supply truck's wanting state, so it gathers by itself. CLI and
viewer share the authoritative world. This is a bounded milestone 5 increment.

## Lifecycle

| Trigger | Ordered behavior | Original source |
|---|---|---|
| Queue | Producer must be the single selected object with a `ProductionUpdate`. `canMakeUnit`: player maximum (live objects plus queued entries of every living producer), command set contains the template, `canBuild` (buildable status, object prerequisites), queue room (`MaxQueueEntries`), money. Then withdraw `calcCostToBuild`, apply `QuantityModifier`, append. Rejections change nothing. | `GameLogicDispatch.cpp` `MSG_QUEUE_UNIT_CREATE`; `BuildAssistant::canMakeUnit`/`isPossibleToMakeUnit`; `Player::canBuild`/`canBuildMoreOfType`; `ProductionUpdate::queueCreateUnit` |
| Update | Every frame (always `UPDATE_SLEEP_NONE`): leave the construction-complete state after its duration; only the head entry gains a frame; percent = frames / `calcTimeToBuild` (current power) × 100; at ≥ 100 create every remaining object, then drop the entry. | `ProductionUpdate::update` |
| Exit | New object at the producer transform of `UnitCreatePoint` on the ground, producer orientation, footprint/locomotor/truck registration, then `AI_FOLLOW_EXITPRODUCTION_PATH` through the transformed `NaturalRallyPoint` (producer ignored as obstacle, may path through units, flyers never adjust the goal), then `setForceWantingState(true)`. | `SupplyCenterProductionExitUpdate::exitObjectViaDoor`; `AIUpdateInterface::privateFollowPath`; `AIFollowPathState`; `SupplyTruckAIUpdate` |
| Cancel | Same player; first entry with the ID is refunded (wrapping unsigned deposit) and removed. | `MSG_CANCEL_UNIT_CREATE`; `ProductionUpdate::cancelUnitCreate` |
| Producer death | Every entry is refunded in order. | `ProductionUpdate::onDie`, `cancelAndRefundAllProduction` |

Unit creation happens inside a scheduler update, so `Scheduler::register` accepts a
registration while an update runs (`GameLogic::registerObject` pushes and sifts up like
any other; the running update's finish still rebalances the root).
Objects created during play share per-template host specs (geometry, physics, movement,
truck) that the world keeps after `enable_*`, and use the same registration code as setup.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/supply-production.json --paused
```

The HUD shows money and each expectation. The supply center model is not drawn (its
materials are unsupported); the produced Chinook is a static model.

## Evidence and boundaries

Source-derived reading with stock data; no stock-executable oracle. Stock-data tests check
the withdrawn cost, progress arithmetic, the exit tick, order and middle-entry cancel,
rejected orders (unaffordable, template outside the command set, unknown cancel ID, full
queue), two simultaneous producers, force-wanting autopilot with real deposits, and
lockstep replay; the headless viewer matches the CLI every tick.

Not ported: door animations and the other exit modules (`Default`/`Queue`/`SpawnPoint`
production exits, parking places), rally points and `MSG_SET_RALLY_POINT`, upgrades in
the queue, `SpawnBehavior`'s free Chinook, sold/disabled/special-power producers,
`MaxSimultaneousLinkKey`, handicap and faction cost/time modifiers, `onUnitCreated`
score/script/AI callbacks, create-module `onBuildComplete`, veterancy/stealth grants
and audio. Producer-death refunds follow the source but have no scenario that kills a
producer. Locomotor construction draws after the AI's creation draws, as for setup
objects. Sources: [SOURCE_INDEX](SOURCE_INDEX.md); coverage: [PARITY](PARITY.md).
