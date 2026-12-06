# Next: start a campaign mission

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
Every stock map script call decodes and mission computer players run the original
AIPlayer, but no campaign mission can start: the shell's campaign buttons and
`GameLogic::startNewGame` for GAME_SINGLE_PLAYER are not ported. Port the campaign
start path for one Zero Hour mission first (milestone 8): `CampaignManager` reading
`Campaign.ini`, the difficulty choice, the mission's map with its own sides, teams,
scripts and starting money, the local human player, and the script-driven victory and
defeat (`VICTORY`, `DEFEAT`) with the next-mission hand-off.
Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- The shell starts a chosen Zero Hour campaign's first mission at a chosen difficulty,
  it plays from its own scripts, and winning moves on to the next mission.

## First reads

- [STATUS](STATUS.md), [SCRIPTS](SCRIPTS.md), [VIEWER](VIEWER.md#game-shell) and
  [WORKFLOW](WORKFLOW.md#verification).
- `rsage-scenario` (`map_sides`), `rsage-viewer` `shell.rs` and `main.rs` `shell_map`;
  original `CampaignManager`, `GameLogic::startNewGame`, `ScoreScreen` and the shell's
  campaign menus via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover the campaign data and mission hand-off;
  a stock-data gameplay test starts the first mission. Relevant exact tests,
  formatting and Clippy pass.
