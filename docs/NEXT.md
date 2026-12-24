# Next: chat filter, mutes and slash commands

Milestone 10 is active ([PLAN](PLAN.md#milestones)). LAN chat works, but it has no
language filter, mutes or slash commands, and beacon captions are not filtered
([NETWORK](NETWORK.md#boundaries)).

## Outcome

- `LanguageFilter` loads `langdata.dat` and, while the options' language filter is
  on, `filterLine` stars out its words (with `unHaxor`) in in-game chat, LAN lobby
  chat (LANAPICallbacks), beacon captions (`Drawable::drawCaption`, ControlBarCallback)
  and every other original caller.
- Diplomacy's ButtonMute/ButtonUnMute per connected human slot toggle
  `GameSlot::setMuted`; a muted player's chat stays unseen (`ConnectionManager`'s
  `canSeeChat`), and InGameChat leaves muted slots out of its recipients.
- `handleInGameSlashCommands` handles the original's in-game commands.

## First reads

- `LanguageFilter.cpp`, `InGameChat.cpp`, `Diplomacy.cpp` (mute buttons),
  `ConnectionManager.cpp` (`processChat`), `LANAPICallbacks.cpp` chat.
- [NETWORK](NETWORK.md) "Chat" and the viewer's `netui.rs`.

## Acceptance

Exact-name tests: a stock filtered word starred in a LAN chat line and a caption, a
muted player's line unseen, and a slash command handled.
