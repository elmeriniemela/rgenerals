# Stock terrain preview

The first map checkpoint loads original installation content through the verified
read-only VFS. CLI inspection and graphical viewing use the same production
`rsage-assets::map` reader. Build from the repository root:

```bash
cargo build --release --locked
./target/release/rsage --json assets map --profile artifacts/stock.json \
  'maps/tournament desert/tournament desert.map'
```

The CLI reports archive provenance, profile fingerprint, compression, dimensions,
border, boundaries, height range, top-level chunk inventory and SHA-256 identities
of stored bytes, decoded bytes and height samples. It emits no proprietary sample
bytes. `assets list --profile artifacts/stock.json --prefix maps/` lists other
virtual paths; the same map arguments accept supported maps from that inventory.
`--timings` on the CLI measures profile mounting and map reading separately.

Terrain geometry uploads once. Each frame updates only the presentation camera
uniform and diagnostic overlay. Resize recreates the depth attachment. Camera,
lighting, mesh normals and wall time belong to the viewer, outside the simulation.
Any scenario with a map shows its terrain; controls are in [VIEWER](VIEWER.md).

## Format and evidence

The bounded reader handles raw `CkMp`, `EAR`/RefPack and `ZL1`–`ZL9` zlib containers,
then the original symbol table, top-level chunk headers and `HeightMapData`
versions 2–4. It preserves the original sample order, border and boundary data.
The display uses `MAP_XY_FACTOR = 10` world units per grid interval and
`MAP_HEIGHT_SCALE = 10/16`. It maps original XY ground coordinates onto GPU XZ,
subtracting the border offset; heights occupy GPU Y. Bounds reject malformed or
unsupported input before mesh allocation: stored/decoded data at most 64 MiB,
dimensions 2–4096, at most 4 Mi samples and 256 boundaries. Version 1's original
decimation path is unsupported. These rejection bounds are host constraints,
not a claim that the original parser safely rejected malformed files.

`tools/terrain.py` extracts the whole original `REF_decode` and
`WorldHeightMap::ParseHeightMapData` methods. Forty synthetic RefPack cases cover
four header forms, literal/back-reference forms, overlap, extended length and end
tails; three height cases cover versions 2–4. Source hashes and compiler flags
are committed with the vectors. Seismic services are stubbed; no stock executable
is involved.

```bash
python3 tools/terrain.py --check
RSAGE_PROFILE=artifacts/stock.json cargo test --profile checked -p rsage-scenario --test installed content::
```

The integration command requires installation content and a release CLI,
but no display. It passes actual installed RefPack bytes and height payloads
through the extracted original routines and compares decoded/sample hashes,
metadata and chunk inventory with the Rust CLI. Bytes stay in memory and are
never added to fixtures. This integration currently requires an EAR/RefPack map;
raw/zlib containers are covered by synthetic tests. Agents never open graphical previews.
The user can use the launch above to verify terrain visually.

Tournament Desert passes the installed-data check: 270 × 340
samples, border 35, height bytes 3–255, sample SHA-256
`6ee202903db4ef3cde9b9576636a587c7687f5da71ea5522d2e38bc283709e15`.
Historical preview evidence predates the headless-only workflow. Evidence is source-derived
and local integration, with no stock-executable or retail visual comparison.

## Stock base tiles

Map inspection now also loads `BlendTileData` versions 7–8. This preserves signed
16-bit tile/blend/cliff references, texture-class order, and version 7's short cliff
bitmask row. Unsupported versions, malformed references, missing textures, class
dimensions and atlas overflow fail explicitly. Blend/extra/cliff records are
validated and counted. Primary records feed the overlay below. Extra-blend
drawing and cliff UV replacement stay out of the base atlas.

Terrain names resolve through `Data/INI/Terrain.ini`. Original repeated Terrain
blocks reuse the named type and later Texture fields overwrite earlier fields.
Only this texture projection is loaded; terrain gameplay properties/default
inheritance are not added. `readTexClass` opens the exact `Art/Terrain/*.tga` file;
this path does not use the model loader's DDS preference or TGA orientation rules.
The terrain reader supports bounded 24/32-bit raw/RLE images with no palette or
image ID, reads stored rows verbatim, and rejects row-crossing RLE packets. The
original loader's mip-generation services are excluded.

