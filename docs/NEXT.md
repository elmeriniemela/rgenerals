# Next task: skirmish AI authored team production

Milestone 6 step 1 is done: skirmish starts use PlayerTemplates and factory-built
modules. Step 2's stock-AI chain now builds the USA base and runs its economy
([SCRIPTS](SCRIPTS.md#economy-production-lifecycle)). [STATUS](STATUS.md) indexes
capabilities, [PARITY](PARITY.md) owns coverage and [UAT](UAT.md) owns visual review.

## Outcome

The USA AI trains its first script-authored teams through TeamPrototype production
conditions and the original required/optional work orders, gathers and activates
them, shown in `scenarios/skirmish-start.json`. Unsupported team behavior stays
explicit; economy production must keep working.

## Active contract

- Parts 1–3 are done: script decoding, player/team qualification, ScriptEngine subset
  and stock base building ([SCRIPTS](SCRIPTS.md)).
- Part 4a is done: default-team economy work orders, factory recovery, unit callbacks,
  supply assignment and free one-shot Chinook. Opening and dozer-loss recovery
  scenarios cover the connected outcome ([SCRIPTS](SCRIPTS.md#economy-production-lifecycle)).
- Part 4b (next): decode TeamTemplateInfo production fields from `.scb` team dicts;
  qualify referenced scripts/templates; BUILD_TEAM, production-condition selection,
  inactive team instances, required/optional orders and ready-team activation.
- Dependencies: existing economy queue and production exits, instance-aware object
  team membership, script evaluation with `<This Team>`, team OnCreate actions.
  Recruitment, reinforcements and combat behavior need source audits before claiming
  them; do not replace unavailable behavior with a custom opponent controller.
- Source sizing: AIPlayer.cpp 3,855 lines, Team.cpp 2,755 and Team.h 760, plus the
  `doBuildTeam` handler. Rough substeps: dict/qualification ~200 lines, instances and
  multi-order queue ~400, selection/conditions ~300, activation/actions ~300. Audit
  the reachable action dependencies before promising the entire team behavior path.
- First unresolved question: which production fields and production/OnCreate
  scripts the USA opening teams actually use, and whether BUILD_TEAM or automatic
  selection requests each team.
- Preserve detached one-shot spawn limits: no slave armies, recurring spawns,
  budding or orphan reclamation. Other SpawnBehavior modes remain explicit stubs.
- Evidence: stock-data scenario expectations via `rsage sim run`, outside tests (D34).

## First reads

- `Team.cpp` `TeamTemplateInfo` (617), `evaluateProductionCondition` (1128), team
  creation/update; `Team.h` `setActive` (312).
- `AIPlayer.cpp` `selectTeamToBuild` (1654), `buildSpecificAITeam` (2413), `queueUnits`
  (2654), `checkReadyTeams` (2753), `checkQueuedTeams` (2834); `ScriptActions.cpp`
  `doBuildTeam` (2308). Existing Rust queue: `objects/skirmish_ai/economy.rs`.

## Acceptance

- Stock team composition, build limits/conditions, priority, money and factory loss;
  minimum/optional counts, timeout/disband, interruption, activation and removal.
- Synthetic queue/instance/clone checks and stock-data scenario expectations pass;
  add changed visual outcomes and user commands to UAT.

## Parked

- Runway jet sorties (attack passes, return, landing, reload, dead-airfield states):
  [AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight).
