# Next task: stock team attack movement

Milestone 6 step 2's stock-AI chain now builds the USA base, runs its economy, trains
authored teams, guards their perimeter polygons and launches the first attack wave
through generic hooks and the sequential-script queue
([SCRIPTS](SCRIPTS.md#team-hooks-and-sequential-scripts)). [STATUS](STATUS.md) indexes
capabilities, [PARITY](PARITY.md) owns coverage and [UAT](UAT.md) owns visual review.

## Outcome

The launched wave reaches player 1: the three-Humvee team moves as a vehicle group,
both teams follow the Center1 approach path as a team and then hunt. Show it in
`scenarios/skirmish-start.json`; preserve the opening's production, economy, guards,
launch timing and recorded human commands.

## Active contract

- Parts 1–5 are done: qualified scripts/players/prototypes, stock base/economy
  production, BUILD_TEAM, team production and activation, TEAM_GUARD_AREA, generic
  team hooks, TEAM_INSIDE_AREA_PARTIALLY, the sequential queue and
  SKIRMISH_MOVE_TO_APPROACH_PATH (infantry columns; per-unit vehicle fallback below
  MinVehiclesForGroup).
- Part 6 (next): `AIGroup::friend_moveVehicleToPos` for ground vehicle groups;
  SKIRMISH_FOLLOW_APPROACH_PATH through `groupFollowWaypointPathAsTeam` and
  `AIFollowWaypointPathState(moveAsGroup)` over the map waypoint graph (links,
  bidirectional paths, random next-waypoint choice, group speed and center offset,
  skirmish fudge arrival); TEAM_HUNT through `groupHunt` and `AIHuntState`.
- Source sizing: AIGroup.cpp 1143–1550 (vehicles), 2008 (as-team follow);
  AIStates.cpp 3782–4250 (waypoint follow), 7055–7149 (hunt); TerrainLogic.cpp
  waypoint links (1376); ScriptActions.cpp `doTeamFollowSkirmishApproachPath` (1680)
  with `Player::checkBridges`. Split if a 1000+ line dependency appears.
- First unresolved question: how the waypoint state's mood check turns a team follow
  into an attack follow for the alert/aggressive wave teams.
- Keep boundaries explicit: transport partitioning, team target sharing, bridges,
  reinforcement selection and other factions.
- Evidence: source-derived tests and stock-data expectations via `rsage sim run`,
  outside the test suite (D34). No viewer mode or launch flag is needed.

## First reads

- AIGroup.cpp `friend_moveVehicleToPos`; AIStates.cpp `AIFollowWaypointPathState`,
  `AIHuntState`; TerrainLogic.cpp `addWaypointLink`.
- Rust: `objects/group.rs`, `objects/team_scripts.rs`, `objects/triggers.rs`.

## Acceptance

- Vehicle groups at or above MinVehiclesForGroup take the source formation paths.
- Teams follow linked waypoints to the path end and then hunt, with the source's
  arrival, random link and interruption rules; clone/replay stay correct.
- Headless stock expectations and affected crate checks pass; add changed visual
  outcomes and user commands to UAT.

## Parked

- Runway jet sorties: [AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight).
