# Next: the milestone 10 definition backlog

Milestone 10 is active ([PLAN](PLAN.md#milestones), D22). The installed
`content::module_field_backlogs` inventory is empty: every stock module field is read
or exempt with its source. `content::definition_field_backlogs` lists the other INI
definitions' fields that no port reads, and is the next measure.

## Outcome

- Its gameplay entries ported, or exempt with the source that shows they change
  nothing: ThingTemplate `BuildCompletion` (calcTimeToBuild), OCL `FadeTime` and the
  DeliverPayload `VisibleDropBoneBaseName`/`VisibleSubObjectBaseName` bombs,
  `ParticleSystem::IsOneShot`, `AudioEvent::MinVolume`, `AIData::ForceSkirmishAI`, the
  unit voice and sound fields (`UnitSpecificSounds`, `VoiceTaskUnable`,
  `SoundStealthOn`), then the client settings (GameData, Mouse, ControlBarScheme).
- Each zero-read field found on the way goes to `EXEMPT` with its source file.

## First reads

- `crates/rgenerals-scenario/tests/installed/content.rs` (`definition_field_backlogs`,
  `EXEMPT`).
- For each field: the original's FieldParse entry and every read of its member.

## Acceptance

Both exact-name inventory tests, plus exact-name stock-data tests for each ported field.
