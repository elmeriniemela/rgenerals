# Object and module foundation

The schema-2 `ranger-object-world.json` scenario uses `rsage_sim::objects::World`.
Frozen schema-1 algorithm probes remain in `probe.rs`, with their existing APIs,
traces and checksum dialects. New gameplay belongs on the object path; adding a
probe scope is not a way to extend gameplay.

## Implemented boundary

Objects have stable, arbitrary IDs, fixed positions, template references, selected
module data and condition inputs. The scenario's creation order determines module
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

Both hosts use the same typed `ThingTemplate`/module/draw catalog. One cached token
reader projects body, weapon, armor, range, module tags and the supported draw
reference. Names resolve across VFS object INI files; a second unit does not need
a second parser. Duplicate definitions/tags, missing names and unsupported
selected module types fail before stepping. `ChildObject`, override/inheritance
semantics, broader object grammar and full module data remain unsupported.

The stock scenario explicitly selects only `ActiveBody ModuleTag_03` and
`AIUpdateInterface ModuleTag_06`. The latter instantiates the existing attack
subset, not the entire original AIUpdateInterface. Selecting all Ranger behaviors
fails with the first unported module's name. This privileged diagnostic selection
does not claim a complete stock Ranger object.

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
load two named objects through one catalog and reject unsupported inheritance.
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

The checksum schema `rsage-object-world-state-v1` is a diagnostic fixture lock,
including configuration, module identities, scheduler, random streams and object
state. Presentation draw data does not affect it. Existing probe CRCs and pose
hashes are regression evidence, not proof of retail floating-point compatibility.
Keep IEEE `f32`, arithmetic order and random draws; route original numeric
conversion sites through compatibility helpers. No fast-math/reassociation or
scalar SIMD rewrite. Stronger source/executable evidence may justify an explicitly
reviewed fixture/schema migration; preserving an incorrect fixture is not parity.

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
