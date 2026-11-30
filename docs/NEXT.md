# Next: animate OCL debris

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals. One
stock draw gap remains from [VIEWER](VIEWER.md#particles): `W3DDebrisDraw`'s OCL
AnimationSet clips and FXFinal. They animate riders thrown off GLA bikes and
Technicals, and terrorists; the viewer draws them static. The logic already draws
the random anim-set index. The viewer's condition bindings are per template, and
all debris shares GenericDebris, so the debris clips need a per-object path. Fix new
play-test reports first, tracing the original call sites (D32 in
[DECISIONS](DECISIONS.md)).

## Outcome

- An animated debris object keeps its chosen anim set. The viewer plays it as
  W3DDebrisDraw does: INITIAL once, FLYING looping, and FINAL (or STOP) once it has
  been on the ground for more than three frames, which plays FXFinal.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- [VIEWER](VIEWER.md#particles), [MODELS](MODELS.md) and the original
  `W3DDebrisDraw.cpp` and `ObjectCreationList.cpp` via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- An exact-name stock-data viewer test covers a thrown bike rider's clips.
  Relevant unit tests, formatting and Clippy pass headlessly.
