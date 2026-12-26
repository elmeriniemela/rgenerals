# USA unit production

`MSG_QUEUE_UNIT_CREATE` / `MSG_CANCEL_UNIT_CREATE` drive the original `ProductionUpdate`
of the single selected producer; `MSG_SET_RALLY_POINT` sets where its units gather.
The cost leaves the player's account when the entry is queued, the head entry advances
one frame per update, and on completion the unit is created through the shared object
factory, placed by the producer's exit module and sent along the exit path. Three
producers are covered: the supply center (Chinooks, which are also forced into the
truck's wanting state and gather by themselves), the barracks (Rangers) and the war
factory (a Humvee, with the door animation gating creation). CLI and game client share the
authoritative world. This is a bounded milestone 5 increment.

## Lifecycle

| Trigger | Ordered behavior | Original source |
|---|---|---|
| Queue | Producer must be the single selected object with a `ProductionUpdate`. `canMakeUnit`: player maximum (live objects plus queued entries of every living producer), command set contains the template, `canBuild` (buildable status, object prerequisites), queue room (`MaxQueueEntries`), money. Then withdraw `calcCostToBuild`, apply `QuantityModifier`, append. Rejections change nothing. | `GameLogicDispatch.cpp` `MSG_QUEUE_UNIT_CREATE`; `BuildAssistant::canMakeUnit`/`isPossibleToMakeUnit`; `Player::canBuild`/`canBuildMoreOfType`; `ProductionUpdate::queueCreateUnit` |
| Update | Every frame (always `UPDATE_SLEEP_NONE`): leave the construction-complete state after its duration; only the head entry gains a frame; percent = frames / `calcTimeToBuild` (current power) × 100; at ≥ 100 create every remaining object, then drop the entry. | `ProductionUpdate::update` |
| Doors | Each update first advances the four door slots (opening → waiting open → closing, using the original strict frame-counter comparisons and hold-open state). A finished entry opens a closed door, keeps a waiting door open, and creates its objects only while the configured door is waiting open; meanwhile its percentage keeps growing ("overbuilding"). | `ProductionUpdate::updateDoors`, `update` |
| Exit | New object at the producer transform of `UnitCreatePoint` on the ground, producer orientation, footprint/locomotor/truck registration, then `AI_FOLLOW_EXITPRODUCTION_PATH` (producer ignored as obstacle, flyers never adjust the goal); its first ground leg is a straight path that tells the idle allies on its line to move away (`computePath`, `moveAlliesAwayFromDestination`; evidence `base::a_factory_exit_moves_a_parked_ally_aside`), and later legs pathfind normally. Path: supply center — the transformed `NaturalRallyPoint`, then the rally point unchanged; default exit — the natural point pushed two cells further out (original inverse-square-root normalization), then the rally point only after `adjustDestination` succeeds for a ground mover. Queue exit (China Barracks) — the default exit's path, with the natural point twice when no rally point is set; it is free only while `InitialBurst` lasts or once `ExitDelay` has counted down, so a QuantityModifier pair leaves one per delay, and `AllowAirborneCreation` keeps an off-ground create point (evidence `base::china_barracks_releases_red_guard_one_at_a_time`). Supply trucks get `setForceWantingState(true)`. A jet (JetAIUpdate) ignores any exit-production path, including the team home path `AIPlayer::onUnitProduced` gives it: it restarts its taxi from the hangar, a helipad jet awaits takeoff clearance. | `SupplyCenterProductionExitUpdate`/`DefaultProductionExitUpdate`/`QueueProductionExitUpdate::exitObjectViaDoor`, `getNaturalRallyPoint`; `AIUpdateInterface::privateFollowPath`, `computePath`; `AIFollowPathState`; `SupplyTruckAIUpdate` |
| Rally point | No selection needed; the point is accepted only when a quick path exists from the producer for a `BasicHumanLocomotor` unit. | `MSG_SET_RALLY_POINT`, `doSetRallyPoint` |
| Cancel | Same player; first entry with the ID is refunded (wrapping unsigned deposit) and removed. | `MSG_CANCEL_UNIT_CREATE`; `ProductionUpdate::cancelUnitCreate` |
| Producer death | Every entry is refunded in order. | `ProductionUpdate::onDie`, `cancelAndRefundAllProduction` |

Producers built by a dozer get their queue at creation, so a finished barracks, supply center or war
factory produces like a placed one (`base::base_expansion`).

`Queue.phase` is a read-only observation at `ProductionUpdate`'s dirty-flag
publication point, after door updates/construction-complete expiry and before queue
progress. It is outside production checksums and never drives simulation. The
client reads its active/complete state and per-door counters: a new opening or
construction-complete request first appears at the next publication; opening →
waiting and waiting → closing appear in their update; consuming the last queued
unit retains ACTIVELY_CONSTRUCTING until the following publication. Auxiliary door
and crane draw modules use the shared [model state machine](MODELS.md#condition-models)
rather than a static closed-door attachment. Source-derived local integration
`construction_sale_and_factory_doors_follow_source_lifecycles` checks these boundaries
and all three factory door phases through the live draw binding.

Unit creation happens inside a scheduler update, so `Scheduler::register` accepts a
registration while an update runs (`GameLogic::registerObject` pushes and sifts up like
any other; the running update's finish still rebalances the root).
Objects created during play share per-template host specs (geometry, physics, movement,
truck) that the world keeps after `enable_*`, and use the same registration code as setup.

Airfields produce helipad aircraft and park runway jets through `ParkingPlaceBehavior`
with four per-space doors ([AIRCRAFT](AIRCRAFT.md)).

`TransportAIUpdate` (the Humvee) loads as the base AI: its only overrides forward attack
orders to passengers and answer exit checks, and nothing can be contained yet.

## Presentation

Producers and produced units draw with their condition models
([MODELS](MODELS.md#condition-models)).

## Evidence and boundaries

Source-derived reading with stock data; no stock-executable oracle.

Detached, free-willed one-shot `SpawnBehavior` spawns the supply center's free
Chinook through its normal exit, polling every 15 frames after construction. It
notifies the AI before exiting; paid production notifies after exiting. The spawn
costs nothing and survives its parent's death; slave spawners are in
[SpawnBehavior](#spawnbehavior) below. Economy work orders and their tests: [SCRIPTS](SCRIPTS.md#economy-production-lifecycle).

Not ported: PlayerTemplate `ProductionCostChange`, `ProductionTimeChange` and
`ProductionVeterancyLevel` and the map's player handicap, which no stock faction or map
sets. Producer-death refunds follow the source but no gameplay test kills a
producer. Locomotor construction draws after the AI's creation draws, as for setup
objects. Sources: [SOURCE_INDEX](SOURCE_INDEX.md); coverage: [STATUS](STATUS.md).

## USA supply gathering

A selected Chinook ordered onto a supply dock (`MSG_DOCK`) gathers eight boxes,
carries them to a supply center and repeats on its own, depositing money into the
shared player economy. Piles with `DeleteWhenEmpty` disappear after their last box
and the truck then regroups at the center. CLI and game client share the authoritative
world. This is the bounded milestone 5 economy increment; flight is in
[LOCOMOTOR](LOCOMOTOR.md#airborne-hover-chinook).

### What runs

`SupplyCenterDockUpdate`/`SupplyWarehouseDockUpdate` (original `DockUpdate`) keep
approach slots, the active docker and arrival flags; `update` grants entry to the
first arrival. The host extracts module data and the drawable's pristine bones
(`DockStart`, `DockAction`, `DockEnd`, `DockWaiting01..`) from the W3D hierarchy;
the center has nine waiting spots, piles and docks are boneless and dynamic (a flyer
is recentered on the dock, the approach spot is biased toward the caller). Approach
spots use `findPositionAround` (one start-angle draw per call, ignoring the dock for
flyers, requiring a path from the docker).

`AI_DOCK` runs the original `AIDockMachine`: approach, wait for clearance (30 s
limit), advance in the queue, move to entry/dock, process (a 36-frame warehouse or
87-frame center action, from the Chinook's delays), exit. Dock cancellation on
halt, `AllowsPassthrough` obstacle handling and the open-dock checks are literal.
`SupplyTruckStateMachine` (busy/idle/wanting/regrouping/docking) chooses the next
dock through `ResourceGatheringManager`: a player-chosen dock wins, warehouses
must be within `SupplyWarehouseScanDistance` and have boxes, centers must belong to
the same player and the truck must carry boxes; a dock being sold refuses, and a human
player's gatherer skips docks still SHROUDED to it (fogged is fine, `canTransferSuppliesAt`),
so with shroud on (missions) it never heads into the black; a skirmish starts with its map
fogged, where this never refuses (`base::human_supply_truck_ignores_a_shrouded_supply_pile`).
A player's stop turns autopilot off.
Each center action pays `ValuePerSupplyBox` ($75 in stock GameData) per box.

`DockUpdate` sets model conditions on both dock and docker: DOCKING_BEGINNING and
DOCKING on entry, DOCKING_ACTIVE instead of BEGINNING at the dock point, and only
DOCKING_ENDING on exit (kept until the next dock). `cancelDock` clears all four
for the active docker. A gatherer or warehouse with boxes is CARRYING
(`updateDrawableSupplyStatus`). These drive the Chinook's cargo-net draw module and
the docks' animations (evidence `base::chinook_shows_its_cargo_net`). A supply source's
`DockUpdate::update` clears the drawable's MOVING on its active docker when that is a
Worker (DOZER and HARVESTER) at DOCKING_BEGINNING, so the Worker walks up to the pile
in its docking animation (`base::worker_entering_a_supply_pile_drops_its_walk`).

A supply warehouse's `SupplyWarehouseCripplingBehavior` cripples its dock when the
body enters BODY_REALLYDAMAGED (UnitReallyDamagedThreshold, 35% in stock GameData,
not the 30% its INI comment says) and restores it on leaving. A crippled dock grants
no entry. `SupplyWarehouseDockUpdate::setDockCrippled` kills the active docker if it
is inside and not using an airborne locomotor, so a Chinook survives. A truck still
between approach and enter goes idle and wants to dock again. Each hit holds off
self-healing for SelfHealSupression (3 s); then it heals SelfHealAmount (5) every
SelfHealDelay (0.5 s) until whole. Evidence:
`base::crippled_supply_warehouse_kills_its_docker_and_heals`.

Docks and trucks run in every terrain world ([OBJECTS](OBJECTS.md#one-world)); the
construction player table holds the money. Expectations `boxes` (carried) and `stored`
(warehouse) join the existing fields. No gameplay test pins delivery times; the
Chinook's takeoff and landing are in [TRANSPORT](TRANSPORT.md#chinook-transport-flight).

### Evidence and boundaries

Synthetic unit tests cover slot queues, advancing, release, dynamic growth and bone
transforms. Stock-data tests check the dock bones and boneless piles. No stock executable was run.

Producing Chinooks, including the center's free one-shot spawn, is in
PRODUCTION; AI gatherer assignment and replacements are in
[SCRIPTS](SCRIPTS.md#economy-production-lifecycle). The center's floating cash text
(`SupplyCenterDockUpdate`'s `addFloatingText`), its GrantTemporaryStealth, the
SuppliesDepletedVoice and the drawn stock (W3DSupplyDraw, the gatherer's CARRYING) are ported;
sabotage is in [ATTACK](ATTACK.md). Not ported: captured or destroyed centers (their
manager cleanup in the original is undefined), `findClosestByKindOf` order ties.
Regroup orders use the AI's temporary move state when another task is running, and
ignore dead trucks. `ImmortalBody` keeps at least one hit point.
Sources: [SOURCE_INDEX](SOURCE_INDEX.md).

## Oil derrick income

`AutoDepositUpdate` runs in the shared object world. Its constructor starts
`DepositTiming`; the first elapsed period arms `InitialCaptureBonus`, including
while neutral. `Player::becomingTeamMember` on capture restarts the period and pays
that bonus once. A complete, non-neutral object then pays `DepositAmount` every
period when `ActualMoney` is set. `UpgradedBoost` follows the original first-template
cache; upgraded cash includes the boost, while money-earned score counts the base
amount. The game client does not show the original's floating cash text
(`AutoDepositUpdate`'s `addFloatingText`).

Local integration evidence: `abilities::ranger_captures_an_oil_derrick` covers the
bonus, timer restart, recurring income and Lotus recapture without another bonus;
`oil_capture_can_be_interrupted_and_retried` covers cancelling and retrying the
Ranger's capture. The stock AI uses the same income path
([SCRIPTS](SCRIPTS.md#reached-boundaries-of-the-stock-usa-ai)).

## Repair docks

Right click a War Factory (KINDOF_REPAIR_PAD) with damaged ground vehicles selected
(`MSG_GET_REPAIRED`, after a dozer's repair and before entering in the click order):
`canGetRepairedAt` checks an allied, mobile, damaged VEHICLE and a finished, unsold
pad, then `privateGetRepaired` docks it. `RepairDockUpdate` runs the shared dock
machine with no action delay; each action adds `m_healthToAddPerFrame`, fixed by the
first docker after the last completed repair as (max - health) / TimeForFullHeal, so a
vehicle that leaves early hands its rate to the next one (original quirk). A drone the
docker produced is healed fully on each action. Being a rally-point dock type, the
pad sends the docker on to its rally point when one is set. Evidence:
`base::war_factory_repairs_vehicles`. Aircraft land at an airfield instead
([AIRCRAFT](AIRCRAFT.md#landing-at-an-airfield)). A Chinook (`ChinookAIUpdate::privateGetRepaired`,
after taking off if landed) keeps the airfield as `m_airfieldForHealing`, moves to a free
spot within 100 times its bounding radius (MOVE_TO_AND_LAND, an AIMoveToState that lands
on success) and stays landed as a `setHealee` of its ParkingPlaceBehavior until fully
healed, then takes off; any new command forgets the airfield. Evidence:
`aircraft::chinook_repairs_at_an_airfield`. `canGetRepairedAt` refuses a human player's depot that is fogged or worse to him
(`isObjectShroudedForAction`, see [ATTACK](ATTACK.md)).
The click shows the GetRepaired cursor and answers with the move voice
(`pickAndPlayUnitVoiceResponse`'s MSG_GET_REPAIRED case). Not ported: the cached
drone ID (the drone is looked up per action).

## China and GLA gatherers

China's `SupplyTruckAIUpdate` uses the same machine as the Chinook. `WorkerAIUpdate` is a dozer
and a truck: the WorkerStateMachine enters AS_SUPPLY_TRUCK on a forced want or AI_DOCK, leaves
once the truck machine is BUSY again and not wanted, and a dozer task pulls it straight back
(`exitingSupplyTruckState`). The dozer machine only runs in AS_DOZER. `AIPlayer::findDozer` will
not take a Worker that is ferrying. `getUpgradedSupplyBoost` pays the Chinook's Supply Lines and
the Worker's Shoes boost per delivery. A Worker ferrying supplies keeps its
[mine-clearing](ATTACK.md#mine-clearing) weapon set on.

## Internet hacking

`HackInternetAIUpdate`: the Hacker's button (MSG_INTERNET_HACK, restricted while hacking) clears
his machine and unpacks (UnpackTime with the variation draw, UnitUnpack; packing plays
UnitPack; `abilities::china_internet_hack` hears both); then every CashUpdateDelay
(CashUpdateDelayFast inside a container) his player gets the cash amount of his veterancy level
(falling back to lower levels, else 1), counted as earned, and he gains XpPerCashUpdate. Each
payment floats a green `GUI:AddCash` 20 above him (jittered within 30% of his Internet Center's
radii; hidden from others while he or the center is stealthed and undetected) and plays his
UnitCashPing (`ingame::tests::stock_internet_hacker_floats_green_cash_over_the_center`). A move or attack order while
hacking packs him up first (PackTime, none inside a container) and runs once he is idle; so
does a blocked ally's request to step aside (AICMD_MOVE_AWAY_FROM_UNIT,
`abilities::hacking_hacker_packs_up_to_let_a_tank_pass`). Other orders, or any order while
unpacking, stop him at once. While his machine runs he is not idle (`isIdle`), so he is not
nudged to a free spot or counted as an idle team member. `InternetHackContain` is a TransportContain
whose riders start hacking on entry.

## SpawnBehavior

Stinger Sites, Tunnel Networks and Angry Mobs keep `SpawnNumber` units: `SpawnBehavior::update` polls
every 15 frames, creates one spawn per due replacement time and cycles `SpawnTemplateName`s. A dead
member schedules a replacement after `SpawnReplaceDelay`; `AggregateHealth` destroys a parent with no
members; `SpawnedRequireSpawner` members die with it. Slaves follow through `SlavedUpdate`
(an Angry Mob's through `MobMemberSlavedUpdate`, [ATTACK](ATTACK.md#angry-mob)).

`SpawnPointProductionExitUpdate` (the Stinger Site) is the parent's exit. Its
`reserveDoorForExit` forgets occupiers that no longer exist and offers the first free
SpawnPointBoneName01.. pristine bone (at most ten); with none free, no spawn is made.
`exitObjectViaDoor` puts the spawn on that bone at ground height, facing the parent's
angle plus the bone's Z rotation, and holds it there (DISABLED_HELD) until its master
dies. It takes no produced units, and serves as the exit without a ProductionUpdate
too (the Toxin, Demolition and hole-less sites). Evidence
`abilities::gla_stinger_site_soldiers_stand_on_their_spawn_points` and
`toxin_stinger_site_soldiers_stand_on_their_spawn_points`.

Subset: a parent without a production exit stands its spawns in a ring. Orphan
reclaiming (CanReclaimOrphans) is not ported; every stock spawner sets it to No.