Base texture classes use the literal `updateTileTexturePositions` normal-class
packing branch, including its inner-loop break quirk. Tiles are 64 × 64 pixels;
the atlas is 2048 pixels wide with eight-pixel class spacing and a power-of-two
height. The atlas combines `readTiles` scan order, class tile-row reversal and
per-tile scanline reversal, then wraps four-pixel class borders. It retains the
original A1R5G5B5 quantization and exposes a packed-pixel hash. Presentation expands
five-bit channels by bit replication into RGBA8 for upload; the original 16-bit
hardware sampling remains unverified. The viewer adds two box-filtered mips with
trilinear sampling; the four-pixel class borders keep one pixel at the last level, so
classes do not bleed. The original's exact mip generation is not ported.

`getUVForNdx` selects quarter tiles with the original low two index bits and
flipped V quadrant; the base `getUVForTileIndex` corner order is preserved.
`terrain_texture` reports file provenance/hashes, atlas identities, UV identity and
coverage without pixel arrays. Both hosts load the same atlas. The viewer's CPU
draw plan uses four vertices per cell to retain UV discontinuities; its UV hash
is computed from actual upload coordinates. Unflipped cells keep the accepted
diagonal, and flipped cells use the rotation in the next section. Normals are the
original central differences; lighting is described in the next section. Geometry and textures upload once; neither enters
simulation or its checksums. Maps without BlendTileData retain untextured preview.

`tools/terrain_tiles.py` extracts whole original `ParseBlendTileData`,
`updateTileTexturePositions`, `getUVForNdx`, `countTiles`, `readTiles`, and
`TerrainTextureClass::update` methods. The harness supplies image bytes, named
classes, fake texture memory and no-op mip/services; it opens no graphics device.
Synthetic parser/UV cases cover v7/v8, quadrants, class ordering, multiple
sizes. An RLE stored-row case and complete packed-atlas hash exercise orientation,
quantization and border copies independently of Rust. Truncation/reference tests
and Naga shader/vertex-layout validation also run without a device.

Installed Tournament Desert verification runs those routines on the actual map
and all 19 installed terrain images. Original class placements, every base-cell
UV, the entire packed atlas and RGBA expansion match the Rust reports. The atlas
is 2048 × 1024; packed SHA-256:
`e9e203c8419930f9e85eb79b21de5068a2c36f5ec3dac482996c03b32d08a8cd`.
The map contains 18,580 primary-blend references, 463 extra-blend references and
zero cliff-UV references. Counts include the stored final sample row/column;
rendering uses the cell grid. Evidence is source-derived/local integration, not
GPU or stock-executable verification. User visual-review state: [UAT](UAT.md).

```bash
python3 tools/terrain_tiles.py --check
RSAGE_PROFILE=artifacts/stock.json cargo test --profile checked -p rsage-scenario --test installed content::
```

## Primary blend overlays

`ParseBlendTileData` keeps each primary record at its original width: blend
tile, horizontal, vertical and diagonal flags, inverted and long-diagonal bits,
and custom-edge class. Stock `Use3WayTerrainBlends` is 1, so `FLIPPED_MASK`
remains on the inverted byte. `getAlphaUVData` writes corner alpha and takes
second-tile UVs from the base `getUVForTileIndex` branch. Stock
`AdjustCliffTextures` is off, so cliff height stretch and cliff UV replacement
do not run. A custom edge clears alpha and the flip; the cell still stores the
blend-tile UVs and draws the base tile only. Extra-blend drawing is not ported.

When `FLIP_TRIANGLES` requests a flip, the four vertices rotate in the
`HeightMap.cpp` order. Position, normal, base UV, blend UV and alpha stay
together. Other cells keep the current diagonal. That diagonal matches the
original flipped diagonal; the original index buffer is still open, so a
diagonal blend does not yet sit on the original world edge.

