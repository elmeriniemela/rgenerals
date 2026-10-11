# Adversarial architecture review

## Findings

1. `High | Simulation state checksum | Checksum hot path relies on Serde JSON allocations and text serialization | crates/rsage-sim/src/objects.rs:523-558 | Replace per-tick JSON serialization with direct binary word/bit CRC hashing of deterministic fields.`
   - **Why it matters**: `World::checksum` invokes `serde_json::to_vec` over the scheduler, module references, random state, and every individual entity in the object table. Allocating heap buffers and formatting floating-point values into decimal ASCII strings on every state checksum call creates severe runtime overhead in hot simulation paths and locks determinism verification into an arbitrary JSON text schema rather than binary word-level hashing.

2. `High | Domain model & Subsystem boundaries | Cardinality gates and rigid module schemas restrict object modeling | crates/rsage-sim/src/objects.rs:207-226, crates/rsage-scenario/src/definitions.rs:155-191 | Relax artificial 1:1 module cardinality checks in World and support variable module lists with graceful defaults.`
   - **Why it matters**: `World::new` strictly rejects any object setup that does not have exactly one body module, exactly one attack update module, and non-empty range definitions, while `load_named` strictly expects exactly one `ActiveBody` and one primary weapon. These hardcoded checks preserve a single-unit test harness under the guise of an extensible object model, preventing the system from instantiating multi-weapon units, vehicles, unarmed entities, structures, or objects with secondary behaviors.

3. `High | Domain logic & Component isolation | Attack update directly mutates victim state, bypassing damage interception pipelines | crates/rsage-sim/src/objects.rs:485-500 | Route weapon damage through an explicit damage/body event interface on the recipient entity rather than mutating victim state in the attacker update.`
   - **Why it matters**: When an attack update fires, the attacker directly looks up the victim in `World` and mutates `victim.actor.health` and `victim.actor.death_tick`. Bypassing target body/armor module evaluation eliminates the ability for defensive modules (shields, armor mitigation, repair, invulnerability, or death callbacks) to intercept or react to incoming damage.

4. `Medium | State management & Performance | Linear searches across object tables in simulation hot paths create O(N²) scaling | crates/rsage-sim/src/objects.rs:323-330, 335-336, 354-363, 457, 485 | Index objects by handle or maintain a direct ID-to-index lookup table for constant-time entity resolution.`
   - **Why it matters**: `World::object` and `World::index` perform linear scans across `Vec<Option<Object>>`. In every tick, command processing, targeting input evaluation, range queries, and module updates invoke multiple linear scans per active entity. As entity counts scale toward the supported 4,096 limit, tick processing degrades into an O(N²) bottleneck.

5. `Medium | State machine architecture | Attack state machine is constrained to a static global singleton with borrowed swap semantics | crates/rsage-sim/src/attack.rs:98-125, crates/rsage-sim/src/objects.rs:407, 459 | Store attack state machine definitions immutably within unit templates and execute transitions directly without global singletons or state swapping.`
   - **Why it matters**: `Attack::default` initializes each unit's state machine from a process-wide `OnceLock` singleton hardcoded to a two-state `AIM`/`FIRE` graph with no conditional edges. Furthermore, `World::step` and `World::update` must repeatedly use `std::mem::take` to detach and reattach the object's attack state to appease borrow checks when executing updates against `ObjectContext`.

6. `Medium | Subsystem boundaries & Single source of truth | Presentation maintains duplicate animation state machines and timing heuristics | crates/rsage-viewer/src/rifle.rs:12-22, 61-82, crates/rsage-viewer/src/terrain.rs:335-371 | Eliminate viewer-side shot timeouts and drive visual playback strictly from simulation-emitted condition state flags and template draw configurations.`
   - **Why it matters**: The viewer's `Binding::step` tracks shot events and computes synthetic hold windows (`(fire_frames * 30).div_ceil(fire_fps)`) to deduce firing state rather than relying entirely on authoritative simulation conditions. Coupled with hardcoded model and animation names in `rifle.rs::resolve`, this introduces a parallel state tracker and prevents generalized multi-unit rendering.

7. `Medium | Ingestion pipeline & Configuration store | Dual-pass INI parsing and string allocation overhead in template loading | crates/rsage-scenario/src/definitions.rs:17-32, 101-146, crates/rsage-scenario/src/templates.rs:36-70 | Unify INI parsing into a single-pass typed definition store that populates templates directly without intermediary string matrix allocations.`
   - **Why it matters**: INI ingestion tokenizes entire files into owned string matrices (`Vec<Vec<String>>`) cached in memory, after which `definitions.rs` and `templates.rs` execute redundant filtering sweeps over the same raw rows. This duplicates parsing effort and wastes memory instead of dispatching tokens into a typed catalog matching the engine's block dispatch architecture.

8. `Low | Lifecycle management | Append-only scheduler module references desync from dynamic entity lifecycles | crates/rsage-sim/src/objects.rs:257-264, 381-386 | Use a generational or slab-based handle table to cleanly associate scheduler handles with active entity module slots.`
   - **Why it matters**: Scheduler handles are mapped 1:1 to indices in `self.module_refs`. When an object is destroyed, its scheduled entries are removed from the priority heap, but dangling references remain in `module_refs`. Dynamically creating new objects at runtime will either leave dead slots or desynchronize handle lookups.

## Biggest structural risk

The simulation's object and module model remains functionally rigid despite its architectural intent: hardcoded 1:1 module cardinality requirements, direct cross-object state mutation during combat updates, linear entity lookup scans, and JSON-serialized state checksums constrain the engine to a single-unit test harness rather than an extensible game simulation.

## Highest-leverage improvement

Replace the per-tick JSON checksum serialization with binary word hashing, relax `World` cardinality constraints to allow arbitrary module compositions, and decouple damage application into a recipient-side event pipeline.
