# Weapons, armor and damage

Weapon cadence (inter-shot delay, clip size, reload replacing the delay), armor
coefficients, overkill clipping and NORMAL death run in the object world through
the attack states ([ATTACK](ATTACK.md)) and the scheduler ([SCHEDULER](SCHEDULER.md)).
Stock scenarios such as `crusader-duel.json` and `ranger-move-attack.json` exercise
them. The schema-1 weapon/body probe that first isolated this arithmetic was removed
(D33); `tools/reference/combat.py` still extracts the original Weapon.cpp, Armor.cpp
and ActiveBody.cpp methods for the attack oracle. Every unported Behavior module of
a template is a stub ([OBJECTS](OBJECTS.md)).

## Damage-type integration

| Lifecycle | Original source | Shared path |
|---|---|---|
| Select weapon damage type | `WeaponTemplate` constructor / DamageType field | Catalog → `Definitions` |
| Load ordered coefficients | `ArmorTemplate::clear`, `parseArmorCoefficients` | Default ArmorSet → full table |
| Adjust and subtract health | `ArmorTemplate::adjustDamage`, `ActiveBody::attemptDamage` | `World::fire` → victim body |
| Death and cleanup | `Object::kill`, ActiveBody onDie / die modules | Existing `on_die`, deferred destruction |

Acceptance covers ordered defaults/overrides, negative coefficient clamping,
armor bypass, different victim tables, unsupported special body paths, unchanged
Ranger arithmetic/timing vectors, death/removal, replay and shared-client agreement.
Healing, subdual, pilot/garrison kills and status damage require separate body
behavior and reject; turret/weapon-set swaps, projectiles and area damage remain open.

The generated `DamageType` bindings and ordered `ArmorTable` replace the scalar
SMALL_ARMS projection. Damage is selected by the shooter's type and the victim's
default armor; missing/unrepresentable armor records a boundary instead of assuming
100%. Target-only tables now participate in the diagnostic configuration CRC, so
old checksum identities change while Ranger event/timing vectors stay unchanged.
`ranger-armor-targets.json` compares rifle damage against stock DozerArmor and
StructureArmor with normal initial reload and attack/stop messages. Installed tests
also wrap stock HumveeGun/DozerArmor in a synthetic actor to check COMANCHE_VULCAN;
positioned turret weapons still reject. These are synthetic/source-derived and
stock-data integration checks, with no stock-executable evidence.

| Acceptance case | Automated evidence |
|---|---|
| Defaults, overrides, all type bindings and stock values | Armor/projection tests; installed armor-table spot checks |
| Typed victim lookup, immunity, bypass and normal kill/removal | Synthetic object-world damage/death tests |
| Unknown/special types, bad tables and numeric overflow | Catalog/projection and object-world rejection tests |
| Stop/reengage, competing orders, invalid targets | Existing command/attack regressions; stock armor scenario stop |
| Ranger arithmetic and draws; fresh replay | Unchanged source vectors, object replay and installed scenarios |
| CLI/viewer agreement and review contract | Headless map-scenario presentation sweep; UAT pending |
