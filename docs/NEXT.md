# Next: complete the Avenger's portable-turret lifecycle for milestone 6

Milestone 6 ([STATUS](STATUS.md)): USA against the stock USA AI on Tournament Desert.
Every commit rewrites this file for the following task.

## Outcome

The Avenger's laser turret follows its carrier through the whole lifecycle the
original `OverlordContain` gives it: creation in `onObjectCreated`, ownership changes
(capture, defection), carrier EMP and stealth propagating to the rider, and carrier
death or selling. A player cannot observe the turret behaving as an independent unit.

## First reads

- [TRANSPORT](TRANSPORT.md#portable-turrets): what is ported and the listed gaps.
- Original `OverlordContain`, `TransportContain`, `OpenContain::onCapture` and
  `Object::defect`/`setDisabledUntil` propagation to riders.
- `combat::avenger_turret_shoots_down_aircraft` and the [ATTACK](ATTACK.md#point-defense-lasers)
  point-defense tests.

## Acceptance

- Port the listed turret lifecycle gaps that stock USA play reaches; keep the China
  Battle Bunker redirection boundary explicit.
- Cover them with stock-data `play` tests (capture or ownership change and
  disabled carrier at least).
- Keep the whole-skirmish victory, defeat, recovery and capture regressions passing.
- Verify headlessly with [WORKFLOW](WORKFLOW.md). Give the user the viewer command
  for play-testing; agents never launch it.
