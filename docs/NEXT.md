# Next: milestone 7a, the full skirmish roster's gameplay

Milestone 6 is closed; start milestone 7a ([PLAN](PLAN.md#milestones)). Rewrite this
file when the following task changes.

## Outcome

Meet 7a's entry criterion first: combat definitions (weapon sets, turrets, bodies)
come from the original modules, with no template-name special cases, and load
failures are reported as boundaries. Then port China and GLA, and their generals,
with complete tech trees, upgrades, powers and stock AI on Tournament Desert, one
faction at a time. Fix new USA play-test reports first. Trace the original call sites
before changing behavior (D32 in [DECISIONS](DECISIONS.md)).

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json
```

Agents keep verification headless; only the user opens the viewer.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7a) and
  [WORKFLOW](WORKFLOW.md#verification).
- The owning feature doc of each subsystem; classes via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Port source-derived behavior into the live skirmish path with focused synthetic
  tests and individual stock-data gameplay tests for each faction's tech tree.
- Verify headlessly with exact tests, formatting and Clippy. Use the documented
  windowless frame-cost benchmarks for changed GPU paths.
- Record each faction's limits in its owning feature docs; leave the 7b and 7c gaps
  named in [PLAN](PLAN.md#milestones) until those milestones.
