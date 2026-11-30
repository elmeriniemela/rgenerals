# Next: the shell map's remaining scripts and sound

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The shell runs `Maps\ShellMapMD\ShellMapMD.map` behind its menus
([VIEWER](VIEWER.md#game-shell)), and its scripts move the camera. The map's scripts
still use a few unported actions: TEAM_PANIC, PLAYER_SET_RANKLEVELLIMIT, the speech,
sound and music volume settings, SOUND_DISABLE_TYPE, the shell options, EVA and the
special power display and border shroud switches. Its UnitCrateCollide and
FireWeaponPower modules and off-map waypoint goals are not ported either, and the
shell map plays no sound. Fix new play-test reports first, tracing the original call
sites (D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- The shell map's remaining script actions and modules run, and its sounds and
  music play behind the menus with the shell's.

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
