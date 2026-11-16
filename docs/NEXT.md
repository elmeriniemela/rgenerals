# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

The immediate task is USA aircraft model-condition inputs and damaged-model
cross-hierarchy animation reuse. Follow the original jet/helicopter states and
HLod/HTree bone-index sampling rather than rejecting clips solely for differing
hierarchy names. Then cover remaining weapon/aim/reload conditions, UpgradeSubObject
visibility overrides, animation power/disabled pauses, frozen fog poses and shadows
that follow animated poses.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- [MODELS](MODELS.md#condition-models) and [AIRCRAFT](AIRCRAFT.md), then original
  JetAIUpdate/HelicopterAIUpdate model flags, HLodClass::Set_Animation and both HTree
  sampling paths via [SOURCE_INDEX](SOURCE_INDEX.md). Keep source content read-only.

## Acceptance

- Supply aircraft condition flags from authoritative state with original timing
  and update order. Reuse reached damaged-model clips by source pivot indices while
  preserving explicit bounds and malformed-data boundaries. Keep animation outside
  the authoritative core and avoid arbitrary visual timers.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
