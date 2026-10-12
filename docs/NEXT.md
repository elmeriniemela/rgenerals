# Next task: damage-type and armor integration (vehicle combat step 1)

Process improvements from [ADVERSARIAL_REVIEW](ADVERSARIAL_REVIEW.md) are implemented;
commands and pitfalls live in [WORKFLOW](WORKFLOW.md). Vehicle combat has not started.
[STATUS](STATUS.md) indexes capabilities; [PARITY](PARITY.md) owns coverage;
[UAT](UAT.md) owns pending visual review.

## Outcome

Replace the frozen SMALL_ARMS/default-coefficient projection with stock weapon
DamageType and per-damage-type default ArmorSet tables in the existing fire/body
path. Rangers retain identical behavior and vectors. Exercise the generalized
path through a stock-data scenario with expectations; do not claim Humvee combat
until the turret and weapon-set path is integrated.

## Active contract

- Preserve original arithmetic, update order, random draws and host-independent yaw.
- Trace damage selection → armor lookup → ActiveBody damage → kill/cleanup before editing;
  preserve the current Ranger command path instead of adding a second combat path.
- Generate repetitive damage-type/table bindings from original source mechanically.
- Explicitly defer turret aiming, conditional weapon-set swaps, projectiles, area damage,
  veterancy/upgrades and tread locomotion. Crusader cannot load yet.
- Bound original reads by symbols/ranges; use compact CLI probes and focused checks.

## First reads

- `python3 tools/context.py`; PLAN milestone 5/6; D22, D31;
  [COMBAT](COMBAT.md), [ATTACK](ATTACK.md), weapon/body rows in [SOURCE_INDEX](SOURCE_INDEX.md).
- `ArmorTemplate::parseArmorCoefficients`/`adjustDamage`, WeaponTemplate DamageType,
  `ActiveBody::attemptDamage`, `Object::kill`, Rust definitions and `World::fire`.
- Size audit: original MD `Weapon.cpp` is 3531 lines, `TurretAI.cpp` 1466.
  Read only the relevant symbols, and resolve hidden dependencies before implementation.

## Sequence and rough size

1. Damage types, full armor tables and integration into the current instant-hit path:
   medium subsystem task; includes Ranger regression and invalid/unsupported inputs.
2. Turret state machine and weapon-slot/set selection: large separate subsystem task;
   trace idle/scan/aim/fire/recenter and TransportAIUpdate before promising completion.
3. Humvee gun integration in production/skirmish: medium end-to-end task, dependent on
   step 2; stock gun cadence/range, Ranger/structure victims, cleanup and replay.

## Acceptance

- Stock table loading/spot values, default and damage-type coefficient selection,
  unchanged Ranger vectors, kill/removal and replay determinism.
- Synthetic unsupported-input checks and a stock-data scenario; headless CLI/viewer
  agreement. Use source-derived arithmetic evidence, never claim executable parity.
- Focused interface/lint checks first; full installed-content check once changes settle,
  viewer sweep when presentation changes; record changed visual outcomes in UAT.
