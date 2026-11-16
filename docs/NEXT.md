# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

The immediate task is Tournament Desert's roads and sidewalks (ObjectsList road
pieces), which are not drawn yet; tree toppling and the remaining terrain and USA
gaps follow.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- Original `W3DRoadBuffer` (`loadRoads`, `addMapObject`, `updateCounts`,
  `loadRoadsInVertexAndIndexBuffers`, curves, joins, tees and `drawRoads`) and the
  stock Roads.ini `TerrainRoad` definitions, via [SOURCE_INDEX](SOURCE_INDEX.md).
- Tournament Desert's road-flagged map objects and the viewer's terrain draw path.
  Keep source content read-only.

## Acceptance

- Draw the map's road segments as the original does: segment pairing, widths,
  textures, curves and joins, terrain-following geometry, lighting, draw order and the
  shroud. Keep graphics and client state outside the authoritative core.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
