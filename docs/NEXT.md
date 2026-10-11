# Next task: Stock terrain base textures

## Outcome

Make Tournament Desert's ground use its installed terrain textures in terrain,
model and combat demos. Retain the headless scenario/pose comparisons and all
current demo modes. First deliver original base-tile references and UV mapping;
blend layers, cliffs, shadows, water and props need explicit coverage boundaries.
Avoid guessed mappings or substitute textures. Full map/gameplay parity stays open.

## Visual review

Per-actor Ranger rifle-fire preview is ready for user review. Prior combat, range,
textured and shared-idle demos were accepted. Agents must not run these launches:

```bash
python3 tools/demo.py combat --paused
python3 tools/demo.py combat --scenario scenarios/ranger-range-boundary.json --paused
python3 tools/demo.py combat --scenario scenarios/ranger-range-outside.json --paused
python3 tools/demo.py combat --idle-only --paused
```

Space starts/pauses, Right arrow steps, R restarts. In the boundary probe only the attacking
Ranger should use the rifle clip; outside range both remain idle. Death remains
gray/idle. The shot-event timeout is a preview choice, not original condition
matching. [MODELS](MODELS.md#per-actor-rifle-fire-preview) owns scope and evidence.

## First reads

- [TERRAIN](TERRAIN.md), [SOURCE_INDEX](SOURCE_INDEX.md) terrain entries; D10/D15.
- Original `WorldHeightMap.cpp`: `ParseBlendTileData`, `readTexClass`,
  `updateTileTexturePositions`; trace their terrain texture/UV renderer consumers.
- `crates/rsage-assets/src/map.rs`: current chunk inventory and height data.
- `crates/rsage-assets/src/{w3d,texture}.rs`: existing material/image decoding.
- `crates/rsage-viewer/src/{terrain,model}.rs`, terrain shader and draw bindings.
- `tools/check_terrain.py`, `tools/reference/terrain.py`, `tools/check_viewer.py`.

## Required behavior

1. Inventory installed BlendTileData version, tile/class indices and texture names
   through VFS. Port original widths, ordering and mapping arithmetic literally.
2. Resolve original texture paths and decode only supported image branches; report
   unsupported references explicitly. Keep stock bytes out of fixtures/releases.
3. Verify base-tile UV/index selection against original routines before rendering.
   Separate base mapping from unimplemented blend/cliff layers in metadata and docs.
4. Share map/texture preparation between inspection and demo hosts; keep graphics,
   gameplay terrain queries and simulation independent. Preserve unit materials,
   per-actor pose regions, camera controls and current scenario checksums.

## Acceptance

- Synthetic/source-derived mapping and installed texture/index checks pass headlessly.
- CLI and headless viewer expose matching texture identities, UV/draw metadata and
  bounds; unsupported blend/cliff coverage is explicit.
- All seven scenario checksums and diagram/shared-idle/rifle traces stay unchanged.
- `python3 tools/verify.py --full --profile artifacts/stock.json` passes.
- Give user terrain/model/combat commands for visual review; update TERRAIN,
  affected parity/source mappings and this brief. No agent GPU/window checks.

## Follow-up

Extend original terrain blending/cliffs and presentation effects alongside normal
attack/LOS/movement and object lifecycle work. Keep cumulative demos visible as
requested; no decision to postpone visuals until full gameplay was made.
