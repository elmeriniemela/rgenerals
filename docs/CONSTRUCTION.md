# USA dozer construction

The first construction path is `MSG_DOZER_CONSTRUCT`: a single selected USA dozer
orders a stock power plant, pays for it, finds its dock through the live ground
pathfinder, builds it and moves away. Resume and cancel commands support interrupted
work, full refunds and replacement on the cleared footprint. CLI and viewer share the authoritative world.
This is a bounded milestone 5 increment, not a complete base-building sandbox.

## Command and lifecycle

Schema-2 scenarios enable construction with explicit player balances and
`shroud_disabled: true`. The host resolves
stock command sets/buttons, buildability, object prerequisites, maximum counts,
cost/time/energy, geometry, terrain restrictions and placement GameData. Neutral
handicap/faction modifiers and human construction rules are the current scope.
Science prerequisites and sphere footprints reject; cylinder footprints (Patriot) are accepted. Supply centers (`CANNOT_BUILD_NEAR_SUPPLIES`) follow
`BuildAssistant`'s border rule: only the closest `SUPPLY_SOURCE` by bounding-circle distance within
the footprint radius plus twice `SupplyBuildBorder` is tested, against its footprint expanded by the
border. A finished structure runs `SupplyCenterCreate::onBuildComplete` (the center joins the supply
managers; its dock exists from site creation), its other create modules, its upgrade modules and
`onStructureConstructionComplete` (script notification, power, AI callback and
[score](OBJECTS.md#score), [academy stats](OBJECTS.md#war-school-advice)); a producer's queue exists
from creation. Barracks,
supply center and war factory are covered by [PRODUCTION](PRODUCTION.md) and `base::base_expansion`.

A missing prerequisite rejects the request normally, including an AI rebuild while
its supply center is being replaced. The command validates the builder's command
set, idles the dozer, checks money and legal placement, and uses the shared object
factory (including module constructor random draws and wake frames). A site starts at one health, zero construction
percent and awaiting construction. Creation withdraws its cost. Placement checks
original narrow collisions, structure bib/factory-exit overlaps, quick reachability,
30/10-unit footprint samples, restricted tiles, cliffs/water, map edges and height
variation. Rectangle collision retains the original corner-only overlap quirk. A human
player's placement and dozer construct also pass `SHROUD_REVEALED`: the site's cell must
be clear to the player now, so a structure cannot be placed in the fog
(`fog::structures_cannot_be_placed_in_fog`); the AI's construct skips it, as in
`DozerAIUpdate::construct`.

TerrainLogic's BOX flattening keeps the original rotated corners,
triangle tests, `j=0` scan, average rounding, center cap and lower-only 3x3 writes; the
cylinder branch averages grid points strictly inside the radius, without the center cap.
Logical samples are cloned on mutation; the world and route provider share the
result. Original BaseType floor/ceil conversions are used. The viewer refreshes
its terrain/footprint preparation from this shared world, including on restart.

Dozer primary/build states retain pick/move/action transitions, the 70-unit minimum
action tolerance, bounding-sphere radius, dock subtasks and command-source handling.
Dock search retains its one logic-stream angle draw, five-unit rings, ping-pong
samples and original inverse-square-root normalization. A frame-zero task stays
pending because the original most-important-task search requires an order frame
above zero. Each contribution adds `100 / framesToBuild` percent and
`maxHealth / framesToBuild` health, with body clamping. Time is recalculated with
current power each tick; zero consumption returns production as the energy ratio,
so the first plant starts at low-power build speed. Binary32 accumulation can
require an extra contribution: the stock first plant takes 601 contributions for
its 600-frame calculated duration. Completion sets percent to the original `-1`,
clears construction flags, adds power/build/spend accounting, refreshes the path
footprint and orders the dozer to leave. Player move/stop interrupts an active task;
the original site's active-construction flag remains set on interruption. A dozer
becoming disabled (EMP, subdual, a sniped driver, a hack) cancels its current task
(`Object::onDisabledEdge`), checked from its skipped AI update, and an unmanned dozer
fails its action (`base::a_disabled_dozer_abandons_its_construction`).

The USA base-expansion test (`base::base_expansion`) builds a barracks, a supply center and a war
factory in sequence; the factory prerequisite and the refused site beside a supply pile are
checked with stock data.

The following source-derived ordering governs resume and cancel. Entry points are in
[SOURCE_INDEX](SOURCE_INDEX.md). An allied dozer may resume a site
(`canResumeConstructionOf`) and becomes its builder, but `DozerActionDoActionState`
fails a build for another player's site back to the primary idle state with the task
still pending, so the ally drives to the dock and waits there; the owner's dozer can
take over whenever the ally's task is not current
(`base::an_allied_dozer_cannot_build_an_allys_site`). The viewer's context command
follows CommandXlat's order (resume, dock, then repair of any non-enemy structure no
other dozer is repairing).

| Trigger | Ordered behavior | Original source |
|---|---|---|
| Resume | Check dozer/site predicates (an allied dozer); a previous builder blocks takeover only with a current build task, allowing later group members to replace a pending order. | `ActionManager::canResumeConstructionOf`, `AIGroup::groupResumeConstruction`, `DozerAIUpdate::aiDoCommand` |
| Builder takeover | The move-state sole-builder check retires the losing task; missing targets fail through build states before task cancellation. | `DozerAIUpdate.cpp`: move/pick states, internal task completion/cancellation |
| Cancel | Require one selected owned unfinished structure; deposit full current cost with unsigned wrapping, then kill with UNRESISTABLE/NORMAL damage. | `GameLogicDispatch.cpp`: MSG_DOZER_CANCEL_CONSTRUCT; `Money::deposit`, `Object::kill` |
| Death and removal | Run die filters in behavior order; DestroyDie queues end-of-tick destruction. Remove partition/footprint, scheduler handles and site ownership there; completed structures also remove energy. | `Object::onDie`, `DestroyDie::onDie`, `GameLogic::destroyObject`/`processDestroyList`, `Player::becomingTeamMember` |

Death effects follow the object's die modules ([OBJECTS](OBJECTS.md)).

## Presentation and evidence

`base::dozer_structures` checks site creation at tick 31 ($9200, one health,
no power), pause/resume, completed health 800/five power, full refund and footprint
reuse, ending with two completed plants, $8400 and ten power before the sale. The HUD
shows progress, cash and power. The viewer feeds AWAITING_CONSTRUCTION,
PARTIALLY_CONSTRUCTED and ACTIVELY_BEING_CONSTRUCTED from the site lifecycle;
the dozer uses ACTIVELY_CONSTRUCTING while contributing. Interrupted sites retain
their active flags as in DozerAIUpdate. Incomplete structures keep pristine damage
art until completion, when their remaining health selects the damage state.

Bodies, scaffolds and plain auxiliary draw modules have independent condition and
transition tracks. The stock power-plant scaffold stays invisible while awaiting
its builder, erects through its keyed transition and holds its PARTIALLY_CONSTRUCTED
MANUAL/START_FRAME_LAST pose. Construction body/crane clips and map NIGHT variants
use the same draw path. Each module applies the original construction-percent
height offset only when its matched state has ADJUST_HEIGHT_BY_CONSTRUCTION_PERCENT
and the percent is nonnegative; the scaffold can stand at the site transform while
the body rises. Selling follows the [sale lifecycle](#selling-structures) below.

`construction_sale_and_factory_doors_follow_source_lifecycles` checks stock
Tournament Desert pause/resume, pristine construction art, fully raised scaffold,
teardown and read-only pose preparation. The installed command-bar test checks
creation, rise, completion/removal and restart. These are source-derived/local
integration checks. Frozen animated fog/scaffold poses, SNOW input, bone-attached
modules and construction particles remain unsupported.
The required single-pass material/shader
arrays, untextured meshes and alpha test are supported; triangles with mixed vertex
materials still reject. Alpha testing uses the original `0x60` reference with
GREATEREQUAL. Full lighting, draw-module selection, plant animation/particles and
upgraded attachments remain preview boundaries. See [MODELS](MODELS.md).

## Evidence and remaining scope

Source-derived: `ThingTemplate::calcTimeToBuild`, `Energy::getEnergySupplyRatio` and
the DozerAIUpdate progress fragment follow the source. Synthetic tests cover footprint sampling,
collision quirks, flattening/clone isolation and material/shader bindings/bounds.
Stock-data integration checks money/terrain/overlap rejection, interruption,
construction health/power/accounting, pause/resume/cancel/replacement, group builder
handoff, busy-target rejection and fresh-world lockstep. Synthetic mixed die-module
tests check callback order and DESTROYED filters. The installed viewer
check compares CLI/world checksums every tick, model groups, authoritative placement
and restart without opening a window. No stock-executable oracle or
agent visual/GPU verification is claimed.

That test omits map-object spawning. Cost modifiers are in [UPGRADES](UPGRADES.md) and
sabotage in [ATTACK](ATTACK.md); the side `HANDICAP_*` multipliers are not read (no stock
map sets one). Footprint clearing is under [Clearing the footprint](#clearing-the-footprint).
Sources are indexed in [SOURCE_INDEX](SOURCE_INDEX.md); coverage in [STATUS](STATUS.md).

## Selling structures

`MSG_SELL` sells the selected structures. `BuildAssistant::sellObject` sets the construction
percent to 99.9, marks the object sold and unselectable, deselects it for every player,
refunds its production queue and starts a countdown; `BuildAssistant::update` (after the AI
update, before the partition) lets the scaffold stand for 1.5 s, then lowers the percent by
100/90 per frame. Once it passes -50 the owner receives `SellPercentage` (50% in the stock
rules) of the build cost, the object is destroyed (no death explosion) and its power is
lost. Evidence is source-derived logic plus `base::dozer_structures`; no stock executable was
used. In it the first built power plant is sold at tick 2601 (percent 99.9, counting
down from tick 2646) and is gone at 2781 with $400 refunded and its five power lost. In
play, Delete sells the selection.

### Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Command | `MSG_SELL`, `AIGroup::groupSell` | `Message::Sell` |
| Start | `BuildAssistant::sellObject` | `World::sell_object` |
| Occupants | `ContainModuleInterface::onSelling`: garrisons remove everyone, open containers order exits, tunnels transfer or release riders | `contain_on_selling` |
| Stop and cleanup | `aiIdle`, `ParkingPlaceBehavior::killAllParkedUnits`, destroy produced mines | `sell_object`, `kill_all_parked_units` |
| Countdown, refund, destroy | `BuildAssistant::update` | `World::update_sell` |
| Frozen production | `ProductionUpdate::update` (`OBJECT_STATUS_SOLD`) | `update_production` |

Selling kills parked jets immediately; jets already airborne outside takeoff/landing
survive. Queue refunds happen at the start, the structure refund at completion, with
no duplicate refund from repeated sale orders. Stock-data local integration evidence:
`aircraft::selling_airfield_clears_parking_and_refunds_queue` and
`transport::selling_garrison_releases_occupants`. The active-opponent
`skirmish::player_defeats_the_usa_ai` reaches the AI's `SELL_EVERYTHING` cleanup.

At sale entry and the positive-to-zero construction-percent crossing,
`BuildAssistant` sets the draw's loop duration to TOTAL_FRAMES_TO_SELL_OBJECT / 2
(45 logic frames). The client follows `W3DModelDraw::setAnimationLoopDuration`,
including rounding the requested duration up to milliseconds. At the zero crossing
it clears PARTIALLY_CONSTRUCTED/ACTIVELY_BEING_CONSTRUCTED and sets SOLD, allowing
the scaffold's keyed teardown to finish before its invisible default state.

A completed sale pays the template's `RefundValue` when it has one, else SellPercentage of the
player's current build cost (`calcCostToBuild`, with cost modifiers).
A skirmish AI player sells every faction structure it captures (`Object::onCapture`).

## Dozer repair

`MSG_DO_REPAIR` sends the selected group to repair a damaged friendly (or neutral)
structure: `AIGroup::groupRepair` calls every member's `aiRepair`; a dozer's
`privateRepair` checks `ActionManager::canRepairObject` and the sole-healer rule, then
starts the repair task. It picks a spot beside the building (the same position search a
construction uses), drives there, and every frame heals
`maxHealth * RepairHealthPercentPerSecond / 30` through
`Object::attemptHealingFromSoleBenefactor` (one dozer at a time; the healer is remembered
for two frames) until the building is whole. An idle dozer that has been bored for
`BoredTime` also looks for the closest damaged friendly structure within `BoredRange` and
repairs it by itself. A computer player's DozerAIUpdate scans BoredRange times AIData
`AIDozerBoredRadiusModifier` (stock 2.0) for repairs and mines; a Worker always uses its
BoredRange (`getBoredRange`; `base::computer_dozers_look_twice_as_far_when_bored`). Evidence is source-derived logic plus
`base::dozer_structures`; no stock executable was used. In it, from tick 2701, an enemy
Ranger chips at the replacement power plant; the idle dozer repairs it back to 800 health
at 16 health per second, including while it is still under fire. In play, right click a
damaged friendly structure with a dozer selected.

A dozer holds a build and a repair task at once (`m_task[]`), as `DozerAIUpdate` does.
A new task cancels a pending one of the same kind, which idles the dozer. A repair
ordered while building idles the dozer only without a current task. The build waits
(its site pauses) while the newest order, the repair, is worked on. The update cancels
the repair once `canRepairObject` fails: the target is whole, dead, hostile or under
construction. So the "DOZER:RepairComplete" branch is reached only in the same frame.
The primary idle state then takes up the most recent remaining command
(`getMostRecentCommand`) when the AI is idle. Repairing borrows ACTIVELY_CONSTRUCTING.
Evidence: `base::dozer_repair_interrupts_and_resumes_its_build`.

### Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Command | `MSG_DO_REPAIR`, `AIGroup::groupRepair`, `DozerAIUpdate::privateRepair` | `Message::DoRepair`, `World::repair_object` |
| Checks | `ActionManager::canRepairObject`, `canAcceptNewRepair`, `getSoleHealingBenefactor` | `can_repair_object`, `sole_benefactor` |
| Approach | `findGoodBuildOrRepairPosition`, `DozerActionPickActionPos/MoveToActionPos` | the construction task stages (`Task.repair`) |
| Heal | `DozerActionDoActionState` (repair), `attemptHealingFromSoleBenefactor`, `ActiveBody::attemptHealing` | `heal_from_sole_benefactor` |
| Bored repair | `DozerPrimaryIdleState::update`, `findObjectToRepair`, `findMine` | `update_dozer_idle`, `find_object_to_repair`, `find_mine` ([mine clearing](ATTACK.md#mine-clearing)) |

Bridges and bridge towers are never repaired: `canRepairObject` refuses them ("repairing
bridges cut"), and that repair is the only caller of `BridgeBehavior::createScaffolding`, so
BridgeScaffoldBehavior and its scaffold objects stay unreachable stubs. A player's clicks on fogged
targets are refused by the viewer's picking, as `isObjectShroudedForAction` would. Not
ported: the other dozer types' tasks.

## Clearing the footprint

`BuildAssistant::clearRemovableForConstruction` destroys shrubbery, CLEARED_BY_BUILD
objects and dead objects in the footprint, and the client removes map trees and props
under it ([TERRAIN](TERRAIN.md#trees-and-bushes)). `moveObjectsForConstruction` orders
every unit with an AI that the player does not see as an enemy (its own, allied and
neutral units) to a random point around the structure, searching the template's box or a
10-high box of its major radius. `isLocationClearOfObjects` makes the location illegal
for immobile, disabled and (with a builder) enemy objects, and for a builder's ally that
is using an ability or AI_BUSY (Patch 1.01). Without a builder, as for the AI's placement probes,
every object counts as neutral. Evidence: `base::construction_moves_neutral_units_off_the_footprint`.
The placement ghost uses IGNORE_STEALTHED, so a non-allied stealthed, undetected and
undisguised object does not turn it red. Placing there still fails like any other
illegal spot (the logic and the click both count the object).

## GLA rebuild holes

`RebuildHoleExposeDie` leaves the dead structure's hole (`HoleMaxHealth`, the structure's team) unless
it was under construction, neutral or its player is dead (`isPlayerActive`). `RebuildHoleBehavior` regains `HoleHealthRegen%PerSecond`, waits
`WorkerRespawnDelay`, then makes an unselectable Worker that rebuilds the structure for free, skipping
the location and `canMakeUnit` checks. A dead Worker or site starts the wait again; a finished
structure removes the hole and the Worker, and a one-shot spawner on it does not spawn again. The
skirmish AI's build list follows the hole to the rebuilt structure. When the Worker starts (or
resumes) the structure, the hole's attackers and sticky bombs move to it, it takes the hole as
producer, and the hole is masked (`maskObject`): unselectable and no valid target, so an attack
ordered onto it approaches and then fails at range (`cannotPossiblyAttackObject`, TurretAI's
check; `base::rebuilding_hole_cannot_be_attacked`). A structure lost while still rebuilding
(OBJECT_STATUS_RECONSTRUCTING) unmasks its hole, becomes its spawner and hands its attackers
back; a lost Worker unmasks it too. The hole's `setGeometryInfo` copy is not kept: every stock
hole template already has its structure's geometry.

Upgrade-gated `FireWeaponWhenDeadBehavior`s fire only when active and no conflicting upgrade is
complete, so a Bomb Truck's default bomb detonates without its upgrades. None fires while its
object is under construction, so a cancelled China Power Plant does not explode
(`base::cancelled_china_power_plant_does_not_explode`). Only StartsActive or a
TriggeredBy upgrade activates one (`UpgradeMux::wouldUpgrade` needs a trigger), so a module with
neither never fires: the Toxin General's base Terrorist and Combat Bike toxin and the EMP Patriot
missile's ScudStormDamageWeapon.
