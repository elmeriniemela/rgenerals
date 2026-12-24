# Next: replays as the replay observer

Milestone 10 is active ([PLAN](PLAN.md#milestones)). A replay plays from the recorded
player's seat, while the original watches it as ReplayObserver with the observer bar
([VIEWER](VIEWER.md#saves) replays, [VIEWER](VIEWER.md#stock-interface) boundaries).

## Outcome

- `GameLogic::startNewGame` in GAME_REPLAY: the local player becomes ReplayObserver
  (map revealed permanently, `Radar::forceOn`, `refreshShroudForLocalPlayer`) and the
  control bar its observer bar, so ButtonPlayer looks at any recorded player.
- With UseCameraInReplay, the looked-at player's recorded camera and selection drive
  the view (GameLogicDispatch's MSG_SET_REPLAY_CAMERA and selection paths), if rsage
  records them; otherwise the camera stays free and the boundary is documented.
- The quit menu, score screen and ending windows behave as in the original's replay
  (QuitNoSave.wnd, ObserverQuit.wnd).

## First reads

- `GameLogic.cpp` (GAME_REPLAY start), `GameLogicDispatch.cpp` (replay camera and
  selection), `Recorder.cpp`, `ControlBarObserver.cpp`.
- [VIEWER](VIEWER.md#saves) and the viewer's `observer.rs` and `persist.rs`.

## Acceptance

Exact-name tests: a recorded skirmish replayed with ReplayObserver as the local
player, its observer list naming the recorded players, a revealed map and the game
ending to the score screen.
