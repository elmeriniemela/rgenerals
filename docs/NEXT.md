# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

The immediate task is shadows: the stock Shadow types of USA units, structures and
trees (SHADOW_VOLUME, SHADOW_DECAL, SHADOW_ALPHA_DECAL and tree DoShadow decals);
the remaining terrain and USA gaps follow.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- Original `W3DShadowManager`, `W3DProjectedShadowManager` (decals, `queueDecal`,
  `flushDecals`), `W3DVolumetricShadowManager` and the ThingTemplate Shadow,
  ShadowSizeX/Y, ShadowTexture and ShadowOffset fields, via
  [SOURCE_INDEX](SOURCE_INDEX.md).
- Stock USA templates' shadow settings, the map's shadow color and sun direction, and
  the viewer's model and terrain draw paths. Keep source content read-only.

## Acceptance

- Port each shadow type's geometry, projection, color, sizing and draw order as the
  original draws it for USA objects and trees. Keep graphics and client state
  outside the authoritative core.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
