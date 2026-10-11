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
python3 tools/check_terrain.py --profile artifacts/stock.json --viewer \
  > artifacts/terrain-viewer-parity.json
```

The first integration command requires installation content and a release CLI,
but no display. It passes actual installed RefPack bytes and height payloads
through the extracted original routines and compares decoded/sample hashes,
metadata and chunk inventory with the Rust CLI. Bytes stay in memory and are
never added to fixtures. This integration currently requires an EAR/RefPack map;
raw/zlib containers are covered by synthetic tests. The second command also needs
a graphical desktop/Vulkan driver: it renders 30 frames while changing orbit,
pan and zoom, then compares the viewer's complete loaded-map metadata with CLI
output. Closing before completion returns failure. This checks data agreement
and successful GPU presentation; it cannot establish visual fidelity by itself.

Tournament Desert locally passes both checks on Intel Graphics (MTL): 270 × 340
samples, border 35, height bytes 3–255, sample SHA-256
`6ee202903db4ef3cde9b9576636a587c7687f5da71ea5522d2e38bc283709e15`.
Its terrain preview has also been visually inspected. Evidence is source-derived
and local integration, with no stock-executable or retail visual comparison.

## Remaining scope

The mesh has diagnostic shading and fixed triangle diagonals. Original blend/tile
and cliff-dependent triangulation, textures, lighting, water, objects, props,
waypoints, scripts and units are not implemented; other top-level chunks are only
inventoried/skipped. No terrain interpolation, collision, movement, range or LOS
queries are added to gameplay by this preview. The combat diagram retains its
existing checksums and does not invent authoritative map positions.

The [stock Ranger base-pose preview](MODELS.md) now adds an actual W3D mesh and
hierarchy with `--model`. Next drive real model instances from the shared-core combat events
and add textures/animation as their readers arrive. Keep every supported scenario
verifiable in the CLI and viewer as authoritative geometry develops.
