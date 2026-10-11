# Logical ground terrain provider

PLAN step 4's terrain-query prerequisite is implemented in `sim/src/terrain.rs`.
It owns immutable heights, packed cliff flags, boundaries and query arithmetic;
`scenario/src/terrain.rs` loads stock map bytes and passes plain data to the core.
The loader decodes HeightMapData and BlendTileData without loading atlas images.
Graphics, asset I/O and diagnostics remain outside the simulation.

## Original behavior

The implemented methods are `BaseHeightMapRenderObjClass::getHeightMapHeight`,
`getMaxCellHeight`, `isCliffCell` and the enabled Bresenham `isClearLineOfSight`,
plus `WorldHeightMap::getCliffState` and W3DTerrainLogic's extent methods.
At initial load the logical heightmap and the visual map contain the same bytes.
Terrain deformation, separate modified logical/visual copies and bridge layers
are not implemented.

Height sampling floors `coordinate * 0.1f`, adds the map border, selects the
triangle with `fy > fx` and uses the original operation order. The outer rows
clip to the nearest sample and return an up normal. Normal smoothing retains
X3's repeated `d6-d0` delta. Normalization ports the Win32/x86 WWMath inverse
square root instruction arithmetic under 24-bit x87 precision, rather than the
non-Windows fallback. Cliff and maximum-cell queries instead truncate
`coordinate / 10.0f` and clamp to a cell. These are deliberately different rules.

Cliffs use the saved gameplay bitfield, independently of texture cliff indices,
triangle flips and height-derived guesses. BlendTileData v7's short saved row is
copied into the corrected stride with zero padding; v8 uses the corrected row.
Water, surface types, dynamic cliffs and Pathfinder passability are not supplied.

Terrain LOS visits Bresenham cells, compares maximum corner height against
`z + 0.5f`, includes the start and excludes the endpoint. Same-cell rays succeed
without sampling; rays starting off-map also succeed. An upward ray can stop at
the map maximum. This terrain-only test does not include objects, bridges or
weapon-specific line-of-sight rules.

Active extents use the selected boundary; maximum pathfind extents take the
per-axis maximum across boundaries. Border-inclusive extents use sample counts
and write XY only, preserving the original extra row/column convention. Empty
boundary lists give a zero XY extent. Host validation bounds dimensions,
boundaries and finite query coordinates; malformed-input runtime parity is not
claimed.

## Object worlds and host reports

An optional schema-2 `terrain` setup names `map` and `active_boundary` (default 0).
Hosts prepare it before object construction. Immutable terrain identity enters
the world's configuration checksum; absent terrain leaves existing CRCs unchanged.
World clones share terrain allocations. Queries consume no RNG and do not snap
positions, alter attacks or move objects. Movement and weapon LOS must bind this
provider through their original source paths in the next subsystem task.

`ranger-gameplay-terrain.json` attaches Tournament Desert to the command fixture.
CLI and headless viewer emit matching `terrain` and `tick_terrain` reports:
ground samples at object XY and terrain-only LOS between active attack targets.
The z coordinates in this fixture remain its explicit setup values. Reports do
not affect simulation checksums. Existing presentation still uses its own map
preparation and diagnostic ground placement.

```bash
target/release/rsage --json assets terrain --profile artifacts/stock.json \
  'maps/tournament desert/tournament desert.map' --point 950 1350 \
  --ray 950 1350 200 1061.5 1350 200
target/release/rsage --json sim run --profile artifacts/stock.json \
  scenarios/ranger-gameplay-terrain.json --trace
```

## Evidence

`tools/reference/gameplay_terrain.py` extracts whole original query/extent
methods and the x86 inverse-square-root floating instruction body. Sixteen
synthetic flat/ramp/ridge/irregular maps cover 624 points and 624 rays, including small
maps, negative coordinates, border clipping, triangle equality and LOS quirks.
Tests compare height/normal/max-height f32 bits, cliff decisions and extents.
Packed cliff row parsing is tested independently of the query implementation.
World tests cover immutable identity, cloning and unchanged creation RNG/positions.

Installed-map checks pass actual decoded stock heights and original-parser cliff
flags to the query oracle in memory, comparing CLI samples and rays. No stock
bytes enter committed fixtures. Evidence is synthetic/source-derived plus local
integration, not stock-executable verification or complete terrain/gameplay parity.

Full headless acceptance passed all 19 outer steps, including debug/release tests,
all source generators and installed suites:
`artifacts/verification/20261011T172815Z-2afade01/summary.json`. Eleven scenarios
cover 31 CLI/viewer presentation runs. Existing probe and object-world checksums
remain unchanged; `3ea8a2ed` was the terrain-only fixture identity.
[Partition attachment](PARTITION.md) now extends that fixture and its checksum schema.
