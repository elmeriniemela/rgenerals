# Next: network cheer

Milestone 10 is active ([PLAN](PLAN.md#milestones)). Network games have no cheer
command ([VIEWER](VIEWER.md) audio boundaries).

## Outcome

- CommandMap.ini's ALL_CHEER (Ctrl+C) in a multiplayer game plays MiscAudio's
  AllCheerSound and sends `MSG_DO_CHEER` (CommandXlat).
- GameLogicDispatch's `MSG_DO_CHEER` runs `AIGroup::groupCheer`: each member of the
  sender's selection gets MODELCONDITION_SPECIAL_CHEERING for three seconds.

## First reads

- `CommandXlat.cpp` (`MSG_META_ALL_CHEER`), `GameLogicDispatch.cpp` (`MSG_DO_CHEER`),
  `AIGroup::groupCheer`.

## Acceptance

Exact-name test: a LAN player's cheer sets SPECIAL_CHEERING on the selected units on
both peers and clears it three seconds later.
