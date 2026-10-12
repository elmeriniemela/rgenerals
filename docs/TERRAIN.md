# Stock terrain preview

The first map checkpoint loads original installation content through the verified
read-only VFS. CLI inspection and graphical viewing use the same production
`rsage-assets::map` reader. Build from the repository root:

```bash
RUSTUP_TOOLCHAIN=stable cargo build --release --locked
./target/release/rsage --json assets map --profile artifacts/stock.json \
  'maps/tournament desert/tournament desert.map'
./target/release/rsage-viewer --profile artifacts/stock.json \
  --map 'maps/tournament desert/tournament desert.map'
```

The CLI reports archive provenance, profile fingerprint, compression, dimensions,
border, boundaries, height range, top-level chunk inventory and SHA-256 identities
of stored bytes, decoded bytes and height samples. It emits no proprietary sample
bytes. `assets list --profile artifacts/stock.json --prefix maps/` lists other
virtual paths; the same map arguments accept supported maps from that inventory.
`--timings` on the CLI measures profile mounting and map reading separately.

| Viewer control | Action |
|---|---|
| WASD / right mouse drag | Pan |
| Q/E / left mouse drag | Orbit; drag also changes elevation |
| Mouse wheel | Zoom |
| R | Reset camera |
| Escape / close window | Exit |

Terrain geometry uploads once. Each frame updates only the presentation camera
uniform and diagnostic overlay. Resize recreates the depth attachment. Camera,
lighting, mesh normals and wall time belong to the viewer, outside the simulation.
Scenario playback remains available through its existing positional argument;
`--map` selects a separate inspection mode and cannot be combined with a scenario.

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

`tools/reference/terrain.py` extracts the whole original `REF_decode` and
`WorldHeightMap::ParseHeightMapData` methods. Forty synthetic RefPack cases cover
four header forms, literal/back-reference forms, overlap, extended length and end
tails; three height cases cover versions 2–4. Source hashes and compiler flags
are committed with the vectors. Seismic services are stubbed; no stock executable
is involved.

```bash
bash tools/check.sh
python3 tools/reference/terrain.py --check
python3 tools/check_terrain.py --profile artifacts/stock.json \
  > artifacts/terrain-parity.json
```

The integration command requires installation content and a release CLI,
but no display. It passes actual installed RefPack bytes and height payloads
through the extracted original routines and compares decoded/sample hashes,
metadata and chunk inventory with the Rust CLI. Bytes stay in memory and are
never added to fixtures. This integration currently requires an EAR/RefPack map;
raw/zlib containers are covered by synthetic tests. CLI/viewer metadata is compared
headlessly by `tools/check_viewer.py`; agents never open graphical previews.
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
hardware sampling, mip selection and full lighting remain unverified.

`getUVForNdx` selects quarter tiles with the original low two index bits and
flipped V quadrant; the base `getUVForTileIndex` corner order is preserved.
`terrain_texture` reports file provenance/hashes, atlas identities, UV identity and
coverage without pixel arrays. Both hosts load the same atlas. The viewer's CPU
draw plan uses four vertices per cell to retain UV discontinuities; its UV hash
is computed from actual upload coordinates. Unflipped cells keep the accepted
diagonal, and flipped cells use the rotation in the next section. Diagnostic
normals/lighting remain. Geometry and textures upload once; neither enters
simulation or its checksums. Maps without BlendTileData retain untextured preview.

`tools/reference/terrain_tiles.py` extracts whole original `ParseBlendTileData`,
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
GPU or stock-executable verification. User visual-review state: [NEXT](NEXT.md).

```bash
python3 tools/reference/terrain_tiles.py --check
python3 tools/check_terrain.py --profile artifacts/stock.json
python3 tools/demo.py terrain
python3 tools/demo.py model
python3 tools/demo.py combat --scenario scenarios/ranger-object-world.json --paused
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
`TerrainShader2Stage` passes 0 and 1. Alpha 0 shows the base tile. Diagnostic
lighting and the top mip remain; clouds and noise stay out. Upload hashes use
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
verification. User visual review is pending in [NEXT](NEXT.md).

## Remaining scope

Custom blend edges, extra-blend drawing, cliff UV adjustment/triangulation, the
original unflipped triangle order, original lighting/mipmaps, water,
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
