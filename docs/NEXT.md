# Next: control rods through the condition state machine

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals. The
last further W3DModelDraw modules on a specialized path are the power plant's
control rods ([VIEWER](VIEWER.md#playing)). They draw bind-posed, with
PowerPlantUpdate's extension clip, and ignore their own condition states, so
damaged or rubbled plants keep pristine rods. Fix new play-test reports first,
tracing the original call sites (D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- The rods module runs the shared auxiliary condition track, the same path as
  other further modules ([MODELS](MODELS.md#condition-models)). PowerPlantUpdate
  supplies POWER_PLANT_UPGRADING and POWER_PLANT_UPGRADED with RodsExtendTime,
  and the damage, rubble and night states pick their own models.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- [VIEWER](VIEWER.md#playing), [MODELS](MODELS.md#condition-models) and the
  original `PowerPlantUpdate.cpp` and `W3DModelDraw.cpp` via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- `control_rods_extend_after_the_upgrade` passes on the shared path, and a
  damaged plant's rods change model. Relevant unit tests, formatting and Clippy
  pass headlessly.
