# Next task: vehicle combat (milestone 5 → 6 bridge)

Construction, supply, production and a scripted opponent ([CONTROLLER](CONTROLLER.md)) exist, but
combat is still the Ranger rifle projection: only `SMALL_ARMS` damage against a default armor
coefficient, no projectiles, and a produced Humvee or tank cannot shoot. [STATUS](STATUS.md)
indexes capabilities; [PARITY](PARITY.md) owns coverage; [UAT](UAT.md) owns user review.

## Outcome

A produced USA Humvee fights Rangers and structures with its stock machine gun: weapon sets,
damage types, full armor tables (including the Humvee's own armor) and the instant-hit fire path
replace the Ranger-only projection for these units, with the existing Ranger results unchanged. The
skirmish scenario gains a war factory whose Humvees join the defense, and a Ranger group is shown
beating or losing to them by the stock numbers.

## Active contract

- Retain [host-independent yaw rounding](LOCOMOTOR.md) and exact source-vector checks.
- Trace `Weapon::fireWeapon`/`privateFireWeapon`, `WeaponTemplate` damage/range/bonus fields,
  `Armor::adjustDamage`, `ActiveBody::attemptDamage` and `Object::kill`, plus the Humvee's
  `TransportAIUpdate`/turret path, before editing: predicates, transitions, callbacks, accounting.
  Generalize [COMBAT](COMBAT.md) and [ATTACK](ATTACK.md) instead of adding a second path.
- Preserve update order, arithmetic and random draws; Ranger vectors must stay bit-identical.
  State unsupported projectiles, area damage, veterancy and upgrades explicitly.
- Expose results in scenarios with expectations through the CLI/viewer, without new viewer modes.

## First reads

- `python3 tools/context.py`; PLAN milestone 5/6; D22, D31; [COMBAT](COMBAT.md), [ATTACK](ATTACK.md).
- [SOURCE_INDEX](SOURCE_INDEX.md) attack and weapon/body rows; stock Humvee, Ranger and armor data.

## Acceptance

- Focused cases first: damage-type and armor-coefficient tables against source values, range and
  rate of fire of the Humvee gun, Humvee vs Ranger and vs structure, kill and cleanup, unchanged
  Ranger-only regression, and replay determinism.
- Use source-derived vectors for new arithmetic and a stock-data scenario; verify headless CLI/viewer
  agreement.
- Full installed-content acceptance and headless viewer sweep before committing
  ([WORKFLOW](WORKFLOW.md)); add new visual checks to [UAT](UAT.md).
