# Next: the Credits menu

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The shell's main menu draws a Credits button that does nothing
([VIEWER](VIEWER.md#game-shell)). The original's `CreditsMenuInit` hides the shell
map (`showShellMap(FALSE)`), plays the credits music and scrolls Data\INI\Credits.ini
through `CreditsManager` (its title, position, normal and blank-line styles and
scroll rate) until the list ends or a key or click leaves it. Fix new play-test
reports first, tracing the original call sites (D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Credits opens CreditsMenu.wnd over the BlankWindow, scrolls Credits.ini with the
  original fonts, colors, spacing and timing, plays its music, and returns to the
  main menu (and its shell map) when done or dismissed.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- `crates/rsage-viewer/src/shell.rs` (the main menu and its screens), the original
  `CreditsMenu.cpp` and `GameClient/Credits.cpp` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Viewer unit tests cover the Credits.ini parse and the scroll positions over time.
  Relevant unit tests, formatting and Clippy pass headlessly.
