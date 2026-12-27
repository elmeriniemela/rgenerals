# Dozer construction

`MSG_DOZER_CONSTRUCT` makes a dozer or Worker pay for a structure, drive to it through
the pathfinder and build it (`DozerAIUpdate`, `calcTimeToBuild`, energy supply ratio);
resume and cancel give interrupted work, full refunds and reuse of the footprint.
Placement follows `BuildAssistant`: command sets, prerequisites, maximum counts,
terrain, cylinder footprints and the supply-center border rule. A structure with
BuildVariations is built as one of them (`ThingFactory::newObject`), so a mod's
bodiless build entry works. A finished structure
runs its create, upgrade and `onStructureConstructionComplete` callbacks (power, script
notification, [score](OBJECTS.md#score)). Evidence: source-derived ports with stock-data
`base::` tests (local).

## Presentation and evidence

The game client shows the construction model conditions from the site lifecycle;
incomplete structures keep pristine damage art until completion.

## Selling structures

`MSG_SELL` (Delete in play): `BuildAssistant::sellObject` refunds the queue, the
scaffold stands 1.5 s and sinks, and at -50% the owner gets SellPercentage (50%) and
the structure goes without a death explosion. Selling kills parked jets.

## Dozer repair

`MSG_DO_REPAIR` and bored dozers (BoredRange, doubled for computer players) heal a
damaged friendly structure as its sole healer. Bridges are never repaired, so
BridgeScaffoldBehavior stays an unreachable stub.

## Clearing the footprint

`clearRemovableForConstruction` removes shrubbery and dead objects, and
`moveObjectsForConstruction` orders non-enemy units off the footprint;
`isLocationClearOfObjects` rejects immobile, disabled and enemy objects.

## GLA rebuild holes

`RebuildHoleExposeDie` leaves a hole that regenerates and, after WorkerRespawnDelay,
sends an unselectable Worker to rebuild the structure for free; the masked hole cannot
be attacked.

## Not ported

- Non-neutral handicap and faction build-time modifiers (no stock faction or map
  sets one).
- DOZER_TASK_FORTIFY (nothing issues it).
