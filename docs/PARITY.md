# Compatibility checklist

Evidence labels: **synthetic** = constructed fixtures; **source-derived** = isolated
published routines; **local integration** = supplied game data; **stock-executable**
= comparison against the original game runtime. These labels are not interchangeable.

CI initializes the pinned original-source submodule to reproduce source-derived
vectors; this does not add stock-executable evidence.

[Workflow efficiency rules](WORKFLOW.md#work-cadence-and-context-budget) and the
selector-only context helper add no gameplay coverage or stock-executable evidence.

| Capability | Status | Evidence / limitation |
|---|---|---|
| Linux CLI and JSON reports | Implemented | CLI regression tests and local runs |
| BIGF indexing and streaming | Implemented | Synthetic bounds/endian tests; clean archive inventory |
| VFS precedence and provenance | Implemented | Synthetic source-order tests; local GameData lookup |
| Stock definition catalog | Implemented subset | All 132 stock INI files through generated original FieldParse/block/module tables; ThingTemplate default/override/reskin rules. Synthetic and installed spot-value tests; module-specific line parsers keep tokens, overrides/CRC/name resolution open. [DEFINITIONS](DEFINITIONS.md) |
| Object/template/module foundation | Implemented subset | Factory creates all 2,115 stock templates: original helper/behavior order, BuildVariations, allocated IDs, literal constructor wake/phase/random effects, registerObject. Ported ActiveBody/attack subset; other modules are reported inert stubs. Binary v3 checksum; synthetic and per-tick installed CLI/viewer tests. AI onObjectCreated draws included; indirect constructor effects, general onCreate, Drawables and module behavior remain. [OBJECTS](OBJECTS.md) |
| Headless verification batches | Implemented tooling | Run-local verified mounts and shared read-only CLI baselines; fresh worlds, independent source oracles, no persistent pass cache; [WORKFLOW](WORKFLOW.md) |
| Explicit profiles and change detection | Implemented | SHA-256 tests; supplied installation capture |
| INI line/token/scalar layer | Implemented subset | Source-derived normal decimal/line vectors; exotic CRT numeric forms rejected |
| RNG, seed states, independent streams | Implemented | Source-derived integer/finite-real vectors and stream isolation |
| Rotating-add CRC and XferCRC | Implemented primitives | Source-derived byte/call-boundary vectors; world serialization absent |
| Selected float/integer conversions | Implemented subset | Source-derived x87/x86 vectors; full math and Windows CRT remain open |
| Profiling build and optional timings | Implemented | Optimized build; CLI output invariant tests |
| Original executable version/runtime oracle | Unverified | Clean files supplied; no stock-executable comparison yet |
| Weapon/body projection and scenario probe | Implemented subset | Six C++ fragment cases, synthetic command tests, local stock-data trace; full object/AI modules excluded |
| Exact-tick probe benchmark and optional traces | Implemented | Fresh-world repeats and tracing/timing invariance; toy workload only |
| State transitions and attack-state fixture | Implemented subset | Seven original-method cases and five selected AI-branch cases; targeting/outer AI remain open |
| Resident sleepy-update heap and scheduled fixture | Implemented subset | Six original-method/fragment cases; priority/phase/tie/wake/erase checks; stock-data attack/duel fixtures. Full AI sleep/module lifecycle integration remains open |
| Fixed positions and Ranger range predicates | Implemented probe | Source-derived 2D circle-edge distance, vector, neutral-bonus effective ranges and inclusive boundary; 29 oracle cases, three stock scenarios. No LOS/approach/normal attack AI |
| Frame loop, GameMessages and outer AI | Implemented subset | Source-derived dispatch before heap, selections/AIGroups, attack/move/stop, idle offset/mood reset and attack/dead transitions. Synthetic routing/creation/death tests; stock-data command scenario and every-tick CLI/viewer AI agreement. Movement holds, acquisition/LOS/approach and full death callbacks remain. [OBJECTS](OBJECTS.md) |
| Logical ground terrain queries | Implemented subset | Source-derived whole height/normal/max-cell/cliff/Bresenham-LOS and extent methods; 16 synthetic maps, stock-map oracle comparisons, immutable core attachment and CLI/viewer reports. Bridge layers, deformation and live Pathfinder integration remain open; static polygon water/classification is covered separately. [GAMEPLAY_TERRAIN](GAMEPLAY_TERRAIN.md) |
| Static ground Pathfinder classification | Implemented subset | PolygonTriggers reader and original polygon-water queries, cliff/water grid classification, expanded/pinched margins and surface predicates. Twelve C++ synthetic maps, 2,688 water queries and 1,024 predicate cases; two installed maps and headless CLI/viewer vertex hashes. Grid water, object occupancy and layers remain open. [PATHFINDING](PATHFINDING.md) |
| Ground route search | Implemented subset | Original zones, hierarchical pass, A* findPath, path build/optimize, unit goal/position occupancy, destination adjustment, path cost and point-on-path; five C++ synthetic maps, 1,160 queries plus 1,100 scripted multi-unit operations compared bit-exactly including info pool and occupancy; stock-map CLI routes. Obstacles, bridges/walls, crushers, closest/attack/patch searches, the queue and move-order integration remain open; tightenPath's uninitialized read is a counted boundary. [PATHFINDING](PATHFINDING.md#route-search) |
| Position/partition lifecycle | Implemented subset | Source-derived cell fills/capacity/transform predicates (744 synthetic oracle cases), registration/deferred updates/removal, ordered overlap candidates, mutable authoritative positions and range. Stock geometry/cells and every-tick CLI/viewer reports agree. Narrow collision/callbacks, fog/ghosts and closest-object iterators remain open. [PARTITION](PARTITION.md) |
| PhysicsBehavior translation | Implemented subset | Original force/motive projection, friction, gravity/Euler translation, terrain contact and sleep. Whole-update C++ oracle: 24 cases / 2,880 frames; synthetic module wake/RNG tests; stock force demo and every-tick CLI/viewer position preparation. Rotations, bounce, object collision/fall callbacks and full locomotor integration remain open. [PHYSICS](PHYSICS.md) |
| Infantry ground locomotor | Implemented subset | Zero-minimum-speed/pivot TWO_LEGS turning, acceleration, wandering, blocked scrub, slowdown, explicit braking correction and maintain/stop; 36 whole-method C++ oracle cases / 4,320 frames, synthetic scheduler/clone/RNG checks and stock diagnostic goals. Pathfinder, normal creation timing, damage/status integration and movement orders remain open. [LOCOMOTOR](LOCOMOTOR.md) |
| Ground move orders | Implemented subset | One-unit player group dispatch, AIMoveTo/AIInternalMoveTo states, pathfind queue, doPathfind/computePath, point-on-path doLocomotor and idle settling with live pathfinder occupancy. Synthetic cliff-gap/unreachable tests with clone lockstep; stock Tournament Desert route with every-tick CLI/viewer agreement. Multi-unit/formation moves, closest/patch/quick paths, collisions and approach/chase remain open. [MOVEMENT](MOVEMENT.md) |
| Full typed objects and two-unit gameplay | In progress | Milestone 2 full targeting, passability/movement, collision callbacks, AI/module integration, callbacks and death behaviors remain |
| Live scenario viewer | Implemented preview | Shared core; diagram plus textured Ranger instances with an explicit idle preview on stock terrain; old display-only placements plus fixed-position range probes, health/attack indicators and playback/camera controls. Synthetic mapping/restart and shader tests; headless asset/per-tick agreement for seven legacy probes and three object scenarios, including command/AI/boundary presentation. User visual-review state: [NEXT](NEXT.md) |
| Stock map heights and terrain explorer | Implemented preview | Bounded containers/chunks, height versions 2–4, 43 source-derived cases; local installed-map original-routine hash agreement and GPU rendering. Fixed-diagonal display; base textures covered separately |
| Terrain base texture atlas | Implemented preview subset | BlendTileData v7/v8, original class packing/quarter UVs, raw/RLE terrain TGA and A1R5G5B5 atlas; synthetic and installed original-routine pixel/UV agreement, headless upload-plan/shader checks. Primary blends are covered separately. Mipmaps excluded. [TERRAIN](TERRAIN.md#stock-base-tiles) |
| Terrain primary blend overlays | Implemented preview subset | Corner alpha, second-tile UVs and the enabled vertex rotation on the base atlas; synthetic and installed original-routine agreement, headless CLI/viewer upload hashes. Custom edges, extra blends, cliff UV/stretch and the original unflipped index order remain open. [TERRAIN](TERRAIN.md#primary-blend-overlays) |
| Stock W3D mesh/hierarchy and static Ranger | Implemented preview | Bounded geometry/HLOD/skeleton readers, four source-derived pose cases; installed Ranger original-routine posed geometry agreement and GPU preview. Original Ranger diffuse/emissive/opacity and UV/texture bindings added; diagnostic lighting and placement |
| Stock Ranger texture/material subset | Implemented preview | Original UV reader and DXT1 CPU fallback vectors, synthetic TGA orientation/bounds and independent installed material/pixel hashes; headless draw-binding checks. Shared textures, opaque/additive depth/blend support; top mip only, diagnostic lighting/effect timing. User visual-review state: [NEXT](NEXT.md) |
| Raw Ranger idle animation | Implemented preview | Literal original rounded raw-frame sampling/composition, 20 C++ synthetic cases, 175 installed pose samples; per-tick CLI/animated-viewer and pause/restart agreement. Explicit shared idle LOOP, no random idle/draw-condition selection; user visual-review state: [NEXT](NEXT.md) |
| Per-actor Ranger rifle animation | Implemented preview | Installed primary LOOP clip resolved from INI; 13 source-derived installed pose samples, per-tick independent actor/CLI poses for all seven probes, pause/restart/draw-offset tests. Synthetic shot-event timeout binding; original conditions/transitions/death excluded. [MODELS](MODELS.md#per-actor-rifle-fire-preview) |
| Full combat/death animation and broader original rendering | Unavailable | Custom blend edges, extra blends, cliff UV, water/props, animated conditions, original lighting/shadows, broader materials and runtime LOD remain |
| Movement, economy, construction, stock AI | Unavailable | Later gameplay milestones |
| Campaigns and Generals Challenge | Unavailable | Later content milestones |
| Original saves/replays and LAN/direct IP | Unavailable | Later interoperability milestone |

No complete-game parity or playability is claimed by the toolkit or weapon/body probe.
