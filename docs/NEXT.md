# Next: campaign mission boundaries

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The shell starts Zero Hour campaign missions (milestone 8), and every Campaign.ini map
runs its first two minutes without unported boundaries (`rsage sim run` with `--notes`
on each map as a `map_sides` scenario). Play further into the missions (longer tick
limits) for the next boundaries and port them from the original sources.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- The Zero Hour campaign missions play without reaching unported boundaries.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md), [OBJECTS](OBJECTS.md) and
  [WORKFLOW](WORKFLOW.md#verification).
- The reached modules' original sources via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover each ported module. Relevant exact
  tests, formatting and Clippy pass.
