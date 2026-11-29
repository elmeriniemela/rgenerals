# Next: start every stock skirmish map, then collapse and topple its buildings

Milestone 7b ([PLAN](PLAN.md#milestones)) is measured by `skirmish::map_backlogs`
([TERRAIN](TERRAIN.md#remaining-scope)): 64 official multiplayer maps, about half with
an empty list. Six maps do not start: Fallen Empire and Iron Dragon (fortress wall
arch pieces), Final Crusade and Sand Serpent (logical terrain dimensions), Silent River
and Tournament Plains (a model without exactly one HLOD), and Mountain Guns (map side
allies and enemies). The most-reached modules are the civilian buildings'
`StructureCollapseUpdate` and `StructureToppleUpdate`, then `OCLUpdate`'s unported
part, `FloatUpdate`, `RailroadBehavior` and `BridgeBehavior`. Milestone 7a still
waits on the user's per-faction play-test sign-off. Rewrite this file when the
following task changes.

## Outcome

- Each of the six maps starts. Port what the original does for each reason, and do not
  skip the object or the data.
- Port `StructureCollapseUpdate` and `StructureToppleUpdate` (their phases, OCLs, FX
  timing and the damage the toppling structure deals), with stock play tests.
- Update the `map_backlogs` table as the lists shrink.
- Fix new play-test reports first. Trace the original call sites before changing
  behavior (D32 in [DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7b) and
  [WORKFLOW](WORKFLOW.md#verification).
- [TERRAIN](TERRAIN.md), [OBJECTS](OBJECTS.md) and the original modules via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- `skirmish::map_backlogs` and the new play tests run headlessly with exact names,
  plus formatting and Clippy.
