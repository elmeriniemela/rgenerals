# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

The immediate task is volume shadows (SHADOW_VOLUME), which most USA vehicles,
aircraft and structures cast; decal shadows are drawn. The remaining terrain and USA
gaps follow.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- [MODELS](MODELS.md#shadows), then the original `W3DVolumetricShadowManager` and
  `W3DVolumetricShadow` (silhouettes, extrusion, ShadowSizeX's elevation limit,
  stencil passes and the shadow color), via [SOURCE_INDEX](SOURCE_INDEX.md).
- Stock USA templates' shadow settings, the map's shadow color and sun direction, and
  the viewer's model and terrain draw paths. Keep source content read-only.

## Acceptance

- Port volume shadow geometry, light direction, length limits, stenciling and color
  as the original draws them for USA objects. Keep graphics and client state outside
  the authoritative core.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
