# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

The immediate task is Tournament Desert's trees and bushes, which are not drawn
yet (W3DTreeDraw); roads and the remaining terrain and USA gaps follow.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope),
  [VIEWER](VIEWER.md) and [WORKFLOW](WORKFLOW.md#verification).
- Original `W3DTreeDraw`, `W3DTreeBuffer` (`addTree`, `updateTexture`, `loadTreesInVertexAndIndexBuffers`,
  `drawTrees`, sway and topple) and `BaseHeightMapRenderObjClass::addTree`, via
  [SOURCE_INDEX](SOURCE_INDEX.md).
- Tournament Desert's tree and bush map objects, their stock W3DTreeDraw modules
  and the viewer's static model and terrain draw path. Keep source content read-only.

## Acceptance

- Draw the map's W3DTreeDraw objects as the original does: model, texture, scale and
  random scale, placement, lighting, wind sway, and the shroud. Port toppling where
  USA units knock trees over. Keep graphics and client state outside the authoritative
  core.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
