# Next: replay a recorded stock skirmish command stream

Milestone 7a ([PLAN](PLAN.md#milestones)): every faction's
`skirmish::faction_tech_tree_backlogs` list is empty, and every faction and general
plays the USA AI for 48,000 frames without boundaries, as do the mirrors, China
against the GLA and the Hard GLA, Stealth and Tank generals against the Hard USA AI.
The remaining 7a criterion is "a recorded command stream replays to the same state in a
fresh process". `saves_and_replays_continue_the_same_game`
(`crates/rsage-viewer/src/playback.rs`) reads the replay but takes only `tick_limit`
from it and reruns its in-memory synthetic fixture, so a deserialized command stream is
never executed. Rewrite this file when the following task changes.

## Outcome

- One installed test: a stock skirmish (Tournament Desert, a human slot and an AI) with
  player orders spread over time (selection, moves, attacks, production, a special
  power), recorded in the replay format, serialized to JSON, read back and run in a
  fresh world. The world checksums must agree every 500 frames.
- Fix every message or save field the test finds missing, in the owning crate.
- Fix new play-test reports first. Trace the original call sites before changing
  behavior (D32 in [DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7a) and
  [WORKFLOW](WORKFLOW.md#verification).
- [VIEWER](VIEWER.md) (replays and saves) and `crates/rsage-viewer/src/persist.rs`.

## Acceptance

- The replay test runs headlessly with exact names, plus formatting and Clippy.
