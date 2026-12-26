# Position and partition lifecycle

Terrain-backed object worlds own the source-derived PartitionManager spatial
registration and position broad phase. This is a movement prerequisite; commands
still hold at the Locomotor/Pathfinder boundary. Evidence is synthetic,
source-derived and local stock-data integration, not stock-executable parity.

## Implemented scope

The host reads GameData `PartitionCellSize` and each template's generated INI
geometry fields. Geometry defaults come from the ThingTemplate constructor:
SPHERE, not small, major/minor radius 1. INI geometry setters assign independent
fields; changing type does not normalize radii. The core uses logical terrain
extents, clamps cell size to at least 1, repairs sub-unit extents, and calculates
counts with the original reciprocal/multiply/ceil order.

Registration prepends master and dirty lists. Initial coverage is primed before
the first frame, as in GameLogic startup. Transform setters change authoritative
positions immediately; range queries read those positions. Cell updates remain
deferred until after sleepy updates, in original dirty-list order. Destroying an
object removes all coverage and pending dirty membership. Finite off-map transforms
remain valid; coverage clips to the partition and objects can return to it
(`finite_off_map_transforms_leave_cells_and_can_return`, source-derived).
Tiny transforms dirty coverage only when an individual XYZ or orientation difference exceeds 0.01;
successive tiny differences do not accumulate against the last registered cell.

All three footprints are ported: small geometry's clamped square, sphere/cylinder's
integer circle fill, and box's rotated half-cell sampling. Preserve traversal and
first-seen COI order, clipping, zero-size behavior and box step counts without the
commented-out +1. `calcMaxCoiForShape` intentionally falls through from circle to
box allocation; the commented small-object allocation shortcut stays disabled.

Coverage insertion prepends per-cell object lists. Dirty processing retains
collision-only versus cell-update status and upgrades without reordering. Possible
contact pairs retain original first encounter orientation, deduplicate unordered
pairs and prepend to the contact list. Immobile objects do not initiate scans.
Cell membership is stored sparsely; object/list and coverage traversal order are
preserved. Reports expose cell transitions rather than invoking unported callbacks.

Narrow collision geometry, contact normals, `onCollide`, collision re-dirtying,
`onPartitionCellChange` side effects, ghost/fog/shroud, containment, trigger areas,
dynamic geometry and closest-object/placement iterators remain open. Overlap
candidates never imply a real collision or drive avoidance/damage. No pathfinding,
physics, terrain snapping or automatic displacement is added here. Host bounds
reject nonfinite/oversized inputs; malformed original inputs are not a parity claim.

## Shroud and fog

Each player has `PartitionCell` shroud levels on the partition cells (current 1 =
shrouded at start, 0 = fogged, negative = clear; active shrouders 0). `Object::look`
reveals a `DiscreteCircle` of cells (`worldToCellDist` of the shroud clearing range, at
least one cell) for the controller and its allies (everyone for REVEAL_TO_ALL) and the
ShroudRevealToAllRange circle for enemies and neutrals; the range is ShroudClearingRange
(VisionRange when unset), and a structure under construction sees only its bounding
circle. `unlook` queues the undo for GlobalData UnlookPersistDuration frames;
`PartitionManager::update` relooks objects whose center cell changed, then runs the
due undos. Death, destruction, entering or leaving a container and a dozer
finishing a structure (`DozerAIUpdate`'s `handlePartitionCellMaintenance`) also relook; a
transport's riders do not look, a garrison's do. A lobby with shroud off runs
`revealMapForPlayer` (cells become fogged, not clear). `GameLogic::startNewGame` does
this for every skirmish slot unless Multiplayer.ini sets UseShroud; stock sets
`UseShroud = No`, so a stock skirmish starts fogged, not black (`skirmish::skirmish_start`).
`Object::getShroudedStatus` is clear when the object is ALWAYS_VISIBLE, outside the
partition or every cell it touches is clear; the UNFOGGED qualifier limits a human
player's automatic targeting (`getNextMoodTarget` called by the AI) to such objects.
Scenario expectations `clear_to`/`unseen_by` read it. `setShroudClearingRange` relooks
with the new range unless the object is still at the origin; [battle
plans](UPGRADES.md#battle-plans) scale it. `triggerSpecialPower` with a
location creates GameData's SpecialPowerViewObject (SuperweaponPing) for the controller with
ViewObjectRange, deleted after ViewObjectDuration (`createViewObject`); evidence
`aircraft::particle_beam_lights_trees`. CIA Intelligence (`SpyVisionSpecialPower`,
`SpyVisionUpdate`): firing the Strategy Center's power adds its owner to every enemy
object's look (`setUnitsVisionSpied`, `m_visionSpiedMask`) for BaseDuration (plus
BonusDurationPerCaptured per rider of a container, up to MaxDuration), then removes it;
only objects existing at activation are spied, and per-player counts are signed, so
objects made during the vision drop below zero when it ends (original behavior).
Evidence `base::cia_intelligence`. Each SpyVisionUpdate keeps its own state; the power
drives the object's first one (`findUpdateModule`). NeedsUpgrade modules start on their
upgrade for SelfPoweredDuration (zero: for good), and SelfPowered ones switch
themselves back on every SelfPoweredInterval. China's Internet Center shows Satellite
Hack One's owner every enemy command center for good, and Hack Two every enemy object
for 20 seconds every 4 minutes (`base::china_satellite_hacks_spy_on_enemies`). A
hacked building's vision ends; when the hack wears off, the timers restart, with no
interval meaning on at once and for good. A power-driven vision does not come back.

`DynamicShroudClearingRangeUpdate` changes sight every frame through its countdown
phases: wait, grow toward the native range, sustain, shrink toward FinalVision and
hold the final range. GrowInterval and ChangeInterval control when it applies the
range through `setShroudClearingRange`, including delayed unlook. The Spy Satellite
ping grows from zero to its native sight; the Spy Drone waits before widening to
FinalVision. Both powers run through the Command
Center's command buttons in `aircraft::command_center_support_powers` (source-derived
and local integration evidence).

