# Next: the shell map's sound

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The shell runs `Maps\ShellMapMD\ShellMapMD.map` behind its menus
([VIEWER](VIEWER.md#game-shell)) with no boundary notes from its scripts or modules,
but the shell map plays no sound: its game is given a headless audio device. The
original plays the map's sounds and its scripts' music and speech through the one
AudioManager behind the shell windows. Fix new play-test reports first, tracing the original call
sites (D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- The shell map's sounds, music and speech play behind the menus through the shell's
  audio, with its listener at the shell map camera.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- `crates/rsage-scenario/src/players.rs` (the skirmish player setup),
  `map_objects::spawn`, the script action table in
  `crates/rsage-scenario/src/scripts.rs`, and the original `GameLogic::startNewGame`,
  `Shell::showShellMap` and `ScriptActions.cpp` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Stock-data tests cover the map's player setup and each ported action. Relevant unit
  tests, formatting and Clippy pass headlessly.
