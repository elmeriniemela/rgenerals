# Ground pathfinder

`route::Pathfinder` classifies the maximum pathfind extent into 10-unit cells (clear,
cliff, water, pinched margin) from the height map and PolygonTriggers, and runs the
original ground search over it. The same classified grid feeds the CLI inspector and
the game client's pathfinder overlay (G), which has no simulation side effects.
Evidence: source-derived; stock-data movement and skirmish tests exercise routing on
Tournament Desert (local).

## Route search

Ports `newMap` zones, `clientSafeQuickDoesPathExist`, `findPath` with its hierarchical
block pass, `internalFindPath` A*, the straight-line probe, `buildActualPath` and
ground `Path::optimize`, keeping the 30,000-entry cell-info pool, 16-bit costs, 14-bit
zones, the 1.04 `hasInfo` early return and `getRadiusAndCenter` footprints. Unit
goal and position occupancy, `adjustDestination`, `tightenPath`, separate aircraft
goal cells, `findAttackPath` for ground attackers and structure footprints as
obstacles are ported too; live move and attack orders use them.

## Not ported

- The animated water grid stays off, as on every Zero Hour map
  ([TERRAIN](TERRAIN.md#remaining-scope)); PolygonTriggers v1 is rejected because its
  default water rectangle needs GlobalData WaterExtentX/Y.
