# Next: the milestone 10 definition backlog

Milestone 10 is active ([PLAN](PLAN.md#milestones), D22). The installed
`content::module_field_backlogs` inventory is empty: every stock module field is read
or exempt with its source. `content::definition_field_backlogs` lists the other INI
definitions' fields that no port reads, and is the next measure.

## Outcome

- The remaining gameplay entries ported: WaterSet's sky and water textures and
  scrolling, DynamicGameLOD's frame-rate levels and skip masks, the shroud and fog
  levels (ShroudColor, ShroudAlpha, FogAlpha, ClearAlpha; the client's FOG_* values
  differ from stock), ForceModelsToFollowTimeOfDay/Weather and Terrain BlendEdges.
- The rest exempt with the source that shows they change nothing (audio device
  settings, network history lengths, renderer toggles), or listed in `HARD_CODED`
  when the port keeps the stock value as a constant.

## First reads

- `crates/rgenerals-scenario/tests/installed/content.rs` (`definition_field_backlogs`,
  `EXEMPT`, `HARD_CODED`).
- For each field: the original's FieldParse entry and every read of its member.

## Acceptance

Both exact-name inventory tests, plus exact-name stock-data tests for each ported field.
