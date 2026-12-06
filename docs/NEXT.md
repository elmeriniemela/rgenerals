# Next: campaign mission boundaries

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The shell starts Zero Hour campaign missions (milestone 8), but the missions reach
unported boundaries within their first 30 seconds (`rsage sim run` with `--notes` on
each Campaign.ini map as a `map_sides` scenario): whole-player AutoHealBehavior,
team sighted/unit-destroyed script hooks, CheckpointUpdate, BaikonurLaunchPower,
FlightDeckBehavior, the RailedTransport modules, several special power and command
button kinds, reinforcement transports, the toppled-tree pathfind removal and the
training map's FactionAmericaSpecialForces. Port them from the original modules,
most-reached first, then play further into the missions for the next ones.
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
