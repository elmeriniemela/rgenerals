# Next task: Stock terrain base textures

## Outcome

Make Tournament Desert's ground use its installed terrain textures in terrain,
model and combat demos. Retain the headless scenario/pose comparisons and all
current demo modes. First deliver original base-tile references and UV mapping;
blend layers, cliffs, shadows, water and props need explicit coverage boundaries.
Avoid guessed mappings or substitute textures. Full map/gameplay parity stays open.

## Visual review

The prior per-actor rifle preview was accepted. Object-world condition-driven
animation awaits visual review after fixing the reported paused-start HUD crash.
Headless checks now cover tick zero and restart; agents must not launch it:

```bash
python3 tools/demo.py combat --scenario scenarios/ranger-object-world.json --paused
```

Space starts/pauses, Right arrow steps, R restarts. Three Rangers should appear;
only the attacking Ranger uses the rifle loop, including through reload. The
third stays idle. Health-zero gray/idle remains diagnostic. [OBJECTS](OBJECTS.md)
owns the scenario's partial AI/module/condition scope. Existing legacy demos remain
available; `--idle-only` selects shared idle, `--base-pose` selects static units.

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
- All seven legacy scenario checksums stay unchanged; preserve the object scenario
  and per-tick diagram/shared-idle/rifle CLI/viewer comparisons.
- `python3 tools/verify.py --full --profile artifacts/stock.json` passes.
- Give user terrain/model/combat commands for visual review; update TERRAIN,
  affected parity/source mappings and this brief. No agent GPU/window checks.

## Follow-up

Extend original terrain blending/cliffs and presentation effects alongside normal
attack/LOS/movement and object lifecycle work. Keep cumulative demos visible as
requested; no decision to postpone visuals until full gameplay was made.
