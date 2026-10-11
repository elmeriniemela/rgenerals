# Architecture and the next simulation boundary

## Implemented dependency direction

`rsage-cli` depends on `rsage-assets`, `rsage-compat`, `rsage-sim`, and
`rsage-scenario`. `rsage-viewer` shares `rsage-scenario` and `rsage-sim`; only the
viewer links wgpu/winit and owns a window, GPU and playback clock.
The simulation library depends only on compatibility and Serde/JSON; it has no
asset I/O dependency. The shared scenario crate owns the narrow typed-definition
adapter and profile/scenario preparation. Assets contain the read-only
BIGF reader, explicit profiles, virtual filesystem, and INI lexical/scalar layer.
Compatibility contains random streams, selected numeric conversions, rotating-add
checksums, and committed vector verification. The asset, compatibility, scenario
and simulation libraries initialize no
window, GPU, audio device, clock or network connection. The CLI owns host I/O and
optional phase timings. Asset hashes identify captured bytes, not retail versions.

Profiles have schema version 1, absolute installation roots, descriptive provenance,
and explicitly listed files with root, relative path, kind, size, and SHA-256. Their
fingerprints use sorted, normalized content identities, excluding host roots and
descriptive provenance. Mounting validates all listed files before exposing data;
extra files are excluded. Capturing excludes symlinks and an embedded base-game
copy when the base-game root is explicit. Archive entries remain raw bytes; map
decompression and domain-specific INI semantics arrive with their consumers.

Lookup priority is Zero Hour loose files, case-insensitively sorted Zero Hour
archives, then sorted Generals archives. The first archive containing a path wins.
Duplicate entries within an archive use the final entry, matching ArchiveFile.
Virtual paths use ASCII case folding and canonical `/` separators; absolute paths
and parent traversal are rejected. Non-ASCII host paths must be valid UTF-8;
archive/INI byte text is exposed as Latin-1 for diagnostics. INI checksum bytes
remain in the original single-byte encoding.

Malformed input is rejected with bounded directory/name reads. In-memory entry
reads are capped at 256 MiB; streaming copies are available for larger entries.
Profiles assume the installation remains unchanged during a mounted session;
hash verification is not a lock or a transactional filesystem snapshot.

## Object/module path

New gameplay uses the object table and typed template catalog documented in
[OBJECTS](OBJECTS.md). The host facade selects schema-1 frozen probes or schema-2
object worlds during preparation; the object core has no scope switches. Both
clients share the same core. Read OBJECTS for current lifecycle/provider limits.

## Frozen milestone 2 probes

`rsage-sim` implements the explicit `weapon_body_probe_v1` boundary described in
[COMBAT.md](COMBAT.md), with owned worlds, stable IDs, queued tick commands,
events/checksums and exact stepping. CLI benchmark/timing collection stays outside
the core. A probe projects weapon/body fields and reports all excluded Behavior
modules; this does not fulfill the full-unit scenario contract below.
`attack_state_probe_v1` additionally composes owned state-machine callbacks and
non-turret aim/fire bindings, with authoritative flags included in checksums.
See [ATTACK.md](ATTACK.md) for fixture predicates.
`scheduled_attack_probe_v1` adds the original resident heap/wake primitives with
explicit fixture module registration and one-frame sleep returns. Heap indices,
packed priorities and registration order enter authoritative state identities;
host trace collection clones snapshots outside the core. See
[SCHEDULER.md](SCHEDULER.md) for remaining full AI/module lifecycle integration.

## Full-unit simulation contract for milestone 2

Extend the `rsage-sim` library from the isolated probe to the combat slice. Load immutable
typed definitions through assets, then construct an owned world. It exposes
initialization, tick-indexed command submission, single-tick stepping, state/event
inspection, and authoritative checksum calculation. Keep object IDs stable, update
ordering explicit, and random streams owned by each world. No gameplay system may
depend on map iteration order from randomized hash maps or presentation events.

Start with a versioned JSON scenario containing profile fingerprint, stock rules
identifier, seed, tick limit, two players, a declared synthetic terrain setup,
stock unit definition names/positions, attack commands, and assertions. Results
include engine/content identities, termination reason, tick count, state checksum,
assertions, and command/event traces. Reject unsupported units and modules before
tick zero. Do not invent movement or combat approximations to make a demo pass.

Scenario setup is privileged initialization, separate from gameplay commands.
The shared command pipeline handles player and future bot orders. The scenario
runner owns output and benchmarks; the world advances exact ticks without sleeping.
Controllers later consume observations and emit tick-indexed commands; stock AI
retains its historical information access. Experimental controllers have separate
random state. Record all accepted commands so the resulting world can be reproduced
without running the controller again.

Rendering later consumes snapshots/events without changing simulation state.
Instrumentation observes subsystem boundaries without entering snapshots or CRCs.
Profile timing, command capture, and renderer enablement must not alter outcomes.


## Live scenario host

`rsage-viewer` loads the identical profile/scenario through shared preparation,
then owns a cloned initial `World` for deterministic restart and a live `World`.
Host-only elapsed-time credits schedule exact 30 Hz steps at the selected playback
speed. Pausing/stepping/speed changes never mutate world state except through
`World::step`; missed wall time slows playback rather than skipping ticks.
Health/attack/event displays read the world after stepping. Diagnostic actor
symbols and stock Ranger instances use display-only placements in old probes.
The separately scoped range probe owns fixed validated positions and original
2D circle/range queries; see [GEOMETRY](GEOMETRY.md). The headless viewer prepares indicators, HUD, camera and instance data
without a window or GPU and records every tick checksum for CLI comparison.
Automated agent verification is headless only; the user verifies visuals separately. See
[VIEWER.md](VIEWER.md); the user explicitly moved visual previews ahead of full
headless combat completion.
