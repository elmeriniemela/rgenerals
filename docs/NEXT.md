# Next: the stock skirmish AI's landmarks

Milestone 7a's AI landmarks are next in the D22 order ([DECISIONS](DECISIONS.md)):
every faction's tech-tree backlog is empty, and each playable faction's stock skirmish
AI plays a match against the USA AI in the installed `skirmish` module, but no test
pins when it reaches its landmarks ([PLAN](PLAN.md#milestones)). For each playable
faction on Tournament Desert, pin its stock AI's first structures, first team and first
attack wave in tick windows derived from its skirmish scripts, `AIData.ini` and build
list, not from rsage's runs.

## Outcome

- One installed test per faction checks each landmark against a tick window whose
  bounds come from the original data (script timers and conditions, `AIData.ini`
  build delays and team timings, build-list order) and the original source
  (AIPlayer, AISkirmishPlayer, TeamFactory).
- A landmark outside its window is a port difference, fixed from the original source,
  never a window widened to fit.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md), the `skirmish` installed module and
  [WORKFLOW](WORKFLOW.md#verification).
- `rsage assets scripts` (the skirmish AI scripts), `AIData.ini` and each faction's
  build list; AIPlayer, AISkirmishPlayer and the script engine's team building for
  when the original reaches each landmark.

## Acceptance

- The landmark tests and any new source-derived gameplay tests pass with no allowed
  boundaries; relevant exact tests, formatting and Clippy pass.
