# Object and module foundation

The schema-2 object scenarios use `rsage_sim::objects::World`, including
`ranger-command-path.json` for selection, attack, move and stop messages.
Frozen schema-1 algorithm probes remain in `probe.rs`, with their existing APIs,
traces and checksum dialects. New gameplay belongs on the object path; adding a
probe scope is not a way to extend gameplay.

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
`AIUpdateInterface` (idle/move/attack/dead outer states). Attacks require the
weapon/body projection; unsupported weapons record a boundary and return idle.
Every other module is a `Stub`. A stub is constructed and registered like the
original; when it updates, it does nothing and sleeps forever, so heap order
matches the original only until the first stub update. AI creation enters idle
and consumes the original offset draw, including stub AI subclasses. Not ported:
- effects reached through other calls and general `onCreate`;
- client Drawable construction (e.g. `W3DPoliceCarDraw`'s client random draw);
- upgrades given in constructors.

`rsage sim factory --profile <p>` creates all 2,115 stock templates in one world
and reports ported and stub counts per module type.

Objects have IDs with O(1) lookup, fixed positions, template references, module
data and condition inputs. The scenario's creation order determines module
registration order. Scheduler handles resolve to `{object, slot}` independently
of heap position. Each update returns its own sleep. The outer AI combines
state-machine sleep with the stationary locomotor sleep; full locomotor,
path/turret and broader mood providers remain open. Idle acquisition is scoped
in [ATTACK](ATTACK.md#idle-acquisition-and-return-fire). Synthetic diagnostic sleep modules
test multiple updates per object and heap reordering.

Range, weapon/body arithmetic, attack state and scheduling run together. Damage
uses the target's projected armor and maximum health (coefficient 1.0 for targets
outside that projection). Health zero does not remove the object's modules.
A SlowDeath stub marks the AI dead; the next scheduled AI update enters and locks
AI_DEAD after running its existing state. Deselect-on-death is applied, but death
module applicability, selection RNG, timers and kill/experience callbacks remain
unported. A filtered object without SlowDeath does not enter AI_DEAD. Explicit
destruction unregisters updates and leaves an object-table tombstone without
changing other IDs or module handles.
This is an explicit lifecycle API, not original death callbacks or full factory
creation/deletion. There is no ID reuse or dynamic spawning yet.

Attack callbacks receive a world/ID provider, resolving live target life, range
and weapon readiness. Scenario `aim_inputs` are an explicit synthetic provider
until original facing/locomotor providers are ported. Out-of-range attacks fail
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
allocated IDs. The Ranger kills the Rebel; the Crusader has the ported outer AI
but its weapon is outside the attack subset. The viewer compares mixed-template worlds per tick through the diagram view only;
its 3D views still require one shared model.

Objects expose attacking/aiming/firing and a primary-weapon condition projection.
The projection uses last-shot, attack flags and readiness, retaining USING_WEAPON_A
through reload/between shots. Full original weapon status providers, condition matching, Drawable transitions, death states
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
inputs, invalid templates and condition continuity during reload. Command tests
cover creation draws, selections/ownership, move/stop, idle after a kill,
SlowDeath marking/locking and dead-unit order refusal. Template tests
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

The checksum schema `rsage-object-world-state-v3` is a diagnostic binary word CRC,
not retail snapshot compatibility. It covers configuration, module identities,
scheduler, RNG, objects, messages, selections/group IDs and outer AI runtime
(including death/lock and initialization flags); presentation data is excluded.
The Ranger object fixture changes from v2 `6f2dd9a7` to v3 `787eeaed`, and the
three-faction fixture from `78046641` to `2c745ce7` (values after D26). Damage events are unchanged.
Ranger conditions first differ at report tick 342: the outer attack state sees
the dead victim, exits and enters idle, clearing primary-weapon use. This is a
behavior change from the earlier fixture, separate from the checksum migration.
The command fixture ends at `3e92a2ed` (after D26); all seven legacy probe CRCs remain frozen.

Full headless acceptance passed (workspace lint/debug/release tests, all source
references and installed suites):
`artifacts/verification/20261011T170042Z-a5be567a/summary.json`.
Ten scenarios cover 28 diagram/combat/rifle runs; no GPU/window checks ran.

## Message and frame loop

Commands are recorded GameMessages, dispatched before the update heap at their
frame. `MSG_CREATE_SELECTED_GROUP` maintains each player's selection;
`MSG_DO_ATTACK_OBJECT`, `MSG_DO_MOVE_TO` and `MSG_DO_STOP` route through temporary
AIGroups into the private AI commands. Attack members sort near to far; an
opposing-owned selected member voids the order. Commands clear goals/state,
enter the requested state and wake the AI. Dead/locked AIs and player commands
to a ForbidPlayerCommands AI are refused. Stop is rejected at scenario load when
innate stealth would require the unported groupIdle stealth branch.

AI_IDLE enters with the original 0..60 offset draw and mood reset; target
acquisition now follows the subset in [ATTACK](ATTACK.md#idle-acquisition-and-return-fire). AI_MOVE_TO keeps its goal but holds position at the
locomotor/pathfinder boundary. AI_ATTACK_OBJECT wraps the child aim/fire machine,
returns idle after a kill, and records an approach/chase boundary on child failure.
[ATTACK](ATTACK.md) describes the original state path. Boundary notes are diagnostic
and excluded from checksums. CLI/viewer headless reports compare AI and selection
state at every tick as well as checksums, conditions and pose preparation. The HUD
shows commands, AI badges and reached boundaries; it claims no original UI parity.

## Map objects

Scenarios with `"map_objects": true` (terrain required) spawn the map's ObjectsList
before their own objects, following GameLogic::startNewGame for a new multiplayer game
(trees on, removable fluff forced client-side): road/bridge-flagged pieces and entries
without a ThingTemplate are skipped, `handleNameChange` renames apply, bridges and
wall pieces are rejected as unported, optimized trees, PROP and CLEARED_BY_BUILD
fluff stay client-side, and every other entry is created in file order on
`validateTeam(originalOwner)` at map XY with Z plus ground height and the normalized
angle. Map sides become players 1000 + side index. The ported property subset is
`objectInitialHealth` 100 and negative `objectMaxHPs` (no-ops); other values are
rejected, and other property effects, onBuildComplete/team activation and map units'
locomotors/pathfinder occupancy are recorded per object as boundaries. With
`"movement": true` every created object goes through `addObjectToPathfindMap` in
creation order, so immobile structures become Pathfinder obstacles
([PATHFINDING](PATHFINDING.md#route-search)); destruction removes them. Movement specs
cover scenario-placed units only. The map sides list no allies/enemies, so map players
are NEUTRAL to every other player (scenario players stay mutual enemies); a map that
declares relationship strings is rejected.

```bash
target/release/rsage --json sim run --profile artifacts/stock.json \
  scenarios/tournament-desert-map.json
```

Tournament Desert spawns 142 of 784 entries (138 civilian, 4 neutral) before the
scenario Ranger (ID 143); 32 structures mark 1,329 obstacle cells. The viewer simulates
map objects but presents only scenario-placed actors (players below 1000); map object
presentation is not ported. `--pathfind-grid` paints footprint cells magenta.
