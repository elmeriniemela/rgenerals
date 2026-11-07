# Next task: the player's rosters (milestone 6 step 6)

A human can now play `scenarios/skirmish-play.json`: command bar, placement, minimap,
fog drawing, promotions, OCL powers with payload delivery and upgraded weapon and armor
sets ([VIEWER](VIEWER.md#playing), [AIRCRAFT](AIRCRAFT.md#payload-delivery),
[UPGRADES](UPGRADES.md#generals-promotions)). Fog part 2 and the damage lifecycle step stay
open; player-visible gaps go first.

## Outcome

Every USA unit and building does what its stock button promises. Done: the unarmed roster's
weapons, runway jet sorties, stealth and detection, the Supply Drop Zone, drones, battle plans, capture, crushing, burning, base regeneration, the Particle Cannon, the behavior upgrade modules, China and GLA gatherers, the Hacker's and Black Lotus's hacks, internet hacking, charges and booby traps, laser-guided missiles, `DeployStyleAIUpdate`, the Troop Crawler and initial payloads. the Helix bomb, the Bomb Truck disguise, the Toxin Tractor, Combat Bikes and their riders. In order: vehicle turrets and the remaining model condition states in the viewer.

## First reads

- `definitions.rs` `load_named` errors (the probe in the viewer's installed test shows them).
- Original `SpecialAbilityUpdate.cpp`, `LaserUpdate.cpp`, `DeployStyleAIUpdate.cpp`.

## Acceptance

- Each part: the button works through the player's command path; a stock-data expectation
  or installed test covers it; the [UAT](UAT.md) entry names what to look at.
