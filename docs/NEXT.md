# Next task: fog part 2 (milestone 6 step 8)

The stock USA AI on Tournament Desert reaches no unported script or AI path, and
`skirmish::usa_ai_destroys_an_idle_player` pins its game against an idle player
([SCRIPTS](SCRIPTS.md#reached-boundaries-of-the-stock-usa-ai)). Step 5's damage lifecycle
is done. Step 8 continues with fog part 2, then the user play-test.

## Outcome

What the USA player sees under fog matches the original. The Search and Destroy battle
plan scales its members' VisionRange and ShroudClearingRange
(`Player::applyBattlePlanBonusesForObject`), and the Strategy Center's
own vision changes and the vision object come from `BattlePlanUpdate`. Fogged enemy
structures stay drawn as last seen (ghost objects) in the viewer. Done: `setShroudClearingRange`
and the superweapon view object (`createViewObject`). Shrouders (GPS scrambler) and vision
spying are GLA/China and go with milestone 7.

## First reads

- [PARTITION](PARTITION.md#shroud-and-fog), [UPGRADES](UPGRADES.md#battle-plans),
  `objects/shroud.rs`, `objects/battle_plan.rs`.
- Original `BattlePlanUpdate.cpp`, `Player::applyBattlePlanBonusesForObject`,
  `Object::look`, and the client's `GhostObject`.

## Acceptance

- Each logic change has a focused stock-data test (`clear_to`/`unseen_by`).
- The whole-skirmish test still passes; its expectations change only with a reason.
- A [UAT](UAT.md) entry names each visible fog change.
