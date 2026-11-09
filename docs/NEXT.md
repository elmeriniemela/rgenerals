# Next: a usable base-USA roster

Milestone 6 ([STATUS](STATUS.md)): the rest of the USA tech tree, USA against the stock
USA AI on Tournament Desert. Every commit rewrites this file for the following task.

## Outcome

Every base-USA unit, building, upgrade and special power can be built, commanded and
replaced through its stock command button, and does what the original does. Fix each
unavailable button, ineffective ability or broken production path the audit finds;
template construction alone does not prove usability. Then: the stock AI keeps
fighting after wave losses (rebuilding production and economy, capturing resources),
and a contested match ends in player victory or defeat.

A USA AI-against-USA AI run on Tournament Desert now reaches only the documented
tightenPath quirk, and Colonel Burton's knife button works. The next task continues
the audit of base-USA command buttons against a human player's use, by stock-data
`play` tests through each button's command path: next the mine-clearing
(`DisarmMinesAtPosition`) and remaining Burton/Ranger/Missile Defender buttons no test
covers yet.

Defer cosmetic FX, sounds, animation polish and exhaustive edge cases unless they
block these outcomes; prioritization never permits approximating original behavior.

## First reads

- The USA command sets in the stock `CommandSet.ini` and each button's command path
  (`crates/rsage-sim/src/objects/command.rs`).
- The "Not ported" boundaries in the feature docs that own the audited units.
- The `play` tests under `crates/rsage-scenario/tests/installed/` that already cover
  a button, so the audit adds only missing paths.

## Acceptance

- Each fixed button gets a stock-data `play` test through its command path, covering
  interruption, loss/replacement and accounting where they apply.
- Keep the whole-skirmish AI-victory and player-victory regressions; expectation
  changes need a source-backed reason.
- Unported scope stays explicit in its feature doc, never hidden by a disabled
  button or test. Run the headless checks in [WORKFLOW](WORKFLOW.md).
