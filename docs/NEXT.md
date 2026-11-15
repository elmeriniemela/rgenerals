# Next: complete fog lifecycle acceptance for milestone 6

Milestone 6 ([STATUS](STATUS.md)): USA against the stock USA AI on Tournament Desert.
Every commit rewrites this file for the following task.

## Outcome

Complete the stock-data fog lifecycle acceptance matrix: construction, movement,
combat, transport entry and exit, capture and destruction. Visibility must govern
automatic target acquisition and the information exposed to the graphical client
through the same authoritative core. Address reached lifecycle gaps before the
portable-turret lifecycle task in [TRANSPORT](TRANSPORT.md#portable-turrets).

## First reads

- [PARTITION](PARTITION.md#shroud-and-fog): look/unlook persistence, object visibility,
  CIA Intelligence and explicit unsupported scope.
- [VIEWER](VIEWER.md#playing): visibility consumption and command feedback.
- Stock-data `play` tests for starting fog, CIA Intelligence, transports and capture;
  original `PartitionManager`, `Object::look` and `getShroudedStatus`.

## Acceptance

- Identify missing lifecycle cases in the existing stock-data `play` tests, then
  cover gaining and losing sight during construction,
  movement, combat and destruction, including delayed unlook and automatic
  acquisition during active opposition.
- Exercise transport entry/exit and capture through command buttons, checking both
  former and new owners' sight. Follow the original lifecycle callbacks for any
  reached gaps and keep unsupported scope explicit.
- Preserve the command-button sight checks for Satellite, Spy Drone and CIA
  Intelligence, including dynamic range timing.
- Keep the whole-skirmish victory, defeat, recovery and capture regressions passing.
- Verify headlessly with [WORKFLOW](WORKFLOW.md). Give the user the viewer command
  for play-testing; agents never launch it.
