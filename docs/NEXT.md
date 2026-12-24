# Next: user maps in LAN games, with map transfer

Milestone 10 is active ([PLAN](PLAN.md#milestones)). The skirmish lobby lists user
maps ([VIEWER](VIEWER.md#game-shell)); the LAN lobby still lists only system maps and
a guest without the host's map cannot join the game
([NETWORK](NETWORK.md): "map transfer" not ported).

## Outcome

- LanMapSelectMenu's RadioButtonSystemMaps / RadioButtonUserMaps switch the list as
  `LanMapSelectMenuInit` and its input handler do, and the host's game carries the
  user map.
- A guest without the map is marked as such in the lobby (`GameSlot::setMapAvailability`)
  and, when the game starts, the host sends it the map folder's files as
  `FileTransfer.cpp`'s `doFileTransfer` does over the ConnectionManager (file,
  announce, progress and the transfer screen), after which both peers load the map.

## First reads

- `LanMapSelectMenu.cpp`, `LanGameOptionsMenu.cpp` (map availability), `FileTransfer.cpp`,
  `ConnectionManager.cpp` (`sendFile`, `processFile*`) and LoadScreen's transfer screen.
- [NETWORK](NETWORK.md) and the shell's LAN code (`shell_lan.rs`).

## Acceptance

Exact-name tests: the LAN list switching to a user map, and a headless two-peer game
where the guest lacks the host's user map, receives it and both load the same map.
