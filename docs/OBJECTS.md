# Object and module foundation

Scenarios are schema-2 object worlds on `rsage_sim::objects::World`; the schema-1
probe world was removed (D33).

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

Every ported module is its own factory-built `ModuleData` variant; the world dispatches
on the variant, never on a module name. `ActiveBody` takes health from its own data and
`AIUpdateInterface` runs the idle/move/attack/dead outer states. Attacks require the
weapon/body projection; unsupported weapons record a boundary and return idle. Physics,
production, dock, lifetime, firing-tracker, parking, healing-search, inactive-body and
assisted-targeting variants carry only their tag. Detached one-shot SpawnBehavior
carries its spawn template and uses the supply center exit ([PRODUCTION](PRODUCTION.md)). Their data still comes from host
tables per template, and they idle like stubs in worlds without their system.
Every other module is a `Stub`. A stub is constructed and registered like the
original; when it updates, it does nothing and sleeps forever, so heap order
matches the original only until the first stub update. AI creation enters idle
and consumes the original offset draw, including stub AI subclasses. Not ported:
- effects reached through other calls and general `onCreate`;
- client Drawable construction (e.g. `W3DPoliceCarDraw`'s client random draw);
- upgrades given in constructors.

`rsage sim factory --profile <p>` creates all 2,115 stock templates in one world
and reports ported and stub counts per module type. SpawnBehavior has a ported
detached one-shot subset and explicit stubs for its other modes.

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

Scenario objects may select module tags (helpers are always created); such a
privileged selection does not claim a complete stock Ranger. The factory check
creates every stock template with its full module list. The viewer requires one
shared model; mixed-template worlds need per-template draw groups (not ported).

Objects expose attacking/aiming/firing and a primary-weapon condition projection.
The projection uses last-shot, attack flags and readiness, retaining USING_WEAPON_A
through reload/between shots. Full original weapon status providers, condition
matching, Drawable transitions and random animation decisions remain open. The
bounded DYING preview uses the first ONCE clip; see the lifecycle scope below.
Client tracks consume those inputs;
no animation clock, skinning, graphics, asset I/O or timing enters the core.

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
inputs at every tick of every map scenario. Rifle pose
hashes match the CLI sampler; that sampler is independently checked by extracted
original C++ routines. Evidence is synthetic/source-derived/local integration,
**not stock-executable verification or full original AI/module/draw parity**.

```bash
target/release/rsage --json sim run --profile artifacts/stock.json scenarios/ranger-move-attack.json --trace
target/release/rsage --json sim bench --profile artifacts/stock.json scenarios/ranger-group-move.json --repeats 3
```

The checksum schema `rsage-object-world-state-v4` (spatial/physics/locomotor/movement
variants v2) is a diagnostic binary word CRC, not retail snapshot compatibility.
It covers configuration, module identities, scheduler, RNG, objects, messages,
selections/group IDs, outer AI, skirmish economy queues/timers, authored team instances/condition copies,
one-shot spawn state and slow-death
runtime; presentation is excluded.
Checks assert
fixture behavior, events, states and determinism, not checksum values.

## One world

Scenarios carry no system switches. Every terrain scenario enables partition, physics,
movement, construction, supply, veterancy, upgrades, production and (for projectile
weapons or transports) collision for every loaded template, map units included.
Players without a `construction` table start with no money. Only the diagnostic
force/locomotor probes run without movement; `victory` stays a game rule. Awake
`ProductionUpdate` modules on Rangers, Humvees and Ambulances (object upgrades) take
their place in the update order, so outcomes that depended on the old order were
re-baselined.

## Skirmish start

A scenario's `skirmish` table is the lobby: starting cash and, per slot, a player, a
PlayerTemplate and a 1-based start position. As `placeNetworkBuildingsForPlayer` /
`placeObjectAtPosition` do, the StartingBuilding is created on `Player_N_Start` (ground
height, PlacementViewAngle) and each set StartingUnit0..9 goes to `findPositionAround`
the `Player_N_Rally` waypoint, else half the building's bounding-sphere radius south
of it (0.7 to 1.3 radii); a mobile unit takes its adjusted pathfinder destination. A
unit with no position is skipped. Money is the template's StartMoney, else the lobby
cash (Player::init). Objects are placed after the map objects, once movement and
construction exist; the building's power counts at once. onBuildComplete create
modules, teams and player stats are boundaries. Tournament Desert has no rally
waypoints. Demo: `scenarios/skirmish-start.json`, a ten-minute game against the stock-script
USA AI ([SCRIPTS](SCRIPTS.md#skirmish-ai-base-building)).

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
angle. Map sides become players 1000 + side index; a skirmish validates against its own
teams ([SCRIPTS](SCRIPTS.md#players-and-teams)). The ported property subset is
`objectInitialHealth` 100 and negative `objectMaxHPs` (no-ops); other values are
rejected, and other property effects and onBuildComplete/team activation are recorded
per object as boundaries. Every created object goes through `addObjectToPathfindMap` in
creation order, so immobile structures become Pathfinder obstacles
([PATHFINDING](PATHFINDING.md#route-search)); destruction removes them. Map units
move and occupy pathfinder cells like scenario units. The map sides list no allies/enemies, so map players
are NEUTRAL to every other player (scenario players stay mutual enemies); a map that
declares relationship strings is rejected.

```bash
target/release/rsage --json sim run --profile artifacts/stock.json \
  scenarios/ranger-move-map.json
```

Tournament Desert spawns 142 of 784 entries (138 civilian, 4 neutral) before the
scenario Rangers (IDs 143 and 144); 32 structures mark 1,329 obstacle cells. The viewer simulates
map objects but presents only scenario-placed actors (players below 1000); map object
presentation is not ported. The G overlay paints footprint cells magenta.

## Infantry death lifecycle

ActiveBody's positive-to-zero transition dispatches the applicable SlowDeath
modules in behavior order. DieMux filters death/veterancy/status inputs; the
current weapon path supplies NORMAL, REGULAR and no status bits. The original
DeathTypes/VeterancyLevels parsers start each line at ALL and continue after NONE.
Weighted selection, integer overkill, sink/destruction variance and midpoint draws,
and phase FX choice draws follow the source, including one-entry choices.
At normal LOD speed the chosen non-flung module wakes, sinks with HELD physics,
runs midpoint/final choices and queues removal after partition update. AI death
wakes the state machine, deselects the unit, clears weapon conditions and scrubs
infantry velocity. Destruction unregisters modules, partition, occupancy and goals.

Source-derived Rust timing/draw/filter vectors and synthetic lifecycle tests cover
this subset; installed move/attack and sandbox expectations cover corpse removal.
Headless viewer checks retain survivor tracks by ID and verify the first DYING
ONCE clip, its held final pose, sinking positions and removal against the shared
core. This is a preview: client random clip selection, FX/audio playback, fling,
OCL/weapon phases, LOD acceleration, experience/score and other die/destroy modules
remain explicit boundaries. No stock executable comparison has been made.

## AI state-machine construction draws

`AIUpdateInterface::onObjectCreated` builds an `AIStateMachine`. Its constructor makes the
`AI_ATTACK_MOVE_TO` and the two `AI_ATTACKFOLLOW_WAYPOINT_PATH` states, each owning an
`AIAttackMoveStateMachine` whose `initDefaultState` enters its idle state (one logic draw
of 0..`IDLE_COUNTDOWN_DELAY` each); then the main machine enters `AI_IDLE` (a fourth draw).
Every AI-bearing object therefore consumes four draws at creation (`ai::NESTED_IDLE_MACHINES`).
