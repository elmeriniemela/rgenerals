# USA dozer construction

The first construction path is `MSG_DOZER_CONSTRUCT`: a single selected USA dozer
orders a stock power plant, pays for it, finds its dock through the live ground
pathfinder, builds it and moves away. Resume and cancel commands support interrupted
work, full refunds and replacement on the cleared footprint. CLI and viewer share the authoritative world.
This is a bounded milestone 5 increment, not a complete base-building sandbox.

## Command and lifecycle

Schema-2 scenarios enable construction with explicit player balances and
`shroud_disabled: true`; fog-of-war gameplay remains unported. The host resolves
stock command sets/buttons, buildability, object prerequisites, maximum counts,
cost/time/energy, geometry, terrain restrictions and placement GameData. Neutral
handicap/faction modifiers and human construction rules are the current scope.
Science prerequisites and sphere footprints reject; cylinder footprints (Patriot) are accepted. Supply centers (`CANNOT_BUILD_NEAR_SUPPLIES`) follow
`BuildAssistant`'s border rule: only the closest `SUPPLY_SOURCE` by bounding-circle distance within
the footprint radius plus twice `SupplyBuildBorder` is tested, against its footprint expanded by the
border. A finished structure runs `SupplyCenterCreate::onBuildComplete` (the center joins the supply
managers; its dock exists from site creation) and a producer's queue exists from creation. Barracks,
supply center and war factory are covered by [PRODUCTION](PRODUCTION.md) and the base-expansion scenario.

The command validates the builder's command set, idles the dozer, checks money and
legal placement, and uses the shared object factory (including module constructor
random draws and wake frames). A site starts at one health, zero construction
percent and awaiting construction. Creation withdraws its cost. Placement checks
original narrow collisions, structure bib/factory-exit overlaps, quick reachability,
30/10-unit footprint samples, restricted tiles, cliffs/water, map edges and height
variation. Rectangle collision retains the original corner-only overlap quirk.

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
the original site's active-construction flag remains set on interruption.

The USA base-expansion scenario (`scenarios/base-expansion.json`) builds a barracks, a supply center and a war
factory in sequence; the center and factory prerequisites, the refused site beside a supply pile, a
cancelled center and full-base lockstep replay are checked with stock data.

The following source-derived ordering governs resume/cancel within the current
same-owner scope; alliances remain unported. Entry points are in
[SOURCE_INDEX](SOURCE_INDEX.md).

| Trigger | Ordered behavior | Original source |
|---|---|---|
| Resume | Check dozer/site predicates; a previous builder blocks takeover only with a current build task, allowing later group members to replace a pending order. | `ActionManager::canResumeConstructionOf`, `AIGroup::groupResumeConstruction`, `DozerAIUpdate::aiDoCommand` |
| Builder takeover | The move-state sole-builder check retires the losing task; missing targets fail through build states before task cancellation. | `DozerAIUpdate.cpp`: move/pick states, internal task completion/cancellation |
| Cancel | Require one selected owned unfinished structure; deposit full current cost with unsigned wrapping, then kill with UNRESISTABLE/NORMAL damage. | `GameLogicDispatch.cpp`: MSG_DOZER_CANCEL_CONSTRUCT; `Money::deposit`, `Object::kill` |
| Death and removal | Run die filters in behavior order; DestroyDie queues end-of-tick destruction. Remove partition/footprint, scheduler handles and site ownership there; completed structures also remove energy. | `Object::onDie`, `DestroyDie::onDie`, `GameLogic::destroyObject`/`processDestroyList`, `Player::becomingTeamMember` |

Death OCL/FX/script callbacks remain explicitly unsupported.

## Presentation and demo

```bash
cargo run --release -p rsage-viewer -- scenarios/dozer-build-lifecycle.json --paused
```

The lifecycle scenario checks pause/resume, full refund and footprint reuse, ending
with two completed plants, $8400 and ten power. The retained first-build scenario
checks site creation at tick 31 ($9200, one health, no power), completed
health 800/five power, and the dozer's departure. Existing HUD panels show progress,
cash and power. Construction-state meshes/crane clips are unported: the first normal
ABPWRPLANT model appears at completion. Its required single-pass material/shader
arrays, untextured meshes and alpha test are supported; triangles with mixed vertex
materials still reject. Alpha testing uses the original `0x60` reference with
GREATEREQUAL. Full lighting, draw-module selection, plant animation/particles and
upgraded attachments remain preview boundaries. See [MODELS](MODELS.md).

## Evidence and remaining scope

Source-derived: the existing geometry C++ harness extracts whole
`ThingTemplate::calcTimeToBuild`, `Energy::getEnergySupplyRatio` and the DozerAIUpdate
progress fragment. Eighty-four duration/progress cases compare integer frames,
contribution counts and final float bits. Synthetic tests cover footprint sampling,
collision quirks, flattening/clone isolation and material/shader bindings/bounds.
Stock-data integration checks money/terrain/overlap rejection, interruption,
construction health/power/accounting, pause/resume/cancel/replacement, group builder
handoff, busy-target rejection and fresh-world lockstep. Synthetic mixed die-module
tests check callback order and DESTROYED filters. The installed viewer
check compares CLI/world checksums every tick, model groups, authoritative placement,
expectations and restart without opening a window. No stock-executable oracle or
agent visual/GPU verification is claimed.

Moving friendly units from a footprint and clearing removable scenery explicitly
reject until ported. This scenario omits map-object spawning. Repair/mines, rebuilds, damage/disabled-builder behavior, alliances, handicap/faction
bonuses and sabotage remain open. StructureBody supplies the
shared health interface; rubble/death effects, script/upgrade/maintenance/OCL/audio
completion callbacks remain explicit module boundaries. Human command-bar placement,
interactive build buttons and selection of the new structure are also unported.
Sources are indexed in [SOURCE_INDEX](SOURCE_INDEX.md); coverage in [PARITY](PARITY.md).
