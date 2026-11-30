# Next: the shell map behind the menus

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The shell draws its menus over a black BlankWindow ([VIEWER](VIEWER.md#game-shell)).
The original (`Shell::showShellMap(TRUE)`, GlobalData `ShellMapName`) runs
`Maps\ShellMapMD\ShellMapMD.map` as a GAME_SHELL game behind them, with its own
sides, teams and scripts. The scenario loader refuses that map: its sides have
allies and enemies but no skirmish players. Its scripts use about 30 unported
actions: camera moves and look-toward, team and unit waypoint following,
reinforcement teams, held units, the volume settings and the shell options. Fix new
play-test reports first, tracing the original call sites (D32 in
[DECISIONS](DECISIONS.md)).

## Outcome

- A non-skirmish map loads with its SidesList players, their relationships, teams
  and script lists, as `GameLogic::startNewGame` sets them up outside a skirmish.
- The shell map's script actions run, and the shell shows the map behind the menus,
  its camera driven by the scripts.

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
