# Ground Pathfinder terrain classification and route search

The pure simulation provider classifies the original maximum pathfind extent into
10-unit ground cells. This is the static terrain subsystem, exposed through a shared
CLI/game client inspector. The original ground search runs over it (see
[Route search](#route-search)); live move orders do not use it yet.
Evidence is synthetic/source-derived and local integration; no stock executable
comparison has run.

## Inputs and original rules

The bounded PolygonTriggers v1–4 reader retains file order, signed integer points,
water/river flags and layer names, and discards fewer-than-two-point triggers.
The inspector rejects v1 because its synthesized default water rectangle requires
GlobalData WaterExtentX/Y. River flags do not change polygon water queries.
The animated water grid stays off, as on every Zero Hour map
([TERRAIN](TERRAIN.md#remaining-scope)).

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
passes an uninitialized local position into `checkForAdjust`; as compiled it holds the
last destination a call wrote, so the port passes that and rejects cells before the
first success.

`findAttackPath` is ported for ground attackers: the half-cell direct probe toward the
victim, the closest-hierarchical pass, the attack-distance A* cost branch, the
2,500-cell limit and the vehicle backoff from blocked cells, with
`Weapon::isGoalPosWithinAttackRange`/`getAttackDistance` (2D, RATIONALIZE range) and
`isAttackViewBlockedByObstacle`'s terrain firing line of sight (cylinder heights).
The attack states (`outOfWeaponRangeObject`, approach, pursuit, `computeAttackPath`'s
in-range stop) and `isViewBlockedByObstacle` skip that view check for a victim that
is significantly above the terrain
(`combat::tunnel_defender_shoots_a_helicopter_over_its_barracks`).

Structure footprints are ported: `classifyObjectFootprint` and
`internal_classifyObjectFootprint` (box corners via CRT `cosf`/`sinf`, cylinder and
sphere radii, the impassable/pinched passes), `setTypeAsObstacle`/`removeObstacle`,
`markZonesDirty`/`updateZonesForModify`, the obstacle branches of the movement
predicates, `checkDestination`, `internalFindPath`'s goal re-zoning, the dozer
allowance and `attackBlockedByObstacleCallback` in the attack line of sight (the
attacker's own, its container's and its slaver's obstacles never block it, nor the
victim's or its slaver's; `combat::stinger_site_soldiers_shoot_past_their_own_site`). A frame
whose `m_nextFrameToCalculateZones` has come recalculates zones and processes no
pathfind requests. `classifyFence` marks a one-tenth-cell-thick strip of `FenceWidth`
along the object's facing, starting at `-FenceXOffset`, sampled every half cell.
Fence cells carry the original fence obstacle bit; removal refreshes zones. The
original leaves `cellBounds.hi` uninitialized; the port starts both bounds at the
object's cell. Local stock-data gameplay `movement::ranger_walks_around_a_fence`
checks arrival beyond a ChainLinkFence barrier. Bridge and wall layers are described
in [TERRAIN](TERRAIN.md#bridges) and [walls](TERRAIN.md#walls). Closest-path, patch-path and safe-path searches are ported
(`find_closest_path`, `patch_path`, `find_safe_path`). `findClosestPath`,
`checkPathCost` and `adjustToPossibleDestination` take the goal on the destination's
layer and start on the mover's (or the start point's) layer and change layers at bridge
entry cells, so a unit on a deck never plans from the ground under it
(`movement::humvee_on_a_bridge_paths_to_its_attack_target`). The hierarchical
pre-search does the same: a goal on a bridge matches its layer's zone in any block, and
a start on a deck continues from the ground cells at both of the bridge's ends. Crusher zones
(`crusherGround`) join fence obstacle cells to the clear ground beside them, so a
crusher's zone checks see through fences; `movement::crusader_drives_out_through_a_fenced_box`
checks a Crusader leaving a sealed fence box. Wall pieces leave the wall layer as
they are removed ([walls](TERRAIN.md#walls)).

## Inspection and viewing

```bash
target/release/rgenerals-cli --json assets pathfinding \
  'maps/tournament desert/tournament desert.map' --point 950 1350
target/release/rgenerals-cli --json assets pathfinding \
  'maps/tournament desert/tournament desert.map' --route 1010 649 1899 1597
```

Green is clear ground, red is original/expanded cliff, blue is polygon water and
amber is the outer clear pinched margin. Outside the maximum pathfind extent keeps
the regular terrain texture. The overlay shows categories on the existing height
mesh, not a rendered water surface. With G off the normal terrain preview
is retained. The same immutable classified grid feeds CLI inspection and actual
prepared game client vertex values; the overlay has no simulation/RNG side effects.

## Evidence

PolygonTrigger bounds/ray, TerrainLogic water and Pathfinder classifyMap/surface/
predicate methods are ported from the source (`pathfinding_constants.rs` holds the
enums from its headers); grid water is disabled and layers are unused. The zone,
cell-list, search, path-build and optimize methods follow `AIPathfind.h`. Synthetic
tests cover aircraft destination reservation; the stock-data movement and skirmish
tests exercise routing, adjustment and occupancy on Tournament Desert.

Reader tests cover versions, order/discard rules, Latin-1, truncation, malformed
counts and trailing data. Headless shader/layout tests cover the extra vertex input.
Tournament Desert has 55,080 classified cells and 189 water samples; Tournament Island
has 124,254 cells and 177 samples (polygon water).
