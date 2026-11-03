# Next task: stock team polygon guards

Milestone 6 step 2's stock-AI chain now builds the USA base, runs its economy and
trains/activates authored teams ([SCRIPTS](SCRIPTS.md#authored-team-production-lifecycle)).
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns visual review.

## Outcome

The first Normal Ranger and Humvee teams leave their factory exits and guard the
stock map's inner/outer perimeter polygons through TEAM_GUARD_AREA and the original
AIGuardMachine. Show the behavior in `scenarios/skirmish-start.json`; preserve its
production, economy and human recorded commands.

## Active contract

- Parts 1–4b are done: qualified scripts/players/prototypes, stock base/economy
  production, BUILD_TEAM, private production-condition copies, priority selection,
  required/optional work orders, recruitment, timeout/disband and Team activation.
  The free Chinook waits for the actual site's construction completion.
- Part 4c (next): map trigger-area catalog in the host; skirmish inner/outer area
  qualification; ScriptActions::doTeamGuardArea → AIGroup::groupGuardArea →
  AIUpdate::privateGuardArea → AIGuardMachine's area branches.
- Reuse the point-guard graph and polygon predicates; do not substitute a center
  point for the polygon's target tests or random guard-position selection.
- Source sizing: AIGuard.cpp 904 lines (point subset already ported), AIGroup.cpp
  3,318 and AIUpdate.cpp 5,304 (read only guard dispatch), plus PolygonTrigger's
  geometry helpers. Rough increment: host catalog/qualification ~150 lines,
  core area branches ~300, dispatch ~100, acceptance scenarios/tests ~100.
- First unresolved question: which named inner/outer perimeter polygons Tournament
  Desert carries and how the area branches choose return/guard positions.
- Keep boundaries explicit: transport partitioning, sequential/generic team attack
  scripts, reinforcement selection and wider team callbacks remain separate work.
  Movement-unsupported products remain named boundaries in the team specs.
- Evidence: source-derived tests and stock-data expectations via `rsage sim run`,
  outside the test suite (D34). No viewer mode or launch flag is needed.

## First reads

- ScriptEngine.cpp `getQualifiedTriggerAreaByName` (5912), ScriptActions.cpp
  `doTeamGuardArea` (1970), AIGroup.cpp `groupGuardArea` (2542).
- AIUpdate.cpp `privateGuardArea`, AIGuard.cpp `m_areaToGuard` branches,
  PolygonTrigger.cpp point/edge/random-position helpers.
- [GUARD](GUARD.md) owns the point subset. Rust: `ai/guard.rs`, `objects/teams.rs`,
  `objects/scripts.rs`; host trigger reader: `rsage-assets` map data.

## Acceptance

- Inner/outer named polygons qualify by player start; missing names do nothing.
- Guard return positions and inside/outside target tests follow source semantics;
  interruption, competing orders, removed targets and clone/replay stay correct.
- Headless opening expectations and affected crate checks pass; add changed visual
  outcomes and user commands to UAT.

## Parked

- Runway jet sorties: [AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight).
