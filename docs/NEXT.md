# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

The immediate task is terrain illumination from USA weapon and explosion light
pulses; continue resolving the remaining terrain and USA gaps afterward.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#primary-blend-overlays) and
  [WORKFLOW](WORKFLOW.md#verification).
- Original `LightPulseFXNugget`, `W3DDisplay::createLightPulse`,
  `W3DDynamicLight` and `BaseHeightMapRenderObjClass::doTheLight`, via
  [SOURCE_INDEX](SOURCE_INDEX.md).
- Stock USA FX lists and the existing effect events, client playback and terrain
  lighting path. Keep source content read-only.

## Acceptance

- Port source-derived pulse color, radius, fade and attenuation behavior into the
  existing USA skirmish presentation path, including primary and extra terrain
  blends. Keep graphics and client-frame state outside the authoritative core.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
