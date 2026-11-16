# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

Linked two-turret and AltTurret AI stay reported boundaries for 7a. Next port
frozen fog poses through the existing shared pose sampler. The rest of the
milestone 6 checklist ([PLAN](PLAN.md#milestones)) follows: clip status,
transport/parachute/freefall draw conditions and play-test reports.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- [MODELS](MODELS.md), then original GhostObject, W3DGhostObject and W3DModelDraw
  snapshot/pose paths via [SOURCE_INDEX](SOURCE_INDEX.md). Keep source content
  read-only.

## Acceptance

- Capture the last visible model, animation frame and sub-object visibility for
  fog snapshots; retain frozen primary and auxiliary poses after live actors change
  state or disappear, following the original source's visibility lifecycle.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
