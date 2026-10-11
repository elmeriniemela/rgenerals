# Next task: Terrain primary blend overlays

## Outcome

Show Tournament Desert's original primary terrain blends on the existing base
atlas in terrain, model and combat demos. Keep base-tile mapping and current
demo modes. First deliver primary-blend corner alpha, second-tile UVs and the
enabled triangle flip. Custom blend edges, extra/3-way drawing, cliff UV
stretch, water and props stay explicit exclusions. Full map/gameplay parity
stays open.

## Visual review

Base terrain textures await visual review. Agents must not launch demos:

```bash
python3 tools/demo.py terrain
python3 tools/demo.py model
python3 tools/demo.py combat --scenario scenarios/ranger-object-world.json --paused
```

WASD pans, Q/E or left drag orbits, the wheel zooms, and R resets. Ground should
use installed base tiles; blend seams, cliffs, water and props are outside this
checkpoint. Space starts/pauses combat, Right arrow steps, R restarts. The prior
per-actor rifle preview, object-world animation and paused-start fix were
accepted. `--idle-only` and `--base-pose` remain available.

## First reads

- [TERRAIN](TERRAIN.md) stock base tiles; [SOURCE_INDEX](SOURCE_INDEX.md); D20.
- `WorldHeightMap.cpp`: `getAlphaUVData`, `getUVForTileIndex`, and the blend
  record fields in `ParseBlendTileData`. `HeightMap.h`: `FLIP_TRIANGLES`.
  Trace the vertex-alpha and flip path in `HeightMap.cpp`.
- `GlobalData.cpp`: `Use3WayTerrainBlends` default is 1. Do not strip blend flags.
- `crates/rsage-assets/src/map/tiles.rs`; viewer terrain plan and `terrain.wgsl`.
- `tools/reference/terrain_tiles.py`, `tools/check_terrain.py`, `tools/check_viewer.py`.

## Required behavior

1. Retain primary blend records: blend index, horiz/vert/diagonal flags,
   inverted and long-diagonal bits, and custom-edge class. Use original widths.
   Stock leaves 3-way flags intact; extra-blend drawing is still excluded.
2. For a primary blend with no custom edge, take second-tile UVs from the base
   `getUVForTileIndex` branch and corner alpha from `getAlphaUVData`. Do not
   apply cliff height stretch or cliff UV replacement.
3. When `FLIP_TRIANGLES` requests a flip, rotate that cell's four vertices as
   `HeightMap.cpp` does. Leave other cells on the current diagonal.
4. Blend the two base-atlas samples by those alphas in one shared draw plan.
   Keep graphics and simulation independent. Preserve unit materials, poses,
   camera controls and scenario checksums. Report excluded layers explicitly.

## Acceptance

- Synthetic/source-derived alpha, UV and flip checks pass headlessly.
- CLI and headless viewer expose matching blend identities, alpha/UV/flip
  metadata, and explicit edge/extra/cliff exclusions.
- All seven legacy scenario checksums stay unchanged; preserve the object
  scenario and per-tick diagram/shared-idle/rifle comparisons.
- `python3 tools/verify.py --full --profile artifacts/stock.json` passes.
- Give user terrain/model/combat commands for visual review; update TERRAIN,
  affected parity/source mappings and this brief. No agent GPU/window checks.

## Follow-up

Custom blend-edge atlas, extra blends and cliff UV/triangulation follow this
primary overlay. Continue normal attack/LOS/movement and object lifecycle work
alongside presentation. Keep cumulative demos visible.