Its GridDecalTemplate shows every player 30 additive decals of radius 100, created at
the object on the first update. While waiting or growing, `animateGridDecals` spreads
them on a ring of the current range plus two units per frame passed, snaps each to
23-unit cells and sets opacity 1 - range / native range. Sustaining or the end kills
them; shrinking leaves them as they were. `Shadow::setOpacity` ORs an additive
decal's scaled channels into the low byte. The Spy Drone's ShroudClearingRange 0
makes the opacity 0/0, so its ring stays a constant (112, 112, 224), while the Spy
Satellite ping (native 300) fades. `stock_spy_drone_grid_decals_widen_and_end`
(local integration) checks the ring.

The ShroudRevealToAllRange look is skipped while the object is stealthed and
undetected (a disguise still reveals). `Object::setStatus` relooks on stealth,
detected and disguised edges; the port checks each reveal-to-all object once a frame,
before the cell-change relooks. The stock-data `fog::` tests cover the lifecycle: a
mover's and a dead object's sight fading after the unlook persistence, transport
riders not looking until they leave, a captured structure looking for its new owner
while the former owner's sight fades, and a netted Scud Storm's reveal fading.

Object shrouders (`ActiveShroudUpgrade`, `Object::getShroudRange`) are not ported; no
stock object has a shroud range, and the waypoint shroud script action is in
[SCRIPTS](SCRIPTS.md). `Object::onDisabledEdge` runs whenever an object's disabledness
(any type but HELD) changes: at once for hacking, EMP, subdual, brown-outs and script
flags, and at the end of the frame for expiries and the other types. A disabled power
plant's production leaves and spy vision ends until the edge back
(`combat::subdued_power_plant_stops_producing`: Microwave Tanks hold a Power Plant
down). Capture of a spying building is ported, and so is [stealth](ATTACK.md#stealth). Ghost
objects and the fogged drawing are the [game client's](GAME.md#playing). Synthetic tests cover the cell levels and
the circle; `skirmish::skirmish_start` checks what player 1 sees.

## Identity and shared reports

Terrain-backed scenarios use `rgenerals-object-world-spatial-v1`: configuration adds
partition dimensions/cell size/template geometry, and state hashes positions,
orientations, geometry, dirty order, coverage, center cells and per-cell list order.
Last-update diagnostics are excluded from identity. This is a diagnostic checksum,
not original XferCRC. Object worlds without terrain keep v3.

CLI and game client read `partition` and every-tick `tick_partition` from the same core.

The single-result FASTER_GCO closest-object search serves idle acquisition:
source radius buckets, COI deduplication, strict boundary distance and first
successful radius/tie ordering; iterator/priority sorting remains open.

## Verification

Coverage, capacity, coordinate and transform predicates follow the original routines.

Synthetic lifecycle tests cover dirty upgrades, stale coverage, pair ordering,
collision-only updates, immobile objects, out-of-map transitions, duplicate
registration, unregister-before-update and cloning. Object tests change positions
headlessly and verify immediate range changes, deferred membership, checksum
identity, orientation, destruction and RNG isolation.
[Physics](LOCOMOTOR.md#ground-force-and-translation-physics) extends the partition fixture.
