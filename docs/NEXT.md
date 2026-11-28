# Next: the China AI

Milestone 7a ([PLAN](PLAN.md#milestones)): combat definitions and the shared bonus,
minefield and stealth-grant layer come from the original modules. The four China
factions (China and the Tank, Infantry and Nuke generals) have empty
`skirmish::faction_tech_tree_backlogs` lists; their AI comes next. Rewrite this file
when the following task changes.

## Outcome

- The China AI's script deltas run. A China AI-against-AI game, like
  `usa_ai_fights_the_usa_ai`, reaches no unlisted boundary.
- Fix new USA play-test reports first. Trace the original call sites before changing
  behavior (D32 in [DECISIONS](DECISIONS.md)).

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7a) and
  [WORKFLOW](WORKFLOW.md#verification).
- [SCRIPTS](SCRIPTS.md), [AIRCRAFT](AIRCRAFT.md#payload-delivery) (powers) and the
  original modules via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic tests where the rules are arithmetic, plus the China
  AI-against-AI run.
- Verify headlessly with exact tests, formatting and Clippy.
