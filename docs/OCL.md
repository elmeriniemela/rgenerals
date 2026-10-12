# Death effects and ObjectCreationLists

Destroyed vehicles now run `SlowDeathBehavior` to the end: INITIAL, MIDPOINT and FINAL
phases pick an FX and an `ObjectCreationList` with the original logic draws, the FINAL
phase destroys the wreck, and `CreateObject`/`CreateDebris` nuggets create real objects
(hulk, tumbling debris) that bounce, come to rest, die and sink. Evidence is
source-derived: tumbling physics matches extracted C++ bit for bit
(`tools/reference/physics.py`, 24 added cases); lists and death flow are stock-data
scenarios with replay. No stock executable was used.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-duel.json --paused
```

Both Crusaders die at ticks 929/930; about 60 frames later each wreck is removed and
a hulk plus debris pieces appear (drawn yaw-only, see below), sinking and vanishing
over the next few seconds.

## Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Death flow | `Object::onDie` die modules, `SlowDeathBehavior::onDie/beginSlowDeath/update/doPhaseStuff` | `World::on_die`, `begin_slow_death`, `update_death`, `slow_death_phase` |
| Lists | `GenericObjectCreationNugget::parseObject/parseDebris/reallyCreate/doStuffToObj`, `calcRandomForce` | `ocl.rs`, `objects/ocl.rs`, scenario `ocl.rs` |
| Tumbling physics | `PhysicsBehavior::update/handleBounce/setAngles/applyYPRDamping`, `KillWhenRestingOnGround` | `physics.rs` |
| Structure death | `CreateObjectDie::onDie` (`CreationList`, die-mux exemptions); `BuildAssistant::clearRemovableForConstruction` | die-module arm of `on_die`; `construct` clears dead things |
| Kill | `Object::kill`, `LifetimeUpdate::update`, `InactiveBody::attemptDamage` | `World::kill_object`, `LifetimeUpdate` stub arm |
| Crates | `CreateCrateDie::onDie` (ally test, creation-chance draw, veterancy/killer tests) | `World::crate_die` |

Quirks kept: `parseDebrisObjectNames` keeps only every other name; an inactive body's
0/0 overkill ratio converts to the x87 integer indefinite (probability weight 1);
the never-initialized `m_originalAllowBounce` is taken as false; `Object::kill` of a
live ActiveBody is the UNRESISTABLE health path.

Structures run their `CreateObjectDie` lists the same way (a destroyed power plant spreads debris and, unless it was under construction, two Ranger survivors for a living player). Not ported (recorded as boundaries when reached): FX playback, sounds, particle
systems, `EjectPilotDie` pilots (veteran vehicles only), crate creation, fling/weapon
slow-death phases, `FireWeapon`/`DeliverPayload`/`Attack`/`ApplyRandomForce` nuggets,
formation/container/health/invulnerability/veterancy nugget options, object collision
response, falling damage and ground-contact callbacks, stun. Debris and hulks are drawn
as static yaw-only models: the pitch/roll tumble is simulated but not presented.
