# Next task: turret attacks and the Humvee gun command path

Damage-type/default armor integration is complete; scope and evidence live in
[COMBAT](COMBAT.md#damage-type-integration). [STATUS](STATUS.md) indexes capabilities,
[PARITY](PARITY.md) owns coverage and [UAT](UAT.md) owns pending visual review.
The map-scenario ground placement audit is complete; the installed-content test
guards initial visible actors against terrain burial before this next task.

## Outcome

Enable the stock USA Humvee's default gun through the existing attack command,
AI/weapon/body and production paths, with literal turret aiming and weapon-slot
selection. Deliver a stock-data scenario with expectations for produced Humvees
fighting Rangers/structures; retain Ranger behavior and replay determinism.
Do not enable a turret by treating its chassis facing as its aim.

## Active contract

- Trace command validation → TransportAIUpdate → weapon choice → turret idle/scan/
  aim/fire/recenter → ActiveBody → death/removal before implementation.
- Preserve original arithmetic, update order, yaw and random draw counts. Reuse the
  generated damage types and full victim ArmorSet tables; no second combat path.
- Resolve unsupported weapon sets/targets explicitly. Keep missile upgrades,
  passengers firing, projectiles, splash, veterancy and tread locomotion deferred.
- Humvee loading currently rejects positioned turret weapons deliberately; enable
  it only when the turret and weapon-selection prerequisites are connected.

## First reads

- PLAN milestones 5/6 and D22; [ATTACK](ATTACK.md), [PRODUCTION](PRODUCTION.md),
  weapon/body rows in [SOURCE_INDEX](SOURCE_INDEX.md).
- `AIUpdateInterface::update` turret loop (`AIUpdate.cpp` around 1101),
  `TransportAIUpdate::privateAttackObject` and `privateForceAttackObject`.
- `TurretAI.cpp` state definitions/update and `WeaponSet.cpp` selection; resolve
  turret-controlled slots, target changes and readiness before editing.
- Rust `definitions::load_named`, `World::attack_inputs`, `World::fire`, `Ai` and
  the production exit command path; stock Humvee TransportAIUpdate/WeaponSets.

## Sequence and rough size

Original files: `TurretAI.cpp` 1466 lines, `WeaponSet.cpp` 1145,
`TransportAIUpdate.cpp` 237, plus bounded AIUpdate/AIStates/Weapon dependencies.
This is a large subsystem: trace and settle each connection before widening reads.

1. Port turret state transitions and data, including scan draws, aiming, sleep and
   recenter; source-derived numeric/state checks. Large internal phase.
2. Port required weapon-slot/default-set selection and TransportAIUpdate attack
   routing, integrating turret readiness into the current attack path. Large phase.
3. Connect produced Humvee gun attacks, stock victims, cleanup/replay and a scenario
   with expectations. Medium integration phase; usable outcome is the checkpoint.

## Acceptance

- Turret idle/scan/aim/fire/recenter, target loss/change, range/chase, competing
  move/stop/attack orders, invalid/unsupported targets and weapon sets.
- Stock gun cadence/range/COMANCHE_VULCAN armor, Ranger/structure victims,
  produced-unit exit, death/removal and replay determinism.
- Unchanged Ranger source vectors, shared headless CLI/viewer state/presentation;
  source-derived and stock-data evidence, never stock-executable parity claims.
- Complete lifecycle/acceptance matrix before full installed-content acceptance;
  record changed visual outcomes and the demo command in UAT and the commit.
