# Next: the milestone 10 definition backlog

Milestone 10 is active ([PLAN](PLAN.md#milestones), D22). The installed
`content::module_field_backlogs` inventory is empty: every stock module field is read
or exempt with its source. `content::definition_field_backlogs` lists the other INI
definitions' fields that no port reads, and is the next measure.

## Outcome

- The remaining entries ported: DynamicGameLOD's frame-rate levels and skip masks,
  the field particle cap (MaxFieldParticleCount, with view-box culling), the
  render frame limit (UseFPSLimit, FramesPerSecondLimit) and the network metrics
  (the history lengths, NetworkRunAheadMetricsTime, NetworkKeepAliveDelay against
  network.rs KEEP_ALIVE_MS).
- Each one that proves unreachable goes to `EXEMPT` with its source.

## First reads

- `crates/rgenerals-scenario/tests/installed/content.rs` (`definition_field_backlogs`,
  `EXEMPT`, `HARD_CODED`).
- For each field: the original's FieldParse entry and every read of its member.

## Acceptance

Both exact-name inventory tests, plus exact-name stock-data tests for each ported field.