One draw samples the base atlas twice and mixes
`base * (1 - alpha) + blend * alpha`, the effective result of
`TerrainShader2Stage` passes 0 and 1. Alpha 0 shows the base tile. Stage 0
modulates the texture by the vertex light of `doTheLight`: the first terrain light's
ambient plus each of the three terrain lights' diffuse times the clamped N·L, clamped
per channel. The lights are the map's `GlobalLighting` chunk at its TimeOfDay
(`ParseLightingDataChunk`, versions 1–3; Tournament Desert is a version-3 MORNING
map, pinned by `content::map_global_lighting_decodes`). Models use the chunk's object
lights the same way, per pixel. Maps without the chunk keep the earlier diagnostic
light. As in D3D8, texels times light reach a non-sRGB swapchain without gamma
encoding. Point lights, water depth fade, clouds and the macro noise pass stay out. Upload hashes use
the rotated corner order. Scenario checksums do not include this mesh.

The tile oracle now runs `getAlphaUVData` with the base UV branch stubbed and
cliff height rejected if reached. The added synthetic case covers horizontal,
vertical, both diagonals, the long diagonal, the flip bit and a custom edge.
Installed Tournament Desert matches post-flip base UVs, blend UVs and corner
alpha on every render cell: 4,058 flipped cells and 0 custom-edge cells. Stored
references remain 18,580 primary, 463 extra and 0 cliff, including the final
sample row and column. The packed atlas hash is unchanged:
`e9e203c8419930f9e85eb79b21de5068a2c36f5ec3dac482996c03b32d08a8cd`.
Evidence is source-derived and local integration, not GPU or stock-executable
verification. User visual-review state: [UAT](UAT.md).

## Remaining scope

Custom blend edges, extra-blend drawing, cliff UV adjustment/triangulation, the
original unflipped triangle order, point lights, the macro noise texture, water,
objects/props and complete map semantics remain open.
No terrain interpolation, collision, movement or LOS queries enter gameplay.
The existing textured/animated Ranger and shared-core combat demos remain available;
[MODELS](MODELS.md) and [OBJECTS](OBJECTS.md) own their respective boundaries.

## Map world chunks

The map reader also decodes the chunks that place the world, as bounded readers of the
original formats: ObjectsList v1–3 (`WorldHeightMap::ParseObjectData`: position,
angle, flags, template name and `readDict` properties; v≤2 forces Z to 0 and objects
outside the original Z range are dropped), SidesList v1–3 (side Dicts, build lists
with version-3 fields and Z forced to 0, team Dicts; nested PlayerScriptsList bytes
are counted, scripts are not loaded), WaypointsList v1 links and the WorldInfo Dict.
Dict keys resolve through the map's symbol table; all five value types are kept.

```bash
target/release/rsage --json assets map --profile artifacts/stock.json \
  'maps/tournament desert/tournament desert.map'   # summary.world inventory
```

Tournament Desert lists 784 objects (28 waypoints, 20 links), 14 sides and 14 teams.
140 of 150 installed maps decode; the rest stop at existing terrain-texture limits.
Synthetic tests cover every Dict type, duplicate keys, versions, the Z filter,
build lists, truncation and trailing data. Spawning: [OBJECTS](OBJECTS.md#map-objects).

## Logical ground terrain provider

PLAN step 4's terrain-query prerequisite is implemented in `sim/src/terrain.rs`.
It owns immutable heights, packed cliff flags, boundaries and query arithmetic;
`scenario/src/terrain.rs` loads stock map bytes and passes plain data to the core.
The loader decodes HeightMapData and BlendTileData without loading atlas images.
Graphics, asset I/O and diagnostics remain outside the simulation.

### Original behavior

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

### Object worlds and host reports

An optional schema-2 `terrain` setup names `map` and `active_boundary` (default 0).
Hosts prepare it before object construction. Immutable terrain identity enters
the world's configuration checksum; absent terrain leaves existing CRCs unchanged.
World clones share terrain allocations. Queries consume no RNG and do not snap
positions, alter attacks or move objects. Movement and weapon LOS must bind this
provider through their original source paths in the next subsystem task.

The CLI emits `terrain` and `tick_terrain` reports for every
terrain scenario: ground samples at object XY and terrain-only LOS between active
attack targets. Reports do not affect simulation checksums.

```bash
target/release/rsage --json assets terrain --profile artifacts/stock.json \
  'maps/tournament desert/tournament desert.map' --point 950 1350 \
  --ray 950 1350 200 1061.5 1350 200
```

### Evidence

`tools/gameplay_terrain.py` extracts whole original query/extent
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
all source generators and installed suites, at that checkpoint (2026-10-11).
[Partition attachment](PARTITION.md) now extends that fixture and its checksum schema.
