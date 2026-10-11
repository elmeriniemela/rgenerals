# Next task: Original terrain triangle order

## Outcome

Put primary blend edges on the original terrain diagonals in the terrain, model
and combat demos. Keep the current primary-blend alpha, second-tile UVs and
vertex rotation. Change the unflipped index order to the original
`HeightMap.cpp` pattern. Custom blend edges, extra blends, cliff UV, water and
props stay excluded. Full map and gameplay parity stays open.

## Visual review

Primary blends on the accepted base textures await visual review. Agents must
not launch demos:

```bash
python3 tools/demo.py terrain
python3 tools/demo.py model
python3 tools/demo.py combat --scenario scenarios/ranger-object-world.json --paused
```

WASD pans, Q/E or left drag orbits, the wheel zooms, and R resets. Ground should
show installed base tiles plus primary blend seams. Unflipped cells still use
the previous diagonal, so some blend edges will not match the original until
this task lands. Custom edges, extra blends, cliffs, water and props are
outside this checkpoint. Space starts/pauses combat, Right arrow steps, and R
restarts. `--idle-only` and `--base-pose` remain available. The base-texture
checkpoint was accepted before this overlay.

## First reads

- [TERRAIN](TERRAIN.md) primary blend overlays; [SOURCE_INDEX](SOURCE_INDEX.md); D20 and D21.
- `HeightMap.cpp` index fill, and the `FLIP_TRIANGLES` vertex rotation already ported.
- `crates/rsage-viewer/src/terrain.rs` `prepare` index order.

## Required behavior

1. Unflipped cells use the original triangles `(0, 2, 3)` and `(0, 1, 2)`.
2. Keep the four-vertex rotation when a flip is requested, so flipped cells
   land on the other diagonal.
3. Leave alpha, second-tile UVs, base mapping, camera controls, unit materials
   and scenario checksums unchanged.
4. Keep reporting custom edges, extra blends and cliff UV as excluded.

## Acceptance

- Headless index-order checks agree with the original buffer for both flip states.
- Say which upload hashes move because vertex slot order changed, and which stay.
- All seven legacy scenario checksums stay unchanged; preserve the object
  scenario and per-tick diagram, shared-idle and rifle comparisons.
- `python3 tools/verify.py --full --profile artifacts/stock.json` passes.
- Give the user the terrain, model and combat commands for visual review.
  Update TERRAIN, affected parity/source mappings and this brief. No agent
  GPU or window checks.

## Follow-up

Custom blend-edge atlas, extra blends and cliff UV follow the diagonal fix.
Continue attack, line of sight, movement and object lifecycle work alongside
presentation. Keep the cumulative demos visible.
