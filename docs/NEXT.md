# Next: user maps in the skirmish lobby

Milestone 10 is active ([PLAN](PLAN.md#milestones)). Every official map plays through
(`skirmish::map_match_backlogs`); the shell still lists only the install's MapCache.ini
maps ([VIEWER](VIEWER.md#game-shell): "Not ported: … user maps").

## Outcome

- A user map directory (`artifacts/Maps/<name>/<name>.map`, with its TGA preview)
  joins the VFS for map loading.
- `MapCache::updateCache` builds the user maps' metadata from the map files (display
  name, extent, start positions, tech and supply positions, player count), as
  `MapCache::loadUserMaps` and `addMap` do.
- SkirmishMapSelectMenu's RadioButtonSystemMaps / RadioButtonUserMaps switch the list
  (`populateMapListbox` with official or unofficial maps), and a user map starts a
  skirmish.

## First reads

- `MapUtil.cpp` (`MapCache`, `populateMapListbox`) and `SkirmishMapSelectMenu.cpp`.
- [VIEWER](VIEWER.md#game-shell) and the shell's map cache code in `rsage-viewer`.

## Acceptance

Exact-name tests: the cache entry a map file yields, and the map list switching to a
user map that then loads as a skirmish scenario.
