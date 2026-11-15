# Next: USA skirmish parity with the original game

Stay on the USA skirmish in milestone 6 ([PLAN](PLAN.md#milestones)); milestone 7
is deferred. Every commit rewrites this file for the following task.

## Outcome

Make USA versus the stock USA AI on Tournament Desert indistinguishable to a human
player from the original Zero Hour game: rules, timings, movement, combat, economy,
construction, production, upgrades, powers, AI decisions, fog, victory, controls,
visuals, effects, animation and audio. Follow D32 in [DECISIONS](DECISIONS.md):
source-faithful player-visible behavior, without executable-level matching.

## First reads

- [STATUS](STATUS.md), milestone 6 in [PLAN](PLAN.md#milestones), and the current
  boundaries in the owning feature docs, especially [VIEWER](VIEWER.md),
  [MODELS](MODELS.md), [TERRAIN](TERRAIN.md) and [SCRIPTS](SCRIPTS.md).
- `skirmish::usa_tech_tree_unported_modules` and the USA stock-data gameplay tests;
  an empty reachable-module inventory alone does not establish gameplay parity.
- The original source named by [SOURCE_INDEX](SOURCE_INDEX.md) for the next
  player-visible discrepancy; port its rules and update order before redesigning.

## Acceptance

- Pick a concrete USA skirmish discrepancy from the feature boundaries or user
  play-testing, trace its original behavior, and resolve it in the active path.
- Cover gameplay changes with focused stock-data `play` tests and tick-anchored
  expectations; label evidence as synthetic, source-derived or local integration.
- Verify headlessly with [WORKFLOW](WORKFLOW.md); give the user the existing USA
  viewer command for play-testing. Agents never launch it.
- Keep subsequent tasks within USA skirmish parity. Defer China, GLA, generals,
  additional map coverage and milestone 7 until the user redirects the work.
