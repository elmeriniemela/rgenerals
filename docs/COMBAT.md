# First weapon/body probe

This is the first runnable part of milestone 2, not its full two-unit gameplay
acceptance. `weapon_body_probe_v1` projects stock Ranger body, default primary
weapon, and default armor definitions into two diagnostic actors. It isolates
weapon timing and health arithmetic so the surrounding object/AI implementation
can be checked incrementally. Full-unit scenarios are not accepted yet.

```bash
./target/release/rsage sim run --profile artifacts/stock.json \
  scenarios/ranger-weapon-body.json
./target/release/rsage --json sim run --profile artifacts/stock.json \
  scenarios/ranger-weapon-body.json --trace > artifacts/ranger-trace.json
./target/release/rsage --json sim bench --profile artifacts/stock.json \
  scenarios/ranger-weapon-body.json --warmup 2 --repeats 100
```

The supplied scenario pins the locally captured clean installation fingerprint.
A different profile requires a deliberately edited copy of the scenario; hashes
are never silently replaced. Exit code 1 means assertions failed; 2 means input,
content, definitions, or scope validation failed. It runs without Wine or a GPU.

For the supplied data, actor 1 fires 36 shots; actor 2 reaches zero health at tick
303. Firing starts at 0, 3, 6, 27, 30, 33. Three-shot clips reload for 21 frames;
reload replaces, rather than adds to, the three-frame inter-shot delay. Both actors
start with instantly loaded clips through privileged fixture setup. This is not
normal object creation timing. Health-zero is reported as a body death transition;
SlowDeathBehavior and actual object destruction have not been implemented.

## Boundary and exclusions

The CLI reads exactly `Data/INI/Object/AmericaInfantry.ini`, `Weapon.ini`, and
`Armor.ini` through the verified VFS. It projects the single Ranger Object's flat
ActiveBody and unconditional WeaponSet/ArmorSet; ChildObject inheritance and
full engine definition-loading/override order are not supported. Its block grammar
is limited to this stock object. The original lexical/scalar processing is reused.
Unknown weapon/body fields and unsupported values reject before tick zero.

There is no terrain/geometry, range check, line of sight, facing, muzzle placement,
travel, movement, auto-acquisition, or AI attack state machine in this probe.
The `engage`/`stop` inputs belong to an explicit test driver that attempts firing
each tick. They are not original player attack messages. Unmodified health damage with NORMAL death, no projectile/splash/pre-attack delay,
and automatic clip reload are the supported weapon domain; the damage-type
boundary is detailed below. Drone bonuses are inactive; upgrades, veterancy,
experience, healing, status effects, death callbacks and audiovisual effects are
outside the scope. Every Behavior module/tag from the selected object is listed in
`definitions.excluded_modules` in JSON results. This list is a dependency backlog,
not evidence those modules can safely be skipped in a full game.

`rsage-sim` owns definitions, stable IDs, actor state, commands, frame index and
separate RNG streams. It performs no filesystem, graphics, network or clock I/O.
Commands are validated before creation, applied in input order at their specified
tick, then actors update in ascending ID order. That order is a probe contract;
retail scheduling remains to be ported. Each step advances exactly one 30 Hz frame.
A dead actor cannot fire. Fixed shot delays consume no RNG draws. Capturing events
and checksums belongs to the caller and cannot feed back into the world.

The probe checksum includes immutable definitions/content/rules/commands, consumed
command index, frame, actor state and all RNG streams. It excludes assertions,
trace mode and host timings. It uses a versioned rsage-specific layout; it is not
a retail snapshot, save, replay or networking CRC. No snapshot file format or
mid-match restoration is promised yet. World clones are used for fresh benchmark
runs; scenarios plus recorded commands reproduce a run from the beginning.

## Evidence and next work

`python3 tools/reference/combat.py --check` extracts original methods/fragments
from Weapon.cpp, Armor.cpp and ActiveBody.cpp and compiles an isolated C++ harness.
Six committed cases cover cadence, fractional armor coefficients, overkill clipping,
zero damage, unlimited clips, and zero reload delay. The harness supplies its own
fire attempts, clock, no-bonus configuration and instant initial clip load. It
excludes shared-reload and body callbacks explicitly. Rust tests compare event
floats by their bits, final ammo and next-shot frame. This is source-derived
arithmetic/timing evidence, not stock-executable or object/AI parity.

The installed-content test `installed_scenarios` (with `RSAGE_PROFILE`) compares the
installed-data trace to those source vectors. Normal tests use constructed data and
committed vectors without requiring a game installation.

A second fixture now implements selected aim/fire state transitions; see
[ATTACK.md](ATTACK.md). The weapon-only workload remains a lower-layer regression.

To meet milestone 2 acceptance, trace and port normal attack command processing,
AIUpdate attack states and readiness/pre-fire timing, object update scheduling,
controlled terrain/range/line-of-sight requirements, required ActiveBody callbacks,
kill/experience handling and normal SlowDeathBehavior selection/timers. Define the
supported inactive-module conditions explicitly. Add reference/runtime checks for
those paths, then promote a separate full-unit scenario. The user has brought
forward a live scenario viewer and stock terrain preview alongside this work;
see [VIEWER.md](VIEWER.md).

Local stock-data regression: 36 shots; target health reaches zero at tick 303.
This is fixture evidence, not a retail combat outcome.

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
