# Fixed-position Ranger range probe

`positioned_weapon_range_probe_v1` adds two fixed authoritative XYZ positions and
original 2D boundary-distance/range queries to the weapon/body test driver.
It is **source-derived**, with stock-data integration, not stock-executable
verification or complete original attack AI. Earlier weapon/body, attack-state
and scheduler scopes/checksums remain unchanged.

## Run headlessly

```bash
./target/release/rsage --json sim run --profile artifacts/stock.json \
  scenarios/ranger-range-boundary.json --trace
python3 tools/check_combat.py --profile artifacts/stock.json
python3 tools/check_viewer.py --profile artifacts/stock.json
python3 tools/reference/geometry.py --check
```

The supplied `ranger-range-inside`, `ranger-range-boundary` and
`ranger-range-outside` scenarios differ only in the second actor's X coordinate
and expected outcomes. Inside/boundary produce the weapon/body trace: 36 shots,
target health zero at tick 303. Outside produces no shots and retains health 180.
They deliberately do not use the aim/fire machine or sleepy scheduler: the fixture
attempts weapon fire repeatedly, gated by the ported range predicate. Movement,
approach/chase, LOS, normal commands, target legality and death callbacks are open.

The stock projection reads Ranger `Geometry = CYLINDER`, `GeometryMajorRadius = 7`,
`AttackRange = 100` and original default `MinimumAttackRange = 0`. Other shapes or
unsupported weapon fields fail rather than silently approximating them. Radius
comes from `GeometryInfo::calcBoundingStuff`'s cylinder assignment. No W3D bounds,
terrain samples or viewer coordinates supply gameplay geometry.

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
X origin 950, the target boundary is X 1061.5. Inside/outside use the adjacent
representable f32 target coordinates (1061.4998779296875 / 1061.5001220703125).
The isolated oracle also tests smaller synthetic radii and minimum ranges.

Scenario positions bind by actor ID, independent of list order. They are immutable
within this scope and hashed as f32 bits into configuration identity. A new scope
requires one unique position per actor and range definitions; older scopes reject
these extensions. Coordinates must be finite and within +/-100000, with finite,
nonnegative bounded radii/ranges and minimum <= maximum. These are explicit host
constraints, not original malformed-input parity. Queries draw no random numbers.

## Evidence and user visual check

The generator extracts five original methods/functions: the 2D distance routine,
object/object distance wrapper, template maximum/minimum queries and object/object
Weapon predicate. Harness objects supply explicit radii and neutral bonuses;
bridge/contact/structure paths are excluded and abort if called. Source hashes
include `AIPathfind.h`; 29 synthetic cases compare distance/vector f32 bits and
range decisions, including overlap, diagonal vectors, elevation independence,
minimum/maximum boundaries, signed zero, clamping and authored stock coordinates.

Rust integration tests cover attempt gating, position identity, ID binding,
unsupported inputs and unchanged RNG. Headless viewer preparation compares every
tick and final positions/range reports against the CLI across all seven probes.
New fractional report fields serialize directly as f32 rather than through a
widening JSON value. These checks create no window or GPU device.

The user accepted the fixed-position range view. Commands to revisit it:

```bash
python3 tools/demo.py combat --scenario scenarios/ranger-range-boundary.json --paused
python3 tools/demo.py combat --scenario scenarios/ranger-range-outside.json --paused
```

Space plays; Right steps; R restarts; C resets the camera. Both show IN/OUT OF RANGE
and edge distance/effective maximum. The models use authoritative XY and relative
Z with a common presentation height offset to put the diagnostic scene near stock
terrain. That offset never enters simulation and is not terrain collision. The
old probes retain labeled display-only placement. Ranger textures and explicit idle animation are now implemented;
see [MODELS](MODELS.md) for their separate verification boundary. Original combat
animation-state selection and full stock visual parity remain open.
