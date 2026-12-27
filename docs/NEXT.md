# Next: gaps found in play

Milestone 10 is active ([PLAN](PLAN.md#milestones), D22). The installed depth
inventories (`content::module_field_backlogs`, `content::definition_field_backlogs`)
are empty for stock data and with ShockWave (`content::shockwave_field_backlogs`).
Hard-AI matches of every stock general and map, every ShockWave faction and every
campaign and Challenge mission reach no unported boundary in headless runs. The
feature docs' remaining "Not ported" entries are boundaries stock play never reaches
or draw cost only.

## Outcome

- Differences the player sees in the game client (stock or ShockWave) that headless
  runs cannot show: drawing, interface, audio and input, each ported from the
  original class that owns it.
- A mod-only difference gets a ShockWave test, as `skirmish::shockwave_match_backlogs`
  does for its AI.

## First reads

- The latest `artifacts/sessions/*/game.log` and `client.log` for reached boundaries.
- The owning feature doc's "Not ported" section.

## Acceptance

Exact-name tests for each fix; the stock and ShockWave inventories stay empty.
