# Weapon range geometry

Attack range checks use the original 2D boundary-distance and range predicates
below, for every object-world attacker ([PARTITION](PARTITION.md) owns positions).
The schema-1 fixed-position range probes were removed (D33).

## Original semantics

`Weapon.cpp` defines both `ATTACK_RANGE_IS_2D` and `RATIONALIZE_ATTACK_RANGE`.
The latter subtracts one quarter of a 10-unit pathfind cell from maximum and
minimum ranges, then clamps negative results to zero. RANGE bonuses are explicitly
neutral. The effective stock maximum is 97.5, minimum zero.

`PartitionManager::distCalcProc_BoundaryAndBoundary_2D` subtracts XY positions,
forms the squared center distance, takes `sqrtf`, subtracts the sum of bounding
circle radii and clamps overlapping edges to distance zero. It also scales the
XY direction by the edge-to-center distance ratio; Z is zero even when positions
have different elevations. Preserve those operations instead of replacing the
query with a center-distance comparison. The weapon rejects values below minimum
squared range and accepts values equal to maximum squared range.

Thus the stock center-distance boundary is **111.5 = 97.5 + 7 + 7**. At the authored
X origin 950, the target boundary is X 1061.5.
The isolated oracle also tests smaller synthetic radii and minimum ranges.

## Evidence

The generator extracts five original methods/functions: the 2D distance routine,
object/object distance wrapper, template maximum/minimum queries and object/object
Weapon predicate. Harness objects supply explicit radii and neutral bonuses;
bridge/contact/structure paths are excluded and abort if called. Source hashes
include `AIPathfind.h`; 29 synthetic cases compare distance/vector f32 bits and
range decisions, including overlap, diagonal vectors, elevation independence,
minimum/maximum boundaries, signed zero, clamping and authored stock coordinates.

`rsage-sim`'s `geometry` test compares those vectors; run
`python3 tools/reference/geometry.py --check` to regenerate them.
