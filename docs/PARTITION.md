# Positions, partition cells, shroud and fog

The world ports PartitionManager: GameData `PartitionCellSize`, template geometry
(SPHERE radius 1 by default), the small, circle and rotated-box footprints, deferred
dirty-list cell updates after sleepy updates, prepended per-cell lists, contact pairs
in first-encounter order and the FASTER_GCO closest-object search used by idle
acquisition. Evidence: synthetic lifecycle tests, source-derived ports and the
stock-data `fog::` tests (local).

## Shroud and fog

Each player has shroud levels on the partition cells. `Object::look` reveals the
ShroudClearingRange circle for the controller and allies and the
ShroudRevealToAllRange circle for others (skipped while stealthed and undetected);
`unlook` lasts UnlookPersistDuration. Cell changes, death, containers (a transport's
riders do not look, a garrison's do), dozer completion and status edges relook. A stock
skirmish starts fogged (`UseShroud = No`). The UNFOGGED qualifier limits a human
player's automatic targeting. Special-power view objects, CIA Intelligence and
SpyVisionUpdate (including the Internet Center's satellite hacks),
DynamicShroudClearingRangeUpdate (Spy Satellite, Spy Drone) with its grid decals, and
`onDisabledEdge` (disabled power plants and spy vision) are ported. Ghost objects and
fogged drawing belong to the [game client](GAME.md#playing).

## Not ported

- Object shrouders (`ActiveShroudUpgrade`); no stock object has a shroud range.
- Iterator and priority sorting for closest-object searches.
