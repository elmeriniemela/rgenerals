# Next: animate OCL debris and suspend weapon FX

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals. Two
stock presentation gaps remain from [VIEWER](VIEWER.md#particles):
- `W3DDebrisDraw`'s OCL AnimationSet clips and FXFinal: riders thrown off GLA bikes
  and Technicals, and terrorists, which the viewer draws static. The logic already
  draws the random anim-set index.
- `SuspendFXDelay` on the stock toxin weapons (`Weapon::m_suspendFXFrame`).

Fix new play-test reports first, tracing the original call sites (D32 in
[DECISIONS](DECISIONS.md)).

## Outcome

- An animated debris object keeps its chosen anim set. The viewer plays it as
  W3DDebrisDraw does: INITIAL once, FLYING looping, and FINAL (or STOP) after it
  lands, which plays FXFinal.
- Weapons skip their fire FX until SuspendFXDelay has passed since the last reload.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- [VIEWER](VIEWER.md#particles), [MODELS](MODELS.md) and the original
  `W3DDebrisDraw.cpp`, `ObjectCreationList.cpp` and `Weapon.cpp` via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Exact-name tests cover a thrown bike rider's clips and the toxin weapon's
  suspended FX. Relevant unit tests, formatting and Clippy pass headlessly.
