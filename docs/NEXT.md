# Next: USA skirmish terrain parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Render the map's extra blend layer so three-way texture transitions follow the
original game. Continue toward a USA skirmish indistinguishable to a human player:
terrain, functionality, AI, controls, visuals, effects, animation and audio (D32 in
[DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#primary-blend-overlays) and
  [WORKFLOW](WORKFLOW.md#verification).
- Original `WorldHeightMap::getExtraAlphaUVData` and
  `HeightMapRenderObjClass::renderExtraBlendTiles`, via [SOURCE_INDEX](SOURCE_INDEX.md).
- `assets/src/map/tiles.rs`, viewer terrain geometry and shaders; preserve primary
  blend rules, independent extra-layer diagonals, lighting, fog and draw order.

## Acceptance

- Keep validated extra references and draw the stock third texture with the original
  corner alpha, flip and alpha compositing in the existing viewer path.
- Verify source-derived cases and Tournament Desert integration headlessly, with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including the remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
