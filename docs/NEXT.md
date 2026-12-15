# Next: LAN games in the viewer

Milestone 9's viewer LAN games are next in the D22 order ([DECISIONS](DECISIONS.md)).
7a is closed: the backlogs are empty and every faction's stock AI landmarks are pinned
(`skirmish::*_ai_landmarks`, [SCRIPTS](SCRIPTS.md#reached-boundaries-of-the-stock-usa-ai)).
The lockstep network core already plays one match between rsage peers headlessly, and
`lan::Lan` ports the LAN lobby protocol up to a start that loads identical worlds
([NETWORK](NETWORK.md#lan-lobby)). The viewer, however, has no LAN screens, no
direct-IP connect and no in-game network UI. The main menu's Network button draws but
is disabled.

## Outcome

- The main menu's Network button opens the original LAN flow:
  - LanLobbyMenu.wnd, LanGameOptionsMenu.wnd and LanMapSelectMenu.wnd.
  - The original LANAPI messages: game announce, join, accept, options, start.
  - Messages travel on rsage's own wire format (D32).
  - The host's slot, faction, color, team and map choices reach every peer.
- Starting the game hands the agreed setup to `network::Peer`, and each viewer drives
  its own local player.
- In game, the original handles chat (InGameChat), the disconnect screen and
  CRCMismatch.wnd on a desync.
- Unported parts of the LAN flow are listed as boundaries in [NETWORK](NETWORK.md).

## First reads

- [NETWORK](NETWORK.md), [VIEWER](VIEWER.md#game-shell) and
  [WORKFLOW](WORKFLOW.md#verification).
- In the original source:
  - LANAPI, LANAPIhandlers and LANGameInfo.
  - LanLobbyMenu, LanGameOptionsMenu and LanMapSelectMenu.
  - GameInfo's slot rules.
  - The DisconnectMenu.

## Acceptance

Headless installed tests check:

- The lobby protocol between two peers in one process: announce, join, option
  changes, start.
- That the agreed setup starts identical worlds.

The viewer commands for a two-window LAN match are given to the user, not run.
Relevant exact tests, formatting and Clippy pass.
