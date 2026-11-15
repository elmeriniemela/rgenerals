# Next: fog of war in an active USA skirmish

Milestone 6 ([STATUS](STATUS.md)): USA against the stock USA AI on Tournament Desert.
Every commit rewrites this file for the following task.

## Outcome

Fog follows the player's actual sight during construction, movement, combat,
transport entry and exit, capture and destruction. Visibility governs automatic
target acquisition and the information exposed to the graphical client through the
same authoritative core. Finish the essential USA sight paths before user play-testing.

## First reads

- [PARTITION](PARTITION.md#shroud-and-fog): look/unlook persistence, object visibility,
  CIA Intelligence and explicit unsupported scope.
- [VIEWER](VIEWER.md#playing): visibility consumption and command feedback.
- Stock-data `play` tests for starting fog, CIA Intelligence, transports and capture;
  original `PartitionManager`, `Object::look` and `getShroudedStatus`.

## Acceptance

- Stock-data `play` tests cover gaining and losing sight during active opposition,
  delayed unlook, automatic acquisition, containment and ownership changes.
- Test essential USA vision powers through their command buttons; fix reached gaps
  by following the original source and keep unsupported scope explicit. The Spy
  Drone's `DynamicShroudClearingRangeUpdate` is the one fog module the USA skirmish
  tests reach unported; port it and drop it from their `allowed_boundaries`.
- Keep the whole-skirmish victory, defeat, recovery and capture regressions passing.
- Verify headlessly with [WORKFLOW](WORKFLOW.md). Give the user the viewer command
  for play-testing; agents never launch it.
