# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

The immediate task is installed USA animation-asset coverage: compressed-only
clips and embedded-animation bit channels currently rejected by the W3D reader.
Then supply construction and production-door model-condition inputs from the
original Drawable lifecycle, followed by aircraft and remaining weapon/aim/reload
conditions, UpgradeSubObject visibility overrides, animation power/disabled pauses
and frozen fog poses, followed by shadows that follow animated poses.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- [MODELS](MODELS.md#condition-models), original HCompressedAnimClass, MotionChannel
  bit channels and HTree sampling via [SOURCE_INDEX](SOURCE_INDEX.md); inspect the
  AITECH idle and Air Force command-center clips through the read-only VFS.

## Acceptance

- Decode the reached USA clip formats from the original loader and sampler and
  verify their live condition binding headlessly. Keep client animation outside
  the authoritative core; preserve explicit boundaries for remaining formats.
- Subsequent construction and door inputs must follow the original update order,
  including compound and interrupted states, without arbitrary visual timers.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
