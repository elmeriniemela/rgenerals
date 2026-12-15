# Next: in-game network UI

Milestone 9's viewer LAN games are next in the D22 order ([DECISIONS](DECISIONS.md)).
The LAN lobby, game options, map list and lockstep games already run in the viewer
([NETWORK](NETWORK.md#lan-lobby), [VIEWER](VIEWER.md#game-shell)). What is missing is
the original's network UI once the game runs.

## Outcome

- InGameChat: Enter opens the chat line. Messages go to all players, allies or
  observers as NETCOMMANDTYPE_CHAT through `network::Peer`, and show in the in-game
  message area in the sender's color.
- DisconnectMenu.wnd: a peer that stops sending shows the disconnect screen with each
  player's countdown; votes and timeouts drop it (`DisconnectManager`).
- CRCMismatch.wnd over the game on a desync (`Network::setSawCRCMismatch`).
- NetworkDirectConnect.wnd from the LAN lobby (RequestGameJoinDirectConnect).
- The quit menu's Restart reads GUI:Surrender in a network game.
- The boundaries left are listed in [NETWORK](NETWORK.md).

## First reads

- [NETWORK](NETWORK.md), [VIEWER](VIEWER.md#game-shell) and
  [WORKFLOW](WORKFLOW.md#verification).
- In the original source: InGameChat, DisconnectManager and DisconnectMenu,
  `Network::setSawCRCMismatch`, NetworkDirectConnect.

## Acceptance

Headless installed tests check the chat and disconnect commands between two peers in
one process. The viewer commands for a two-window LAN match are given to the user,
not run. Relevant exact tests, formatting and Clippy pass.
