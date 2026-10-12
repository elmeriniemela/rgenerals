# Selling structures

`MSG_SELL` sells the selected structures. `BuildAssistant::sellObject` sets the construction
percent to 99.9, marks the object sold and unselectable, deselects it for every player,
refunds its production queue and starts a countdown; `BuildAssistant::update` (after the AI
update, before the partition) lets the scaffold stand for 1.5 s, then lowers the percent by
100/90 per frame. Once it passes -50 the owner receives `SellPercentage` (50% in the stock
rules) of the build cost, the object is destroyed (no death explosion) and its power is
lost. Evidence is source-derived logic plus a stock-data scenario with replay; no stock
executable was used.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/dozer-sell.json --paused
```

A built power plant is sold at tick 1201 (percent 99.9, counting down from tick 1246) and is
gone at 1381 with $400 refunded and its five power lost; the dozer then rebuilds on the same
footprint. In the sandbox, Delete sells the selection.

## Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Command | `MSG_SELL`, `AIGroup::groupSell` | `Message::Sell` |
| Start | `BuildAssistant::sellObject` | `World::sell_object` |
| Countdown, refund, destroy | `BuildAssistant::update` | `World::update_sell` |
| Frozen production | `ProductionUpdate::update` (`OBJECT_STATUS_SOLD`) | `update_production` |

Not ported (one boundary note per sale): the scaffold model condition and animation speed,
contained units, parking places, mines owned by the structure, a template `RefundValue`
override and the AI sell of captured buildings.
