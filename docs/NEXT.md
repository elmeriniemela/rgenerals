# Next: close the USA skirmish parity gaps

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Rewrite this file when
the following task changes.

## Outcome

The user's play-test found the skirmish close to the original. Port every remaining
row of [PARITY](PARITY.md), biggest player-noticeable gap first, and fix the user's
play-test reports before the table: building placement in fog, veterancy of
garrisoned units, transport pips under the health bar, and the Leaflet Drop and Fuel
Air Bomb powers having no effect. Trace the original call sites before changing
behavior (D32 in [DECISIONS](DECISIONS.md)).

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json
```

Agents keep verification headless; only the user opens the viewer.

## First reads

- [STATUS](STATUS.md), [PARITY](PARITY.md) and [WORKFLOW](WORKFLOW.md#verification).
- The owning feature doc of each gap; classes via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Port source-derived fixes into the live skirmish path with focused synthetic
  tests and individual stock-data integration checks for the changed behavior.
- Verify headlessly with exact tests, formatting and Clippy. Use the documented
  windowless frame-cost benchmarks for changed GPU paths.
- Remove each closed PARITY row and update its owning feature doc. Defer other
  factions and milestone 7 until the user redirects the work.
