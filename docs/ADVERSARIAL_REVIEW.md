# Adversarial review of the port workflow

The clean-room Rust port is the right end state. The failure mode is that probe checksums, viewer adapters, and the next-task contract are freezing a two-Ranger world before an object exists to hang that behavior on.

## Highest-impact issues

1. **High | Simulation object model**
   Four scope strings are separate checksum dialects. Range, attack state, and the sleepy heap cannot all be on at once, and the world rejects any actor count other than two. The next behavior becomes another `Option` and another frozen CRC.
   Evidence: `crates/rsage-sim/src/lib.rs` (`SCOPE`, `ATTACK_SCOPE`, `SCHEDULED_SCOPE`, `RANGE_SCOPE`); `World::new` requires `actors.len() == 2` and gates `positions`, `attacks`, and `scheduler` by scope; `range_queries` uses `let j = 1 - i`.
   Direction: Freeze the four schemas as algorithm oracles. New gameplay goes on one object table that always has a position and a module list.

2. **High | Update-module identity**
   The heap handle is the sorted actor index. Sleep is hard-wired to one frame, while the state machine keeps a second `sleep_till` the heap never reads. A second module, a death, or a real AI sleep return indexes the wrong actor or runs both clocks.
   Evidence: `lib.rs` registers `index` from the sorted actor list, then `begin_due` feeds `update_actor(i)` and `finish_update(self.tick, 1)`. `scheduler.rs` `Handle = usize`; `Module` stores only priority, phase, and heap index. `state_machine.rs` `Snapshot::sleep_till`.
   Direction: Each heap entry stores an object id and a module slot and returns that module’s sleep. Drop dead modules. Keep the packed-priority heap; it already matches the original ordering quirks.

3. **High | Template data**
   There is no `ThingTemplate`. The sim and the viewer each special-case one Ranger with their own INI walk. The next unit, weapon, or `ChildObject` is another parser, and the two parsers will drift.
   Evidence: `crates/rsage-scenario/src/definitions.rs` hardcodes `AmericaInfantryRanger`, rejects `ChildObject`, and stores behaviors as `excluded_modules` strings. `crates/rsage-viewer/src/rifle.rs` `resolve` reads `americainfantry.ini` again.
   Direction: One template and module-data store. Instantiate modules from it. Stop extending `Definitions`.

4. **High | Draw state and skinning**
   Rifle fire is a viewer binding on shot events. Original conditions come from the object and the drawable. The only pose function also allocates new vertex and normal buffers, byte-expands the mesh, and SHA-256s it on every sample. Redraw does that once per actor and copies the vertices again.
   Evidence: `rifle.rs` `Binding::step` (last shot tick plus health). `crates/rsage-assets/src/w3d/animation.rs` `sample` (geometry `Vec`, `geometry_sha256`). `crates/rsage-viewer/src/terrain.rs` `update_actor_poses`.
   Direction: Condition flags live on the object. The view only reads them. Skin into a reused buffer. Hash on the inspect path.

5. **Medium | Asset reads**
   Mount already stores archive path, offset, and size. Every read opens the BIG and reparses every filename. Model, texture, and INI loads multiply that by the dependency count. The decoded mesh is then owned again by the pose, the upload plan, and the GPU buffer.
   Evidence: `crates/rsage-assets/src/vfs.rs` `copy_to` calls `BigArchive::open`. `big.rs` `open` rebuilds every entry `String`. `w3d.rs`, `texture.rs`, and `definitions.rs` each call `vfs.read`.
   Direction: Keep one directory and one file handle per archive after mount. Keep one CPU mesh owner.

6. **Medium | Numeric lock-in**
   Damage, range, and millisecond-to-frame conversion are native `f32`. `numeric.rs` only covers named integer conversions. Probe CRCs and pose hashes record those IEEE bits, and the current task requires the seven scenario checksums to stay unchanged. No stock executable has been used as an oracle, so these fixture bits will be defended as compatibility. A later x87 match is a schema break. First-party crates have no `unsafe`; the risk is defined float behavior, not memory safety.
   Evidence: `definitions.rs` `frames` (`ms as f32 * (30.0 / 1000.0)`). `lib.rs` damage multiply and the `checksum` comment that this is not a retail snapshot. `geometry.rs` `boundary_distance`. `docs/DECISIONS.md` D4. `STATUS.md`. `docs/NEXT.md`.
   Direction: Label probe CRCs as fixture locks. Route original `Float_To_*` sites through `numeric.rs`. Stay on IEEE `f32` until an executable oracle exists. No fast-math and no SIMD pass over these scalars.

7. **Medium | Attack bindings and agent surface**
   Each engage rebuilds a private two-state graph. Callbacks see a copied `Inputs` with angle forced to 0, and dynamic conditions are `unreachable!`. That cannot grow into AI state callbacks. Each slice also adds a scope string, a decision, and the same exclusion list in `DECISIONS`, `ARCHITECTURE`, `NEXT`, `PARITY`, and `SOURCE_INDEX`, so later agents re-read the boundary instead of an object model.
   Evidence: `attack.rs` `Attack::start` (`self.machine = Self::machine()`) and `condition` → `unreachable!`. `lib.rs` `fixture_input`. D6–D16 and the feature docs.
   Direction: One shared immutable state graph per template, with callbacks receiving object and world indices. One scope contract: an index row plus a parity cell. Feature docs keep evidence only.

## Biggest structural risk

Behavior is being frozen before the object that owns it exists. `World` is optional, index-aligned arrays capped at two Rangers. Checksums, the rifle-fire adapter, and the next-task contract all treat that shape as authoritative. The packed-priority heap in `scheduler.rs` is the one piece already shaped like the original update loop. An ECS or generational slot map would be a second non-original layout on top of the probe layout. A hybrid link to `GameLogic` is worse: it is hundreds of files tied to Win32, x87 mode, and a pointer heap this port already had to avoid (D8), and it would pull templates, the module factory, and `Drawable` across the boundary.

## Highest-leverage change

Freeze the four probes as regression oracles. Add one object slot table and a module list, with positions always present and unknown modules rejected by name. Point heap handles at modules, and move the existing weapon, body, and attack code onto those slots. Delete scope flags. Point the viewer at object conditions, stop hashing inside `sample`, and cache the BIG directory at mount. The next agent then reads one object model and one template store.
