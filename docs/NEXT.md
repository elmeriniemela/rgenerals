# Next task: the player's USA roster (milestone 6 step 6)

A human can now play `scenarios/skirmish-play.json`: command bar, placement, minimap,
fog drawing, promotions, OCL powers with payload delivery and upgraded weapon and armor
sets ([VIEWER](VIEWER.md#playing), [AIRCRAFT](AIRCRAFT.md#payload-delivery),
[UPGRADES](UPGRADES.md#generals-promotions)). Fog part 2 and the damage lifecycle step stay
open; player-visible gaps go first.

## Outcome

Every USA unit and building does what its stock button promises. In order: weapons of the
unarmed roster (Avenger, Microwave, Fire Base, Biohazard Tech; blast radius on instant
weapons), runway jet sorties, stealth and detection, drones and the remaining upgrade
modules, SpecialAbility powers, then model condition states and turrets in the viewer.

## First reads

- `definitions.rs` `load_named` errors (the probe in the viewer's installed test shows them).
- Original `JetAIUpdate.cpp`, `StealthUpdate.cpp`, `SpecialAbilityUpdate.cpp`.

## Acceptance

- Each part: the button works through the player's command path; a stock-data expectation
  or installed test covers it; the [UAT](UAT.md) entry names what to look at.

## Parked

- Runway jet sorties: [AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight).
