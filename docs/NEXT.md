# Next task: stock team attack sequences

Milestone 6 step 2's stock-AI chain now builds the USA base, runs its economy, trains
authored teams and guards their perimeter polygons ([GUARD](GUARD.md#trigger-area-guards)).
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns visual review.

## Outcome

Guarding first-wave teams run their generic script hooks: once `_LAUNCH_ATTACK` is set
and the team is inside its outer perimeter, `USA Attack Sequence Center` starts the
sequential `USA Attack Enemy Base Center` script and the team leaves to attack the
enemy base. Show it in a stock skirmish scenario; preserve the opening's production,
economy, guards and recorded human commands.

## Active contract

- Parts 1–4c are done: qualified scripts/players/prototypes, stock base/economy
  production, BUILD_TEAM, team production lifecycle and activation, and TEAM_GUARD_AREA
  over map trigger areas with object area tracking.
- Part 5 (next): Team::updateGenericScripts per active team; conditions with a team
  context (`<This Team>`, TEAM_INSIDE_AREA_PARTIALLY over the tracked `isInside` flags);
  TEAM_EXECUTE_SEQUENTIAL_SCRIPT and the sequential-script queue
  (appendSequentialScript, evaluateAndProgressAllSequentialScripts) with the actions
  the stock attack sequence reaches.
- Source sizing: Team.cpp `updateGenericScripts` (2530), ScriptEngine.cpp sequential
  scripts (7738–8000), ScriptConditions.cpp team area conditions (2738). Read the
  attack sequence's actions before promising them; split if a 1000+ line dependency
  (for example waypoint paths or hunt) appears.
- First unresolved question: which actions `USA Attack Enemy Base Center` uses and
  how the flag `_LAUNCH_ATTACK` gets set in the Normal opening.
- Keep boundaries explicit: TEAM_LOAD_TRANSPORTS, team target sharing
  (`teamAttackCommonTarget`), reinforcement selection and other factions.
- Evidence: source-derived tests and stock-data expectations via `rsage sim run`,
  outside the test suite (D34). No viewer mode or launch flag is needed.

## First reads

- Team.cpp `updateGenericScripts`; ScriptEngine.cpp `appendSequentialScript`,
  `evaluateAndProgressAllSequentialScripts`; ScriptActions.cpp
  `doTeamExecuteSequentialScript`.
- Rust: `objects/scripts.rs`, `objects/teams.rs`, `objects/triggers.rs`, `triggers.rs`.

## Acceptance

- Hooks run only for active teams with their conditions; missing scripts do nothing.
- Sequential steps advance, wait and stop as the source does; interruption, team
  removal and clone/replay stay correct.
- Headless stock expectations and affected crate checks pass; add changed visual
  outcomes and user commands to UAT.

## Parked

- Runway jet sorties: [AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight).
