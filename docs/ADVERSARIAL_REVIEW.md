# Adversarial review of the port workflow

Recheck of the earlier findings. Four are fixed on the new object path. Three are only partly fixed. The old four-scope probe world remains in `probe.rs`; D19 keeps it as a frozen fixture.

## Highest-impact issues

1. **Fixed for new gameplay | Simulation object model**
   Schema-2 `objects::World` allows 1 to 4096 objects, always stores a position, and rejects unknown modules by name. The two-actor scopes and `let j = 1 - i` remain in `probe.rs`.
   Evidence: `crates/rsage-sim/src/objects.rs` `World::new`; `crates/rsage-sim/src/probe.rs` scope gates and `range_queries`. `docs/DECISIONS.md` D19.
   Still open: each new object must have exactly one body, one attack update, and range data (`objects.rs`, the `bodies != 1 || updates != 1` check).

2. **Partial | Update-module identity**
   A heap handle now indexes `ModuleRef { object, slot }`, and `step` passes that module’s sleep into `finish_update`. The scheduler `Module` itself is still only priority, phase, and heap index. Health zero does not unregister modules. `destroy` does, and only outside an update. D19 documents that split, so the earlier “drop dead modules” direction was not taken.
   Evidence: `objects.rs` `ModuleRef`, `step`, `destroy`; `scheduler.rs` `Module`.

3. **Fixed | Template data**
   `templates::Store` is the shared catalog, and `rifle::resolve` reads `DrawData` instead of parsing `americainfantry.ini` again. `ChildObject` is still rejected, and `excluded_modules` remains on the probe definition type.
   Evidence: `crates/rsage-scenario/src/templates.rs` `Store`; `crates/rsage-viewer/src/rifle.rs` `resolve`; `definitions.rs` `ChildObject` rejection.

4. **Fixed on the object path | Draw state and skinning**
   `Conditions` live on the object. The viewer’s `step_conditions` reads `using_primary`. `sample_into` no longer hashes; `hash_pose` runs only when `inspect` is set, and the actor vertex buffer is reused. The shot-event `Binding::step` remains for old probes. Pose meshes, the upload plan, and `actor_vertices` are still separate copies.
   Evidence: `objects.rs` `Conditions`; `rifle.rs` `step_conditions` and `step`; `crates/rsage-assets/src/w3d/animation.rs` `sample_into` and `hash_pose`; `crates/rsage-viewer/src/terrain.rs` `update_actor_poses`.

5. **Fixed | Asset reads**
   Mount keeps each `BigArchive`, including its `Mutex<File>`. `copy_to` seeks that handle. It does not reopen the archive or rebuild the directory.
   Evidence: `crates/rsage-assets/src/vfs.rs` `archives` and `copy_to`; `crates/rsage-assets/src/big.rs` `file: Mutex<File>`.

6. **Partial | Numeric lock-in**
   `definitions::frames` calls `numeric::milliseconds_to_frames`. `OBJECTS.md` labels both probe CRCs and `rsage-object-world-state-v1` as fixture locks, and `STATUS.md` still says no stock executable has been an oracle. The new `objects::World::checksum` runs `serde_json::to_vec` over the world on every call, so the new schema is JSON on the checksum path.
   Evidence: `crates/rsage-compat/src/numeric.rs` `milliseconds_to_frames`; `docs/OBJECTS.md`; `objects.rs` `checksum`.

7. **Partial | Attack bindings and agent surface**
   Engage calls `machine.reset()` on a graph stored in a `OnceLock`, and the object path passes `ObjectContext { world, id }`. `condition` returns `false` instead of panicking. The graph is still the global two-state AIM/FIRE clone, not one graph per template, and probes still use `fixture_input` with angle 0. D19 and `OBJECTS.md` are the single contract for this boundary. The older feature docs still carry their own exclusion lists.
   Evidence: `crates/rsage-sim/src/attack.rs` `GRAPH`, `reset`, `condition`; `objects.rs` `ObjectContext`; `probe.rs` `fixture_input`.

## Biggest structural risk

The two-Ranger probe world is no longer the only world, but the object world is still a Ranger-shaped shell: one body, one attack update, required range, a linear id scan, and a JSON checksum. Health zero keeps modules registered. The packed-priority heap remains the right update structure.

## Highest-leverage change

Keep the schema-1 probes frozen. Let the object world accept more than one body and one attack update without a new scope string. Put object id and module slot where the heap entry can name them, and return real module sleep. Replace the per-call JSON checksum with the existing word CRC. Share one immutable attack graph per template, and point new viewers only at object conditions.
