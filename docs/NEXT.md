# Next task: fog of war and shroud (milestone 6 step 3)

Milestone 6 step 2 is closed: the stock USA Normal opening's reached scripts run,
including command buttons, object upgrades, tech-building detection and special power
readiness ([SCRIPTS](SCRIPTS.md)). [STATUS](STATUS.md) owns capabilities and coverage;
[UAT](UAT.md) owns visual review.

## Outcome

Every player has per-cell shroud state from the original `PartitionManager`: objects
look (`Object::look`/`unlook` with `VisionRange`/`ShroudClearingRange`) as they move,
cells track lookers and shrouders, and `getShroudedStatus` answers per object. The logic
queries that consult shroud in the original (weapon and AI target checks, the script
conditions that ask for visibility) use it. Show it in `scenarios/skirmish-start.json`
and one small combat scenario; preserve the opening's production, waves and recorded
commands.

## Active contract

- Part 1 is done: cell lookers, look/unlook with the undo queue, getShroudedStatus and
  the UNFOGGED auto-targeting qualifier ([PARTITION](PARTITION.md#shroud-and-fog)). Only
  a human player's automatic targeting reads shroud in logic; the AI ignores it.
- Part 2 (next): the remaining consumers: ScriptConditions visibility (NAMED_DISCOVERED,
  TEAM_DISCOVERED, the skirmish visible-unit checks), ChinookAIUpdate, and
  setShroudClearingRange changes.
- Part 3: StealthUpdate/StealthDetectorUpdate (detection, stealth breaking) if the USA
  roster needs it for the milestone exit.
- Source sizing: PartitionManager.cpp shroud sections (~600 lines estimated),
  Object.cpp look/shroud (~400); StealthUpdate.cpp 1,229 and StealthDetectorUpdate.cpp
  469 are a separate part.
- First unresolved question: which of the visibility script conditions the stock
  skirmish scripts reach.
- Keep boundaries explicit: special power execution, sciences, capture orders, team
  target sharing, transport partitioning, bridges and other factions.
- Evidence: source-derived tests and stock-data expectations via `rsage sim run`,
  outside the test suite (D34). Presentation (drawing fog) is the viewer's follow-up.

## First reads

- PartitionManager.cpp `PartitionCell::addLooker` … `getShroudStatusForPlayer`,
  `doShroudReveal`; Object.cpp `look`, `unlook`, `handlePartitionCellMaintenance`.
- Rust: `partition.rs`, `objects.rs` partition registration.

## Acceptance

- Shroud state follows the original look/unlook lifecycle for moving, created and
  destroyed objects; the consumers use it.
- Headless stock expectations and affected crate checks pass; add changed visual
  outcomes to UAT.

## Parked

- Runway jet sorties: [AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight).
