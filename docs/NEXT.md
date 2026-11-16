# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

The immediate task is trees reacting to units: push-aside of bushes and
toppling, sinking and removal of trees that USA vehicles crush; shadows, tread
tracks and the remaining terrain and USA gaps follow.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- Original `W3DTreeBuffer::unitMoved`, `pushAsideTree`, `applyTopplingForce`,
  `updateTopplingTree`, the sink and kill logic in `drawTrees`, and the W3DTreeDraw
  topple fields (ToppleFX, BounceFX, InitialVelocityPercent, SinkTime ...), via
  [SOURCE_INDEX](SOURCE_INDEX.md).
- The viewer's `tree.rs` forest, the sim's crusher objects and positions, and FX
  playback. Keep source content read-only.

## Acceptance

- Port push-aside, toppling (direction, speeds, bounce, FX), sinking and removal as
  the original client does for each moving unit. Keep graphics and client state
  outside the authoritative core.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
