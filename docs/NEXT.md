# Next: the Angry Mob's remaining behavior

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals. The
GLA Angry Mob ([ATTACK](ATTACK.md)) still lacks parts of `MobMemberSlavedUpdate` and
the mob nexus. Its members do not go prone when the nexus is damaged
(`onSlaverDamage`), and new members appear at the nexus instead of budding around
it. Selecting one member does not select the whole mob. Fix new play-test reports
first, tracing the original call sites (D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Mob members react to nexus damage, bud out around the nexus and share its
  selection, as the original does.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- The Angry Mob section of [ATTACK](ATTACK.md), `crates/rsage-sim/src/objects/mob.rs`,
  and the original `MobMemberSlavedUpdate.cpp`, `MobNexusContain.cpp` and
  `SpawnBehavior.cpp` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- A stock-data gameplay test covers each behavior. Relevant unit tests, formatting
  and Clippy pass headlessly.
