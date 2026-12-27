# Terrain and maps

`rgenerals-assets::map` reads stock maps (height map, blend tiles, ObjectsList, sides,
waypoints, polygon triggers, lighting) for the CLI (`assets map`) and the game client.
The game client draws terrain, water, rivers, skyboxes, trees, roads, bridges and props
as the original W3D terrain classes do; gameplay uses only the
[logical ground terrain](#logical-ground-terrain-provider). Evidence: synthetic reader
tests, source-derived ports and stock-data preparation tests on every stock map
(local).

## Format and evidence

HeightMapData versions 2–4 with bounded dimensions and boundaries; BlendTileData 7–8.

## Stock base tiles

Tiles, texture classes and atlases follow `WorldHeightMap`.

## Primary blend overlays

`ParseBlendTileData` blends, with cliff UV adjustment.

### Cliff UV adjustment

`m_adjustCliffTextures` from GameData.

### Static map lights

Map light objects light the terrain and objects.

### Dynamic light pulses

`LightPulse` FX nuggets add timed lights.

### Scorch marks

`TerrainScorch` FX nuggets add scorch decals split on the terrain's flip diagonals.

## Extra blend overlays

Extra alpha UV data from the map.

## Macro noise

UseLightMap macro texture.

## Cloud shadows

UseCloudMap scrolling cloud shadows.

## Trees and bushes

W3DTreeDraw objects go to the tree buffer: sway, topple, burning and decal shadows;
construction removes trees under its footprint.

## Roads

`W3DRoadBuffer::loadRoads` builds road segments, curves and joins.

## Tread tracks

TrackMarks drawables lay tread and tire marks, on bridge decks too. A drawable that
finds all MaxTerrainTracks in use gets its marks at its next model state change after
one frees.

## Standing water and map props

Standing-water polygons and map props draw as the original.

### Rivers, map.ini water and skyboxes

River triggers draw through `drawRiverWater`; map.ini water settings and skyboxes apply.

### Shore waves

`WaterTracksRenderSystem` loads the `.wak` shore waves beside the map; they draw with a
depth offset standing in for D3DRS_ZBIAS 8 (eight 16-bit depth units).

## Bridges

Road bridges (BRIDGE_POINT pairs) and landmark bridges with pathfinding layers; landmark
bridges and towers take damage, fall to rubble and play BridgeDieFX/OCL.

## Trains

`RailroadBehavior` runs locomotives and cars along the map's track.

## Walls

WALK_ON_TOP_OF_WALL pieces form the shared wall layer.

## Remaining scope

Every stock map decodes and draws its terrain, water, rivers and road bridges.
`skirmish::map_backlogs` lists what loading each official map with two AIs reaches
unported; `skirmish::map_match_backlogs` plays each map with two Medium AIs for 48,000
frames (ignored by default, [WORKFLOW](WORKFLOW.md#verification)); both lists are empty.
`skirmish::mission_backlogs` does the same for every Campaign.ini mission. The
animated water grid is unreachable on Zero Hour maps (only NVidiaDemo, CHI03, GLA01
and USA06 enable it), and stock GameData uses WaterType 0.

## Map world chunks

ObjectsList v1–3, sides, teams, waypoints and polygon triggers are bounded readers of
the original formats.

## Logical ground terrain provider

`sim/src/terrain.rs` ports `getHeightMapHeight`, ground normals, cliff flags, active and
maximum pathfind extents and line of sight; a schema-2 `terrain` names `map` and
`active_boundary`.

## Not ported

- View-frustum culling of props and shared-instance models, the terrain's view-window
  culling, non-mesh HLOD bounding subobjects (draw cost only).
- Skipping hidden drawables in tree sway; topple options other than
  W3D_TOPPLE_OPTIONS_NONE (crushers, the only caller of the buffer's
  `applyTopplingForce`, pass none) and HLOD bone Z offsets under non-unit Scale. Trees draw in
  map order, as the original's compiled-out `W3DTreeBuffer::sort` leaves them.
- Dynamically lit road retessellation (compiled out) and road view culling.
- Track-mark culling; the MakeTrackMarks toggle exists only as the debug-build
  MSG_META_DEMO_TOGGLE_TRACKMARKS.
- GenericBridge objects for road bridges (immortal in stock play); bridge repair and
  scaffolds (unreachable: `canRepairObject` refuses bridges); Roads.ini damage and
  repair transition sounds, FX and OCLs (no stock entry has any).
- Rebuilding a train's track after loading a save (the track is saved instead).
