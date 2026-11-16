# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

The immediate task is W3DModelDraw condition-state selection for USA units and
structures: damaged and really-damaged models, per-condition models and animations.
Shadows following animated poses and the remaining USA gaps follow.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- [MODELS](MODELS.md), then the original `W3DModelDraw::setModelState`,
  `findBestInfo`, `ModelConditionInfo` parsing (ConditionState, TransitionState,
  AliasConditionState, Model, Animation, AnimationMode) and the Drawable's
  model-condition flags from body damage and object status, via
  [SOURCE_INDEX](SOURCE_INDEX.md).
- Stock USA W3DModelDraw/W3DTankDraw/W3DTruckDraw modules and the viewer's static
  model draw. Keep source content read-only.

## Acceptance

- Port condition-state matching and model and animation switching as the original
  does for USA objects. Keep graphics and client state outside the authoritative
  core.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
