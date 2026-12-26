# Next: the milestone 10 depth inventory

Milestone 10 is active ([PLAN](PLAN.md#milestones), D22). Every reach inventory is
empty, so the next measure is depth: stock INI fields that ported modules never read.

## Outcome

- An installed inventory `module_field_backlogs`. It records which module fields
  the object factory and the module ports actually read, then lists each stock-set
  field that nothing reads as `<count> <Module>::<Field>`, most templates first. It
  builds the factory only and runs no simulation, so it stays fast.
- Fields that the original source never reads are on an exempt list, and each exempt
  entry names the source that shows it.
- The top entries are ported as whole subsystems, and the list shrinks with them.
  First candidates, from a rough scan: `CrateCollide` HumanOnly/ExecuteFX,
  `StealthUpdate` FriendlyOpacityMax/BlackMarketCheckDelay, `SpecialAbilityUpdate`
  EffectValue/UniqueSpecialObjectTargets, `EMPUpdate` victim KindOf filters,
  `SlowDeathBehavior` DestructionAltitude and the DamageOCLTypes of `TransitionDamageFX`
  and `BoneFXUpdate`.

## First reads

- `crates/rgenerals-assets/src/data/parse.rs` (`Module`, `Entry`) and the module-field
  reads in `crates/rgenerals-scenario/src/factory.rs`.
- The generated FieldParse tables in `crates/rgenerals-assets/src/data/tables.rs`.
- For each field being ported: the original module's `buildFieldParse` and the code
  that reads the field.

## Acceptance

The exact-name inventory test, plus exact-name stock-data tests for each ported field.
