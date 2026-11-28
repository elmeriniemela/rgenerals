# Next: the China AI play-test reports

Milestone 7a ([PLAN](PLAN.md#milestones)): combat definitions and the shared bonus,
minefield and stealth-grant layer come from the original modules. Every faction's
`skirmish::faction_tech_tree_backlogs` list is empty, and every faction and general
plays a stock AI game against the USA AI without boundaries
(`skirmish::<faction>_plays_the_usa_ai`). Next is a China AI against China AI
match. Rewrite this file when the following task changes.

## Outcome

- Add `skirmish::china_ai_fights_the_china_ai` (48,000 frames, as the USA and GLA
  matches), and port each boundary it reaches until its `allowed_boundaries` is empty.
- Pin the match outcome from the current run.
- Fix new play-test reports first. Trace the original call sites before changing
  behavior (D32 in [DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7a) and
  [WORKFLOW](WORKFLOW.md#verification).
- [ATTACK](ATTACK.md#special-abilities), [OBJECTS](OBJECTS.md) and the
  original modules via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic tests where the rules are arithmetic, plus a stock `play`
  test for each ported unit.
- Verify headlessly with exact tests, formatting and Clippy.
