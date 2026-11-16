# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

The immediate task is terrain scorch marks left by USA weapon detonations and
deaths; continue resolving the remaining terrain and USA gaps afterward.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#dynamic-light-pulses) and
  [WORKFLOW](WORKFLOW.md#verification).
- Original `TerrainScorchFXNugget`, `W3DTerrainVisual::addScorch` and
  `BaseHeightMapRenderObjClass::addScorch`, `updateScorches` and `drawScorches`, via
  [SOURCE_INDEX](SOURCE_INDEX.md).
- Stock USA FX lists and the viewer's `Particles::fx_at` FX playback and terrain
  draw path. Keep source content read-only.

## Acceptance

- Port the source-derived scorch type, radius, placement, texture cells, mark limit
  and lighting into the existing USA skirmish terrain draw. Keep graphics and client
  state outside the authoritative core.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
