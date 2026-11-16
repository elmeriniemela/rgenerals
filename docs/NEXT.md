# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

The immediate task is USA construction and production-door model-condition inputs:
map the authoritative lifecycle onto the original Drawable flags and feed the
condition animation state machine. Then cover aircraft conditions, damaged-model
cross-hierarchy clip reuse, remaining weapon/aim/reload conditions, UpgradeSubObject visibility overrides, animation power/disabled
pauses, frozen fog poses and shadows that follow animated poses.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- [MODELS](MODELS.md#condition-models), [CONSTRUCTION](CONSTRUCTION.md) and
  [PRODUCTION](PRODUCTION.md), then original Drawable construction/selling flags,
  ProductionExitUpdate doors and W3DModelDraw animation durations via
  [SOURCE_INDEX](SOURCE_INDEX.md). Keep source content read-only.

## Acceptance

- Supply construction and door condition flags with original timings and update
  order, including compound and interrupted states. Keep animation outside the
  authoritative core; do not substitute arbitrary visual timers for missing inputs.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
