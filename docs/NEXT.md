# Next: the Angry Mob's shared selection

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals. The
GLA Angry Mob ([ATTACK](ATTACK.md)) still lacks its InGameUI handling: a moused-over
or picked member stands for its nexus (MSG_MOUSEOVER_DRAWABLE_HINT,
`evaluateSoloNexus`), and the nexus's health box sits at its offset. Fix new
play-test reports first, tracing the original call sites (D32 in
[DECISIONS](DECISIONS.md)).

## Outcome

- Pointing at or selecting a mob member hints and selects the mob as the original
  does, and the mob's health box is drawn where the original draws it.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- The Angry Mob section of [ATTACK](ATTACK.md), the viewer's selection code, and the
  original `InGameUI.cpp` (`evaluateSoloNexus`, the mouse-over hint) and
  `Drawable.cpp` health box via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- A viewer unit test covers each behavior. Relevant unit tests, formatting
  and Clippy pass headlessly.
