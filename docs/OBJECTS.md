# Object and module foundation

The schema-2 `ranger-object-world.json` and `three-faction-objects.json` scenarios
use `rsage_sim::objects::World`.
Frozen schema-1 algorithm probes remain in `probe.rs`, with their existing APIs,
traces and checksum dialects. New gameplay belongs on the object path; adding a
probe scope is not a way to extend gameplay.

## Implemented boundary

## Object factory

`rsage-scenario` `factory.rs` builds simulation templates from the stock catalog
([DEFINITIONS](DEFINITIONS.md)) in `Object::Object` order:
- **Helpers come first:** SMC; status and subdual damage unless there is an
  `InactiveBody`; repulsor when AIData enables it and the object is
  `CAN_BE_REPULSED`; defection unless the object is shrubbery; weapon status,
  firing tracker and temp weapon bonus when a weapon slot names an existing
  weapon.
- **Then every template behavior**, including those copied from
  `DefaultThingTemplate`.

`World` applies `newObject`'s `BuildVariations` draw, `allocateObjectID` (or an
explicit setup ID, which advances the allocator), each constructor's effects as
modules are created, and then `registerObject`.

Constructor effects are ported literally for the 45 behavior classes that the
generator detects calling `setWakeFrame`, `GameLogicRandomValue[Real]`,
`GameClientRandomValueReal` or `calcSleepDelay` directly. Each wake packs the
`getUpdatePhase()` that is virtual-dispatched inside that constructor. For
example, `FiringTracker` keeps NORMAL from `ObjectHelper` because its own
FOREVER wake is a no-op. A unit test fails if a generated constructor class has
no port.

Ported modules are `ActiveBody` (health from its own data) and
`AIUpdateInterface` as the attack subset, when the probe projection succeeds.
Every other module is a `Stub`. A stub is constructed and registered like the
original; when it updates, it does nothing and sleeps forever, so heap order
matches the original only until the first stub update. Not ported yet:
- effects reached through other calls, `onObjectCreated`/`onCreate`;
- client Drawable construction (e.g. `W3DPoliceCarDraw`'s client random draw);
- upgrades given in constructors.

`rsage sim factory --profile <p>` creates all 2,115 stock templates in one world
and reports ported and stub counts per module type.

Objects have IDs with O(1) lookup, fixed positions, template references, module
data and condition inputs. The scenario's creation order determines module
registration order. Scheduler handles resolve to `{object, slot}` independently
of heap position. Each update returns its own sleep; the attack adapter forwards
the inner state machine's remaining sleep, bounded to at least one frame. This is
not the original outer AI's complete sleep calculation. Synthetic diagnostic
sleep modules test multiple updates per object and heap reordering.

Range, weapon/body arithmetic, attack state and scheduling run together. Damage
uses the target's armor and maximum health. Health zero stops this attack subset;
it does not remove the object's modules. Explicit destruction unregisters updates
and leaves an object-table tombstone without changing other IDs or module handles.
This is an explicit lifecycle API, not original death callbacks or full factory
creation/deletion. There is no ID reuse or dynamic spawning yet.

Attack callbacks receive a world/ID provider, resolving live target life, range
and weapon readiness. Scenario `aim_inputs` are an explicit synthetic provider
until original facing/locomotor/outer AI is ported. Out-of-range attacks fail
without approaching. State definitions are shared immutable allocations; engage
resets per-object runtime state without rebuilding the graph.

## Templates and presentation

Both hosts use the factory templates. The weapon/body probe projection supplies
the attack subset's weapon, armor and range data. Weapon bonuses are accepted
but inactive, because no bonus condition provider is ported.

`ranger-object-world.json` selects `ActiveBody ModuleTag_03` and
`AIUpdateInterface ModuleTag_06` (helpers are always created); this privileged
selection does not claim a complete stock Ranger. `three-faction-objects.json`
creates a Ranger, a Rebel and a Crusader with full stock module lists and
allocated IDs. The Ranger kills the Rebel, and the Crusader's AI is a stub. The
viewer compares mixed-template worlds per tick through the diagram view only;
its 3D views still require one shared model.

Objects expose attacking/aiming/firing and a primary-weapon condition projection.
The projection uses last-shot, attack flags and readiness, retaining USING_WEAPON_A
through reload/between shots. Health-zero idle is still diagnostic. Full original
weapon status providers, condition matching, Drawable transitions, death states
and random animation decisions remain open. Client tracks consume those inputs;
no animation clock, skinning, graphics, asset I/O or timing enters the core.
The old shot-event timeout remains only on legacy probes.

Normal skinning reuses transform, channel-index, position, normal and actor upload
buffers, skips unchanged samples, and omits hashes/expanded byte arrays. Inspection
adds incremental hashes to the same sampled data. Decoded source geometry,
mutable pose workspaces and GPU upload layouts remain distinct representations;
this is not a claim of one physical copy of all mesh data.

## Evidence and commands

Synthetic tests cover multiple objects/modules, returned sleeps, heap reordering,
health zero versus destruction, different target armor, unaligned/outside-range
inputs, invalid templates and condition continuity during reload. Template tests
load two named objects through one catalog and reject the unknown `ChildObject` block.
Reusable sampling retains buffer addresses and inspection hashes. Concurrent BIG
reads exercise retained archive handles with synchronized seek/read cursors.

Installed-data integration compares CLI and headless viewer checksums and condition
inputs at every tick in diagram, shared-idle and per-object rifle modes. Rifle pose
hashes match the CLI sampler; that sampler is independently checked by extracted
original C++ routines. Evidence is synthetic/source-derived/local integration,
**not stock-executable verification or full original AI/module/draw parity**.

```bash
target/release/rsage --json sim run --profile artifacts/stock.json scenarios/ranger-object-world.json --trace
target/release/rsage --json sim bench --profile artifacts/stock.json scenarios/ranger-object-world.json --repeats 10
```

The checksum schema `rsage-object-world-state-v2` is a diagnostic fixture lock. It
is a binary word CRC of the configuration, module identities, scheduler, random
streams and object state. Presentation draw data does not affect it. It replaces
the per-call JSON schema v1. For `ranger-object-world.json`, v1's final checksum
`b178f814` became v2's `6f2dd9a7`. Events, actor results, per-tick conditions,
attack states and random states are identical across the migration (compared
against the previous build). Existing probe CRCs and pose
hashes are regression evidence, not proof of retail floating-point compatibility.

Full headless acceptance passed all 16 outer steps in 28.168 seconds:
`artifacts/verification/20261011T135409Z-b1ddfc07/summary.json`. All seven legacy
checksums, 24 scenario/presentation runs and 188 installed pose samples passed.
The Linux archive was also checked for relocated legal documents, the new
scenario and absence of game assets. No agent GPU/window verification ran.

Paused-start HUD regression: range queries may be empty before engage, after stop
and after restart. The HUD handles that state without indexing a missing query.
Synthetic tests cover those boundaries without changing core checksums; installed
headless playback now prepares the initial frame before stepping all eight
scenarios. Viewer verification passed:
`artifacts/verification/20261011T140048Z-446ae084/summary.json`.
