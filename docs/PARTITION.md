# Position and partition lifecycle

Terrain-backed object worlds now own the source-derived PartitionManager spatial
registration and position broad phase. This is a movement prerequisite; commands
still hold at the Locomotor/Pathfinder boundary. Evidence is synthetic,
source-derived and local stock-data integration, not stock-executable parity.

## Implemented scope

The host reads GameData `PartitionCellSize` and each template's generated INI
geometry fields. Geometry defaults come from the ThingTemplate constructor:
SPHERE, not small, major/minor radius 1. INI geometry setters assign independent
fields; changing type does not normalize radii. The core uses logical terrain
extents, clamps cell size to at least 1, repairs sub-unit extents, and calculates
counts with the original reciprocal/multiply/ceil order.

Registration prepends master and dirty lists. Initial coverage is primed before
the first frame, as in GameLogic startup. Transform setters change authoritative
positions immediately; range queries read those positions. Cell updates remain
deferred until after sleepy updates, in original dirty-list order. Destroying an
object removes all coverage and pending dirty membership. Tiny transforms dirty
coverage only when an individual XYZ or orientation difference exceeds 0.01;
successive tiny differences do not accumulate against the last registered cell.

All three footprints are ported: small geometry's clamped square, sphere/cylinder's
integer circle fill, and box's rotated half-cell sampling. Preserve traversal and
first-seen COI order, clipping, zero-size behavior and box step counts without the
commented-out +1. `calcMaxCoiForShape` intentionally falls through from circle to
box allocation; the commented small-object allocation shortcut stays disabled.

Coverage insertion prepends per-cell object lists. Dirty processing retains
collision-only versus cell-update status and upgrades without reordering. Possible
contact pairs retain original first encounter orientation, deduplicate unordered
pairs and prepend to the contact list. Immobile objects do not initiate scans.
Cell membership is stored sparsely; object/list and coverage traversal order are
preserved. Reports expose cell transitions rather than invoking unported callbacks.

Narrow collision geometry, contact normals, `onCollide`, collision re-dirtying,
`onPartitionCellChange` side effects, ghost/fog/shroud, containment, trigger areas,
dynamic geometry and closest-object/placement iterators remain open. Overlap
candidates never imply a real collision or drive avoidance/damage. No pathfinding,
physics, terrain snapping or automatic displacement is added here. Host bounds
reject nonfinite/oversized inputs; malformed original inputs are not a parity claim.

## Identity and shared reports

Terrain-backed scenarios use `rsage-object-world-spatial-v1`: configuration adds
partition dimensions/cell size/template geometry, and state hashes positions,
orientations, geometry, dirty order, coverage, center cells and per-cell list order.
Last-update diagnostics are excluded from identity. This is a diagnostic checksum,
not original XferCRC. Object worlds without partition keep v3; frozen schema-1
probe and existing unattached object-world checksums remain unchanged.

CLI and viewer read `partition` and every-tick `tick_partition` from the same core.
`ranger-gameplay-terrain.json` exercises stock geometry/registration and unchanged
command behavior; its identity intentionally changes when partition is attached.
The viewer continues to render authoritative fixed positions. This step adds no
visible demo behavior and requires no new visual approval.

The single-result FASTER_GCO closest-object search now serves idle acquisition:
source radius buckets, COI deduplication, strict boundary distance and first
successful radius/tie ordering. Radius arithmetic is checked against five
extracted original configurations; iterator/priority sorting remains open.

## Verification

```bash
python3 tools/reference/partition.py --check
python3 tools/verify.py --component combat --profile artifacts/stock.json
python3 tools/verify.py --full --profile artifacts/stock.json
```

The C++ oracle extracts whole original coverage, capacity, coordinate and transform
predicate routines, with original Sin/Cos and x87 24-bit rounding. Its synthetic
initialization/COI harness supplies 744 cases, including rotated boxes, translated
extents, clipping, small-radius clamping, degenerate shapes and adjacent transform
thresholds. Generated vectors contain no installation content.

Synthetic lifecycle tests cover dirty upgrades, stale coverage, pair ordering,
collision-only updates, immobile objects, out-of-map transitions, duplicate
registration, unregister-before-update and cloning. Object tests change positions
headlessly and verify immediate range changes, deferred membership, checksum
identity, orientation, destruction and RNG isolation. Installed checks verify
Ranger geometry and partition cells, unchanged events/AI/RNG, trace/timing/benchmark
invariance and CLI/viewer per-tick reports without creating a window or GPU device.

Full headless acceptance passed all 20 outer steps in 70.0 seconds:
`artifacts/verification/20261011T174724Z-ee1a723e/summary.json`.
`ba557ef5` was the partition-only fixture identity; [physics](PHYSICS.md) now
extends it. All seven frozen legacy probes
and the three unattached object-world fixtures retain their previous checksums.
