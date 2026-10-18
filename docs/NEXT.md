# Next task: Ambulance and infantry healing

Infantry now fight with guns and missiles ([MISSILE](MISSILE.md)), but wounded infantry
never heal: `AutoFindHealingUpdate` and the USA Ambulance are inert.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

A war-factory Ambulance heals nearby damaged friendly infantry, and wounded infantry
with `AutoFindHealingUpdate` seek it out by themselves. Deliver a stock-data scenario
where damaged Missile Defenders return to full health, with expectations.

## Active contract

- Port the Ambulance's healing modules and `AutoFindHealingUpdate` literally (scan
  rate, thresholds, random draws); the Ambulance's contain and toxin-cleaning weapon
  are ported or explicit boundaries.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- Stock `AmericaVehicleMedic` object; `AutoFindHealingUpdate.cpp`; its heal modules;
  [REPAIR](REPAIR.md) (sole-healer rule), [PRODUCTION](PRODUCTION.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
