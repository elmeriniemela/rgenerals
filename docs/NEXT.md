# Next: LAN direct connect

Milestone 9's viewer LAN games are next in the D22 order ([DECISIONS](DECISIONS.md)).
The LAN lobby, game options, map list, lockstep games, in-game chat and the disconnect
screen already run in the viewer ([NETWORK](NETWORK.md#lan-lobby),
[VIEWER](VIEWER.md#game-shell)). What is missing is joining a game by address and the
lobby's game info.

## Outcome

- NetworkDirectConnect.wnd from the LAN lobby's Direct Connect button: the player
  name, the remote address with its history, Host (`RequestGameCreate` with
  `isDirectConnect`) and Join (`RequestGameJoinDirectConnect`'s MSG_REQUEST_GAME_INFO
  to that address, then the join).
- The LAN lobby's StaticTextGameInfo for the selected game.
- The boundaries left are listed in [NETWORK](NETWORK.md).

## First reads

- [NETWORK](NETWORK.md), [VIEWER](VIEWER.md#game-shell) and
  [WORKFLOW](WORKFLOW.md#verification).
- In the original source: NetworkDirectConnect.cpp, LANAPI's
  `RequestGameJoinDirectConnect` and MSG_REQUEST_GAME_INFO handling, LanLobbyMenu's
  game info.

## Acceptance

A `lan::tests` unit test joins a direct-connect game by address without the lobby
broadcast, and the viewer's LAN shell test opens the window and joins. The viewer
commands for a two-window LAN match are given to the user, not run. Relevant exact
tests, formatting and Clippy pass.
