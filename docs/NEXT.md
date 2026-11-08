# Next task: USA countermeasures (milestone 6 step 7)

The first complete USA skirmish remains the objective. The three drone upgrades now
run their connected command, movement and loss/replacement paths
([UPGRADES](UPGRADES.md#drones)). Implemented fog changes still await the user's
[UAT](UAT.md); continue the remaining USA tech tree while that review is pending.

## Outcome

USA aircraft with the Countermeasures upgrade react to incoming missiles, launch
stock flare volleys, divert eligible missiles after the original delay and reload
at the airfield. Port the connected CountermeasuresBehavior, projectile diversion
and flare movement/lifetime path. Keep rendering-only FX separate from simulation.

## First reads

- [AIRCRAFT](AIRCRAFT.md), [PROJECTILE](PROJECTILE.md#guided-missiles-tomahawk),
  `objects/missile.rs`, `objects/upgrade.rs`, `missile.rs` and `scenario/templates.rs`.
- Original `CountermeasuresBehavior.cpp`, `MissileAIUpdate`, projectile-update
  interface and CountermeasureFlare's stock INI/locomotor.
- First unresolved question: where missile launch reports its victim's active
  countermeasures, and how diversion timing interacts with the module update order.

## Acceptance

- Stock-data `play` tests cover inactive/active upgrades, volley/reaction timing,
  diversion and flare expiry, depleted ammunition and airfield reload.
- The complete USA skirmish regression still proves an AI victory; changed
  expectations need a source-backed reason ([SCRIPTS](SCRIPTS.md#reached-boundaries-of-the-stock-usa-ai)).
- Add the visible behavior to [UAT](UAT.md); keep pending fog and drone reviews.
- Remaining USA product/command boundaries stay explicit; do not infer complete
  gameplay from factory construction or an idle-opponent run.
