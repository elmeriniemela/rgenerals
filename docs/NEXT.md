# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

The immediate task is remaining USA weapon/aim/reload model-condition inputs.
Follow the original weapon slots and aim/reload state timing, then port
UpgradeSubObject visibility overrides, animation power/disabled pauses, frozen fog
poses and shadows that follow animated poses. Transport/parachute/freefall draw
conditions also remain within USA parity.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- [MODELS](MODELS.md#condition-models) and [AIRCRAFT](AIRCRAFT.md), then original
  W3DModelDraw weapon conditions, WeaponSet model flags and UpgradeSubObject
  visibility via [SOURCE_INDEX](SOURCE_INDEX.md). Keep source content read-only.

## Acceptance

- Supply weapon condition flags from authoritative state with original timing
  and update order. Preserve per-slot aim, firing and reload distinctions. Keep
  animation outside the authoritative core and avoid arbitrary visual timers.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
