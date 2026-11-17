# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

Next give scorch marks the original per-cell diagonals: `getTerrainTexture` fills
`m_cellFlipState` from `getAlphaUVData` at load, and `updateScorches` splits cells
by `getFlipState`. Then address play-test reports within the
[milestone 6 checklist](PLAN.md#milestones).
Linked two-turret and AltTurret AI stay reported boundaries for 7a.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- `WorldHeightMap::getTerrainTexture`, `BaseHeightMapRenderObjClass::updateScorches` and
  `getFlipState` via [SOURCE_INDEX](SOURCE_INDEX.md), then `viewer/src/scorch.rs`
  and the atlas `cell_flips`. Keep source content read-only.

## Acceptance

- Scorch cells split on the load-time flip table (blend and cliff diagonals),
  which flattening does not update; the logical ground provider stays independent.
- Verify a synthetic flipped cell and a stock Tournament Desert scorch headlessly
  with focused tests, formatting and Clippy; update the scorch section of
  [TERRAIN](TERRAIN.md#scorch-marks).
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
