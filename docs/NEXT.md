# Next: condition states of further W3DModelDraw modules

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals. A
stock draw gap remains in [VIEWER](VIEWER.md#playing): every further plain
W3DModelDraw module draws only its default model, bind-posed. Their condition
models, damage states, idle clips and ghosts are not ported. Building lights,
dishes and control rods therefore stay pristine on a damaged or rubbled
structure. Fix new play-test reports first, tracing the original call sites (D32
in [DECISIONS](DECISIONS.md)).

## Outcome

- Each further W3DModelDraw module of a drawable runs its own condition state
  machine from the drawable's flags: model, clip and hide/show per state. This
  includes damage, rubble and night. A fogged structure's ghost keeps them.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- [VIEWER](VIEWER.md#playing), [MODELS](MODELS.md#condition-models) and the
  original `W3DModelDraw.cpp` and `Drawable.cpp` via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- An exact-name stock-data viewer test covers a damaged structure's further draw
  module changing model. Relevant unit tests, formatting and Clippy pass headlessly.
