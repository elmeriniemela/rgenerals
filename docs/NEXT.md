# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

The immediate task is the tread and tire tracks USA vehicles leave on the
terrain; shadows and the remaining terrain and USA gaps follow.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- Original `TerrainTracksRenderObjClassSystem` and `TerrainTracksRenderObjClass`
  (`addCapEdgeToTrack`, `addEdgeToTrack`, `update`, `flush`), the W3DModelDraw
  TrackMarks/TrackMarksLeftBone fields and `W3DModelDraw::doDrawModule`'s track
  updates, via [SOURCE_INDEX](SOURCE_INDEX.md).
- Stock USA vehicle draw modules, the sim's moving objects and the viewer's terrain
  draw path. Keep source content read-only.

## Acceptance

- Port track creation, edge spacing, fading, the track limits and the draw pass as
  the original client does for each moving USA vehicle. Keep graphics and client
  state outside the authoritative core.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
