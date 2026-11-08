# Ground Pathfinder terrain classification and route search

The pure simulation provider classifies the original maximum pathfind extent into
10-unit ground cells. This is the static terrain subsystem, exposed through a shared
CLI/viewer inspector. The original ground search runs over it (see
[Route search](#route-search)); live move orders do not use it yet.
Evidence is synthetic/source-derived and local integration; no stock executable
comparison has run.

## Inputs and original rules

The bounded PolygonTriggers v1–4 reader retains file order, signed integer points,
water/river flags and layer names, and discards fewer-than-two-point triggers.
The inspector rejects v1 because its synthesized default water rectangle requires
GlobalData WaterExtentX/Y. River flags do not change polygon water queries.
The optional animated water grid is explicitly disabled; the inspector is not
complete passability for maps with grid water enabled by runtime configuration.

Water queries round XY with floor(value + 0.5), preserve the original asymmetric
polygon edges and signed 32-bit intersection arithmetic, and use point zero's Z.
Selection starts at height zero: negative water is ignored, higher overlapping
water wins, and later equal-height polygons win. Underwater is strictly ground Z
less than selected water Z. Height interpolation/cliff inputs use the existing
logical terrain provider, independent of rendering.

Grid allocation is x-major with contiguous Y, bounded by maximum extent / 10,
with the high indices decremented. Each cell checks cliff at its lower-left corner
and all four water corners in original order; any underwater corner overrides cliff.
The original three subsequent passes mark clear cliff neighbors, convert those
pinched cells to cliffs, then mark a further clear pinched margin. This preserves
the original bitwise cliff-type test and avoids cascading conversion.

Generated original cell/surface enums support the terrain and position predicates.
The terrain predicate accepts obstacle/impassable types; position legality instead
checks legal surfaces, with explicit ignored-obstacle and crusher/fence overrides.
Pinched alone does not forbid either predicate. This grid initializes no object
occupancy; layers, zones, search, path optimization, goal/unit flags, collision and
normal move/attack-approach integration remain open. Diagnostic locomotor goals
still assume legal terrain and are not routed by this provider.

## Route search

`route::Pathfinder` ports `newMap` zone calculation, `clientSafeQuickDoesPathExist`,
`findPath` with its hierarchical block pass, `internalFindPath` A*, the straight-to-goal
line probe, `buildActualPath`/`prependCells` and ground `Path::optimize`. It keeps
the 30,000-entry cell-info pool and free-list, 16-bit costs, 14-bit cell zones,
the unused layers' zone numbers, the 1.04 hierarchical `hasInfo` early return,
blocked-diagonal tests, tunneling, `getRadiusAndCenter` footprints and `ClipLine2D`.
Ranger radius 7 becomes a non-centered radius-1 footprint, so goals land at
`(cell + 0.05) * 10`.

Unit goal/position occupancy (`updateGoal`/`removeGoal`/`updatePos`/`removePos` and
the cell flag transitions), `checkForMovement`/`checkDestination` with ally/enemy,
infantry-through-infantry and ally-blocked costs, `snapPosition`,
`snapClosestGoalPosition`, `goalPosition`, `adjustDestination` with its 400-cell
spiral, `tightenPath`, `checkPathCost` (including its list-leaking early return) and
ground `Path::computePointOnPath` with its 20-use cache are ported.
HOVER/WINGS destinations use separate aircraft goal cells (`updateAircraftGoal`):
`checkDestination` ignores ground occupancy for those movers and rejects another
aircraft's goal. Moving or removing an aircraft frees its old reservation.
Evidence: source-derived `aircraft_destinations_reserve_separately_from_ground_units`
and the stock [drone](UPGRADES.md#drones) command paths. `tightenPath`
passes an uninitialized position into `checkForAdjust`; where the original would read
it, the port rejects the cell and counts the read as an explicit boundary.

`findAttackPath` is ported for ground attackers: the half-cell direct probe toward the
victim, the closest-hierarchical pass, the attack-distance A* cost branch, the
2,500-cell limit and the vehicle backoff from blocked cells, with
`Weapon::isGoalPosWithinAttackRange`/`getAttackDistance` (2D, RATIONALIZE range) and
`isAttackViewBlockedByObstacle`'s terrain firing line of sight (cylinder heights).

Structure footprints are ported: `classifyObjectFootprint` and
`internal_classifyObjectFootprint` (box corners via CRT `cosf`/`sinf`, cylinder and
sphere radii, the impassable/pinched passes), `setTypeAsObstacle`/`removeObstacle`,
`markZonesDirty`/`updateZonesForModify`, the obstacle branches of the movement
predicates, `checkDestination`, `internalFindPath`'s goal re-zoning, the dozer
allowance and `attackBlockedByObstacleCallback` in the attack line of sight. A frame
whose `m_nextFrameToCalculateZones` has come recalculates zones and processes no
pathfind requests. `classifyFence` reads an uninitialized `cellBounds.hi`, so fences
(and wall-layer removal) are explicit boundaries. Bridges, walls,
crusher levels above zero and closest/patch/safe searches are not ported.

## Inspection and viewing

```bash
target/release/rsage --json assets pathfinding --profile artifacts/stock.json \
  'maps/tournament desert/tournament desert.map' --point 950 1350
target/release/rsage --json assets pathfinding --profile artifacts/stock.json \
  'maps/tournament desert/tournament desert.map' --route 1010 649 1899 1597
```

Green is clear ground, red is original/expanded cliff, blue is polygon water and
amber is the outer clear pinched margin. Outside the maximum pathfind extent keeps
the regular terrain texture. The overlay shows categories on the existing height
mesh, not a rendered water surface. With G off the normal terrain preview
is retained. The same immutable classified grid feeds CLI inspection and actual
prepared viewer vertex values; the overlay has no simulation/RNG side effects.
User visual-review state lives only in [UAT](UAT.md).

## Evidence

`tools/pathfinding.py` extracts whole original PolygonTrigger bounds/ray,
TerrainLogic water and Pathfinder classifyMap/surface/predicate methods. It reuses
the logical terrain harness. Grid visual service returns disabled, layers are
unused and zone calculation is a no-op; this is classification evidence only.
Original arithmetic uses x87 single precision and wrapping integer operations.
Generated enums come directly from the source headers.

`tools/route.py` compiles the real `AIPathfind.h` with engine-type stubs and
extracts the zone, cell-list, search, path-build and optimize methods. Five synthetic
maps (flat, cliff walls, water islands, cliff noise) compare all cell zones, zone
equivalency and block tables, then 1,160 sequential queries for three mover sizes and
eight surface masks: zone screen, block passable flags, free cell infos, cumulative
cells and every path node's bits, layer, optimize flag and next-optimized segment.
127 queries find paths (2,953 nodes). Each map then runs a 295–299-operation script for
six objects on two teams (infantry, vehicle, small and large footprints): positions,
goals, removals, plain and group destination adjustment, snaps, path cost, line
passability, `adjustToPossibleDestination` (after every adjustment, same target),
attack view/range/paths (weapon, distance and LOS methods extracted from
Weapon.cpp and PartitionManager.cpp) and findPath with eight point-on-path probes.
Four structures (cylinder, transparent box, small and plain sphere) are inserted at
frame 0 and randomly removed/reinserted with zone recalculations; results, every
occupied cell, free infos, uninitialized reads, dangling lists, every obstacle cell's
ID/type/pinched state, an FNV hash of all cell zones and the next zone frame match
after each operation.
The 135-degree turn-cost tie-break and ally-blocked paths are not yet sensitive in
these vectors.

Twelve synthetic maps compare every classified cell and 2,688 water queries, including
negative/overlapping/tied water, edge rounding, varying heights, cliff margins and
integer intersection overflow. All 1,024 type/mask/override predicate combinations
match. Reader tests cover versions, order/discard rules, Latin-1, truncation, malformed
counts and trailing data. Headless shader/layout tests cover the extra vertex input.

The `installed` test's `content` module sends installed compressed map bytes through the existing
original decoder/height/cliff routines, retains stock bytes only in memory, and
compares all grid cells and water samples against original routines. Tournament
Desert has 55,080 classified cells and 189 water samples; Tournament Island has
124,254 cells and 177 samples. It also compares
the actual prepared viewer vertex-classification SHA-256 with CLI cells, including
border offsets and outside-grid vertices. Default maps are Tournament Desert and
Tournament Island; the latter exercises polygon water. Full acceptance owns frozen
scenario CRCs and every-tick CLI/viewer locomotor/physics/AI agreement, including
full locomotor-demo report equality with and without the overlay.
