# Next: USA skirmish terrain parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Port the terrain's scrolling cloud shadows, following the original shader
selection, time-of-day rules and texture motion. Continue toward a USA skirmish indistinguishable
to a human player: terrain, USA functionality, AI, controls, visuals, effects,
animation and audio (D32 in [DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- Original `HeightMapRenderObjClass` terrain shader selection and
  `TerrainShader2Stage::updateNoise1`/`RoadShader2Stage` cloud passes, via
  [SOURCE_INDEX](SOURCE_INDEX.md).
- The installed stock cloud settings and textures, the assets map loader,
  and viewer terrain shaders. Keep source content read-only.

## Acceptance

- Match `UseCloudMap`, night suppression, scrolling world-coordinate mapping,
  texture sampling and modulation on base, primary and extra terrain blends in
  the existing path. Keep client animation timing out of the simulation.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
