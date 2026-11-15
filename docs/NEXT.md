# Next: USA skirmish terrain parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Match original terrain atlas mip generation and texture filter selection.
Continue toward a USA skirmish indistinguishable to a human player: terrain,
USA functionality, AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#stock-base-tiles) and
  [WORKFLOW](WORKFLOW.md#verification).
- Original `TerrainTextureClass::update`, its three-level A1R5G5B5 texture,
  and `TerrainShaderPixelShader` filter setup, via [SOURCE_INDEX](SOURCE_INDEX.md).
- Installed `GameData` terrain filter settings, the assets atlas builder and
  viewer atlas mip/sampler code. Keep source content read-only.

## Acceptance

- Match the original box-filtered atlas levels, quantization and wrapped class
  borders, and apply `TrilinearTerrainTex` to the appropriate texture stages in
  the existing base/primary/extra terrain path.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
