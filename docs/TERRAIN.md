# Stock terrain preview

The first map checkpoint loads original installation content through the verified
read-only VFS. CLI inspection and graphical viewing use the same production
`rsage-assets::map` reader. Build from the repository root:

```bash
cargo build --release --locked
./target/release/rsage --json assets map \
  'maps/tournament desert/tournament desert.map'
```

The CLI reports the source archive, compression, dimensions,
border, boundaries, height range and top-level chunk inventory. It emits no proprietary sample
bytes. `assets list --prefix maps/` lists other
virtual paths; the same map arguments accept supported maps from that inventory.

Terrain geometry uploads once. Each frame updates the presentation camera,
cloud-offset uniform and diagnostic overlay. Resize recreates the depth attachment. Camera,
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

`REF_decode` and `WorldHeightMap::ParseHeightMapData` are ported from the source;
synthetic tests cover raw/zlib containers and malformed input. Agents never open
graphical previews; the user can use the launch above to verify terrain visually.
Tournament Desert decodes to 270 × 340 samples, border 35, height bytes 3–255.
Evidence is source-derived and local integration, with no stock-executable or retail
visual comparison.

## Stock base tiles

Map inspection also loads `BlendTileData` versions 7–8. This preserves signed
16-bit tile/blend/cliff references, texture-class order, and version 7's short cliff
bitmask row. Unsupported versions, malformed references, missing textures, class
dimensions and atlas overflow fail explicitly. Blend/extra records are validated
and counted; cliff records keep their saved UVs and flip byte. Primary, extra and
cliff references feed the overlays and the cliff UV adjustment below.

Terrain names resolve through `Data/INI/Terrain.ini`. Original repeated Terrain
blocks reuse the named type and later Texture fields overwrite earlier fields.
Only this texture projection is loaded; terrain gameplay properties/default
inheritance are not added. `readTexClass` opens the exact `Art/Terrain/*.tga` file;
this path does not use the model loader's DDS preference or TGA orientation rules.
The terrain reader supports bounded 24/32-bit raw/RLE images with no palette or
image ID, reads stored rows verbatim, and rejects row-crossing RLE packets. The
original loader's general texture-reduction services are excluded.

Base texture classes use the literal `updateTileTexturePositions` normal-class
packing branch, including its inner-loop break quirk. Tiles are 64 × 64 pixels;
the atlas is 2048 pixels wide with eight-pixel class spacing and a power-of-two
height. The atlas combines `readTiles` scan order, class tile-row reversal and
per-tile scanline reversal, then wraps four-pixel class borders. It retains the
original A1R5G5B5 quantization. Presentation expands
five-bit channels by bit replication into RGBA8 for upload; the original 16-bit
hardware sampling remains unverified. `TerrainTextureClass::update` allocates three
levels and calls `D3DXFilterTexture` with `D3DX_FILTER_BOX`. The viewer generates
the two lower levels with a 2×2 box average, storing five-bit colors and one-bit
alpha at each level before filtering the following level. The four-pixel wrapped
class borders keep one pixel at the last level, so classes do not bleed.
Individual D3DX rounding and hardware sampling results remain unverified.

`GlobalData` initializes `BilinearTerrainTex` and `TrilinearTerrainTex` false; the
atlas loader applies default/stock GameData overrides independently. The installed
stock settings enable both. Following `TerrainShaderPixelShader::set` and
`TerrainShader2Stage::set`, either flag enables linear minification/magnification
for the base and primary blend; otherwise they use point sampling. Base mip
selection is linear only with trilinear enabled. The original primary-stage quirk
keeps linear mip filtering even with trilinear disabled. Both stages clamp UVs.
The extra-blend path follows `RoadShaderPixelShader::set`: default linear min/mag,
repeating UVs and the trilinear flag for mip selection. Shroud retains its separate
linear sampler. Host-dependent graphics presets, anisotropy and texture LOD
reduction remain outside this path.

`getUVForNdx` selects quarter tiles with the original low two index bits and
flipped V quadrant; the base `getUVForTileIndex` corner order is preserved.
`terrain_texture` reports file provenance/hashes, atlas dimensions and coverage without
pixel arrays. Both hosts load the same atlas. The viewer's CPU draw plan uses four
vertices per cell to retain UV discontinuities. The static index buffer uses
triangles (0,2,3) and (0,1,2); flipped cells use the rotation in the next section.
Normals are the original central differences with a two-cell baseline even at
clamped map edges; lighting is described in the next section. Geometry and textures upload once; neither enters
simulation or its checksums. Maps without BlendTileData retain untextured preview.

`ParseBlendTileData`, `updateTileTexturePositions`, `getUVForNdx`, `countTiles`,
`readTiles` and `TerrainTextureClass::update` are ported from the source.
Truncation/reference tests and Naga shader/vertex-layout validation run without a
device. Tournament Desert's atlas is 2048 × 1024. The map contains 18,580
primary-blend references, 463 extra-blend references and zero cliff-UV references.
Counts include the stored final sample row/column; rendering uses the cell grid.
Source-derived synthetic `terrain_filters_follow_independent_gamedata_overrides`
and `terrain_sampler_modes_follow_original_stage_rules` cover the flags and stages;
`atlas_mips_keep_packed_precision` checks the filter/format with synthetic texels.
Local-integration `stock_atlas_mips_keep_packed_precision_and_wrapped_borders`
checks installed settings, all three level dimensions, packed precision and every
texture class's wrapped borders at each level.
Evidence is source-derived/local integration, not GPU or stock-executable
verification.

## Primary blend overlays

`ParseBlendTileData` keeps each primary record at its original width: blend
tile, horizontal, vertical and diagonal flags, inverted and long-diagonal bits,
and custom-edge class. Stock `Use3WayTerrainBlends` is 1, so `FLIPPED_MASK`
remains on the inverted byte. `getAlphaUVData` writes corner alpha and takes
second-tile UVs from `getUVForTileIndex`, including the
[cliff adjustment](#cliff-uv-adjustment). A custom edge clears alpha and the flip;
the cell still stores the blend-tile UVs and draws the base tile only.

When `FLIP_TRIANGLES` requests a flip, the four vertices rotate in the
`HeightMap.cpp` order. Position, normal, base UV, blend UV and alpha stay
together. Unflipped cells share the original corner 0–2 diagonal; flipped cells
share corner 1–3. `terrain_saddle_and_boundary_normals_follow_heightmap_vb` checks a
synthetic saddle and boundary normals against the source. The local-integration
`stock_terrain_blend_flips_preserve_original_slopes` checks both diagonals on
Tournament Desert's nonplanar cells and keeps their UVs and alpha with each corner.

### Cliff UV adjustment

`GlobalData::m_adjustCliffTextures` starts false; stock `GameData.ini` sets
`AdjustCliffTextures = Yes`. `getUVForTileIndex` then adjusts base, primary-blend and
extra-blend UVs per cell. A cell with a saved `TCliffInfo` record whose tile shares
the cell tile's texture class uses the saved UVs. U is offset by the class's left
edge, and V is scaled by the integer `2048 / atlas height` and offset by the class's
top. Otherwise the `DO_OLD_UV` path reads the four raw heights.
- Cells rising less than 1.5 (height × 0.0625) keep their quarter tile.
- Diamond-shaped cells keep it below 2.4.
- A single low or high corner moves its V by the class span divided by
  `clamp(4 / rise, 1, 4)`.
- Two up and two down, below 2.0, keep the quarter. Above it, the edges stretch by
  `min(sqrt(1 + d²), 4)` when that reaches 1.5.
- Finally the corners shift back inside the texture class.

A stretched result (or a saved record's flip byte) makes the cell split on the
shorter height diagonal (`|h0 - h2| > |h1 - h3|` flips), overriding blend flips and
custom edges. Extra blends only gain that flip (`renderExtraBlendTiles`). As in
`updateBlock`, a flattened footprint retextures its cell rows from the new heights.
Tournament Desert has no saved cliff records; 97 cells stretch their base tiles.

Synthetic `cliff_uvs_follow_the_original_stretch_rules` checks each branch's corners
and flips against hand-worked source arithmetic. Local-integration
`stock_cliff_uvs_follow_heights_after_flattening` checks the stock flag and stretched
cells. It also checks that retexturing flattened rows matches a fresh build.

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
encoding. Water depth fade stays out. Uploads use
the rotated corner order. Scenario checksums do not include this mesh.

### Static map lights

`MapObject::isLight` identifies a light by its real `lightHeightAboveTerrain`
property, independent of name or flags. These objects never spawn game objects.
`W3DTerrainVisual::load` keeps file order, reads `lightAmbientColor` and
`lightDiffuseColor` as 0xRRGGBB, and uses `lightInnerRadius`/`lightOuterRadius`.
Negative Z resolves to terrain height plus the height property; nonnegative Z is
absolute and ignores that property. Light positions stay fixed when terrain flattens.

`BaseHeightMapRenderObjClass::doTheLight` adds local ambient and clamped N·L
diffuse with linear inner-to-outer falloff before adding global diffuse and
clamping. It skips lights with inner radius below 0.1 and vertices at or beyond
the outer radius. Base terrain, extra blends and roads receive these lights;
roads sample the nearest terrain grid point through `getStaticDiffuse`. Bridges,
scorches and tracks retain their separate original lighting paths. Model selection
is described in [MODELS](MODELS.md#usa-lighting-materials-and-textures).

Source-derived synthetic `light::tests::map_light_properties_preserve_order_colors_and_height_rules`
and `light::tests::terrain_map_lights_use_vertex_falloff_and_separate_colors` cover
decoding and vertex lighting. Synthetic-light/local-terrain integration
`terrain::tests::map_lights_reach_stock_terrain_and_model_lighting` exercises the
active terrain mesh and model environment without a GPU or window. The mounted
stock maps contain no standard light objects; their presence is not stock evidence.

### Dynamic light pulses

FX lists' `LightPulse` nuggets (`LightPulseFXNugget::doFXPos`) call
`W3DDisplay::createLightPulse` with an inner radius of 1 and the nugget's Radius as the
attenuation width. Pulses whose 1 + Radius is under 21 (two pathfind cells plus one)
are dropped, so Radius-15 tank guns (Crusader, Paladin) and the regular Ranger rifle
never light the ground, while the Humvee, veteran infantry tracers, Comanche cannon and
jet missile detonations do. Each pulse is a `W3DDynamicLight` whose ambient and diffuse
are both the Color. `On_Frame_Update` ramps it up over IncreaseTime, then scales both
the color and the far-attenuation end down over DecreaseTime (the end never drops below
1). It then switches off and `getADynamicLight` reuses it. Logic frames stand in for
render frames. The terrain takes the first 20 listed lights (newest first, counting
lights switched off this frame), and `doTheDynamicLight` adds each light's factor times
its ambient plus the clamped N·L diffuse to the vertex's static light, clamping per
channel. The factor falls off linearly from the far start to the far end. This happens
per vertex in the primary terrain pass (base and primary blend). As in the original,
extra blend tiles keep `getStaticDiffuse` and are not lit. Pulses inside the local
player's shroud are skipped with their FX list.

Source-derived synthetic `light::tests` check the threshold, ramp, decay, reuse, falloff
and 20-light cap. `stock_humvee_fire_pulses_terrain_light_and_crusader_gun_does_not`
checks the stock radii and pulses on Tournament Desert. Not ported: doFXObj's
RadiusAsPercentOfObjectSize (no played list reaches it), the terrain's view-window
culling (the whole map is drawn) and 8-bit quantization of the static diffuse.
Model light environments are described in [MODELS](MODELS.md#usa-lighting-materials-and-textures).

### Scorch marks

FX lists' `TerrainScorch` nuggets (`TerrainScorchFXNugget::doFXPos`) add a mark of
their Radius and Type through `W3DGameClient::addScorch`. RANDOM draws SCORCH_1..4
from the client generator. `addScorch` drops a mark within a quarter radius (in x, y
and size) of an existing one of the same type, and past 500 marks the oldest goes.
`updateScorches` builds the newest mark first: a vertex on every height sample from
`floor((x - r) / 10)` to `ceil((x + r) / 10) + 1` (exclusive) within the border. Each
vertex floats `MAP_HEIGHT_SCALE / 10` above the clipped height, and its UV maps the
mark's cell of `EXScorch01.tga`'s 3x3 sheet, spaced 1.5 apart in a 4-unit square.
Out-of-range types use the first cell, and the build stops at 8,194 vertices or
6 × 8,194 indices. Each cell splits on its `getFlipState` diagonal. That table is
filled once by `getTerrainTexture` from `getAlphaUVData`, so it holds the load-time
blend and cliff diagonals; flattening does not update it. Decal shadows split the
same way. `drawScorches` follows the extra
blends with `_PresetAlphaShader`: texture alpha, SRCALPHA/INVSRCALPHA, less-or-equal
depth, no depth writes. Its color is the texture times one diffuse, the first terrain
light's ambient plus half its diffuse, clamped here (the original packs it unclamped).
`ScorchTextureClass::Apply` uses the terrain's bilinear/trilinear filters and clamp
addressing. There are no cloud or macro-noise stages, but the shroud still darkens the
marks. Synthetic `scorch::tests` check the duplicate rule, the cap, the grid, UVs,
triangulation, flipped cells, border clipping and buffer limits. Local-integration
`stock_scorch_follows_a_cliff_cell_diagonal` checks a scorch over a stock cliff cell.
The local-integration
`stock_patriot_and_crusader_fire_explode_damage_and_kill` finds the Crusader's death
scorch and the stock texture. The Particle Cannon's beam adds TotalScorchMarks marks over its life, each of
the beam's current radius times ScorchMarkScalar and a random SCORCH_1..4
(`ParticleUplinkCannonUpdate::update`, drawn by `particles::special`). Two logic
modules place a SCORCH_1 through `Notice::Scorch`:
- A [firestorm](ATTACK.md#firestorms) places one ScorchSize mark when it first
  turns back.
- A neutron missile's slow death places one ScorchMarkSize mark at its first blast
  that damages anything. This mark is source-derived only.

Each neutron blast's ScorchDelay after activation also sets MODELCONDITION_BURNED on
everything within its outer radius (2D, `doScorchBlast`), and a toppled burned tree's
stump is burned too (`ToppleUpdate`). Local integration
`stock_neutron_blasts_burn_what_they_reach` checks the blast timing and radii and the
tree's burned model. The blasts also turn off shrubbery shadows, but `Drawable::draw`
turns a living drawable's shadows back on each frame, so that has no visible effect.

`getAlphaUVData` covers horizontal, vertical, both diagonals, the long diagonal, the
flip bit and custom edges; Tournament Desert has 4,105 flipped cells (including
cliff diagonals) and 0 custom-edge cells.

## Extra blend overlays

`getExtraAlphaUVData` retains the map's independent extra references and applies
the primary layer's corner-alpha rules to a third texture. Zero references omit
the draw. Horizontal/vertical forced flips, inverted and long diagonals, and
custom-edge suppression keep the original behavior. Each extra cell uses its own
diagonal and UVs while retaining the original corner positions and static lighting.

The existing terrain path draws these sparse cells after the primary terrain,
following `HeightMapRenderObjClass::renderExtraBlendTiles` and
`RoadShader2Stage::set`: source-alpha/inverse-source-alpha compositing, less-or-equal
depth testing and no depth writes. Texture alpha multiplies the corner alpha;
lighting, cloud shadows, macro noise and shroud modulate the color. The pathfinding
overlay hides this extra pass so the classification remains readable.

`extra_blend_keeps_independent_references_and_corner_rules` uses synthetic data
with source-derived alpha expectations, distinct primary/extra references, custom
edges and malformed references. The local-integration
`stock_extra_blends_preserve_corner_geometry_and_alpha` checks all 463 rendered
Tournament Desert extra cells, including their diagonal heights, corner positions,
normals, UVs and alpha. Shader validation is headless; GPU and retail visual
comparison remain unverified.

## Macro noise

The map atlas loader reads `GameData.UseLightMap` from the default and stock
GameData INIs in order, retaining `GlobalData`'s false default when absent. Enabled
ground lighting loads `LightMapTerrainTextureClass`'s default `TSNoiseUrb.tga`
through the regular DDS-first texture loader. Its stored DDS mip chain is retained,
including the final 2×2 and 1×1 levels. UI textures decode only their top level;
model mip chains are described in [MODELS](MODELS.md#usa-lighting-materials-and-textures).

`TerrainShader2Stage::updateNoise2` maps world XY to UV with scale
`1 / (63 * MAP_XY_FACTOR / 2)`, or `1 / 315`. The viewer's XZ ground plane uses
that scale without camera, height or map-border offsets. Following
`TerrainShaderPixelShader` and the terrain/road noise shaders, the repeating noise
multiplies the lit base/primary blend and each extra blend's color before shroud;
it preserves the extra blend's alpha. The sampler uses point minification, linear
magnification and linear mip filtering. Disabling ground lighting binds white;
the diagnostic classification overlay remains readable.

When `TerrainLogic::flattenTerrain` changes heights, the viewer resamples only the
cell rows within three rows of changed height samples, plus the extra blend
vertices, and writes only those ranges. The pathfinder classification is
recomputed only while the G overlay shows it. Local integration:
`installed_team_preparation::skirmish_frames_stay_within_the_write_budget` requires
the result to equal a full resample.

Source-derived synthetic `ground_lighting_follows_last_gamedata_setting` checks
default/overwrite and independent cloud settings. Synthetic
`stored_dds_mips_keep_colors_alpha_and_sub_block_sizes` checks distinct stored
colors and DXT1/DXT5 opacity through all mip sizes. Local-integration
`stock_macro_noise_retains_dds_mips` checks the installed texture's provenance,
dimensions, opacity and nine levels; the extra-blend integration check exercises
the map loader, and shader validation remains headless. DDS colors retain the
existing CPU-fallback approximation. Host-dependent graphics presets/preferences,
runtime macro-texture overrides and TGA mip generation remain outside this path;
GPU and retail visual comparison remain unverified.

## Cloud shadows

`GameData.UseCloudMap` follows the same default/stock INI overwrite order as ground
lighting and keeps `GlobalData`'s false default. Following
`HeightMapRenderObjClass` shader selection, NIGHT (`TimeOfDay = 4`) suppresses
clouds independently of macro noise. Enabled clouds load
`CloudMapTerrainTextureClass`'s `TSCloudMed.tga` through the DDS-first loader;
the installed DDS retains all eight mip levels, from 128×128 through 1×1.
Disabled or night clouds bind white.

`TerrainShader2Stage::updateNoise1` uses world-ground coordinates divided by 315,
with offsets moving at −0.02 and −0.03 UV units per W3D second and wrapping below
−1. The viewer retains that mapping on its XZ plane. Its repeating sampler uses
linear minification/magnification and the cloud texture's FAST point mip filter.
Following the terrain/road noise shaders, cloud RGB multiplies the lit
base/primary blend and each extra blend before macro noise and shroud; extra-blend
alpha is retained.

`W3DDisplay` advances its synchronized time by the default 33 ms per unfrozen
client frame. Viewer playback advances cloud presentation once per accepted tick,
freezes it while paused, follows playback speed and resets it on restart. This
state stays outside the simulation and its checksums.

Source-derived synthetic `clouds_follow_gamedata_overrides_and_night_suppression`
checks settings; `clouds_follow_unfrozen_client_frames_and_restart` checks motion,
wrapping and playback. Local-integration
`stock_clouds_retain_dds_mips_and_are_absent_at_night` checks stock provenance,
opaque mip data and night suppression. The extra-blend integration check passes
cloud state into the existing draw path, and shader validation remains headless.
Runtime time-of-day/texture overrides, reflections and host graphics preferences
remain outside this path; GPU and retail visual comparison remain unverified.

## Trees and bushes

Map ObjectsList objects whose template has a `W3DTreeDraw` go to the tree buffer in
map order. `GameLogic::startNewGame` gives OPTIMIZED_TREE objects only a client
drawable and others an object; both reach `reactToTransformChange` at the map
location raised to the logical ground, with their angle. Road and bridge pieces and
the origin are skipped. `addTree` uses the template's asset Scale (instance
fuzziness is not applied at load). `addTreeType` keeps one type per
ModelName/TextureName pair: the model's first posed mesh with its vertex material's
emissive and W3D_CHUNK_DCG vertex colors, and the TextureName image with its mips.
`loadTreesInVertexAndIndexBuffers` rotates, scales and offsets each tree's vertices,
clamps UVs to 0..1 and lights each vertex with `doLighting`: the first object light's
ambient plus emissive plus each object light's clamped N·L diffuse, clamped, times the
vertex color. The original buffer limits apply (4,000 trees, 30,000 vertices, 60,000
indices). Each type then draws its index range with its own texture instead of one
packed atlas.

`updateSway` builds the 100-entry breeze table from ScriptEngine's default BreezeInfo
(direction π/3, intensity and lean 0.07·π/4, a 150-frame period, randomness 0.2). Every
tree gets sway type 1–10, and each type gets a randomized step and factor. Each
unpaused frame (logic frames stand in for render frames) advances a type's offset,
wrapping by 99, and lerps the table. `Trees.nvv` skews each vertex by its height above
the tree base times its type's wave and scales the color by the darkening factor; the
shroud maps the unswayed position. The SET_TREE_SWAY script action
(`ScriptEngine::setSway`) replaces the breeze, keeping the period at least one frame,
and bumps its version. `drawTrees` then reruns `updateSway`: every tree rolls its sway
type again and every type's offset restarts from zero. `detailAlphaShader` draws after the scorches:
texture times color, alpha tested at 0x60, alpha blended with depth writes and
less-or-equal depth, times the shroud. Back faces are drawn.

The logic trees with a `SwayClientUpdate` (GenericTree, TreeFir01B and the cherry
blossoms) sway on their own under the same breeze. Their first frame rolls the limit,
step and lean within the randomness. Each frame then advances the phase and turns the
drawable's instance matrix (`In_Place_Pre_Rotate_X/Y`) by the change of
cos(phase) · limit + lean along the breeze direction. A new breeze version rolls them
again from the current phase. A burned tree stops swaying.
Not ported: skipping hidden drawables.
Evidence: synthetic `sway::tests::a_tree_sways_with_the_breeze_until_it_burns`.

Units disturb the trees as the client does. `Object::setTriggerAreaFlagsForChangeInPosition`
notifies the terrain whenever an infantry or vehicle (not a projectile, inert or
immobile object) changes integer x/y position. `W3DTreeBuffer::unitMoved` then takes
the unit's major radius (the smaller of a box's radii) plus 7 and finds trees within
that 3D distance that can react (MoveOutwardTime over 2 frames, or DoTopple). A
crusher (CrusherLevel over 1) topples a DoTopple tree away from itself
(`applyTopplingForce`: MinimumToppleSpeed, InitialVelocityPercent and
InitialAccelPercent, ToppleFX at the tree). Otherwise `pushAsideTree` leans the tree
away from the side of the unit's path over MoveOutwardTime, and back over
MoveInwardTime; the same pusher cannot restart it within 3 frames. Push-aside offsets
each vertex by its model height times MoveOutwardDistanceFactor and darkens by
DarkeningFactor. `updateTopplingTree` rotates a falling tree about its base by the
angular velocity until just under 90°, then bounces back by BounceVelocityPercent
(BounceFX at the top when faster than 0.03) or settles below 0.01. A tree falling in
the local player's fog waits and lands at once when seen. A settled
KillWhenFinishedToppling tree sinks SinkDistance over SinkTime and is removed. These
updates run each logic frame after the units move, and the tree buffer reloads when
anything changed.

Synthetic `tree::tests` check `doLighting`, the sway table and wrap, a topple's fall,
bounce, settle, sink and removal, a fogged landing, and push-aside timing, offset and
darkening. `stock_tournament_desert_trees_and_bushes_load_with_textures` loads
Tournament Desert's 300+ trees and bushes, their types, textures, buffer limits and
ground placement. `stock_crusader_topples_a_tournament_desert_dogwood` drives a
Crusader through a dogwood until it topples, sinks and goes.
`W3DTreeBuffer::removeTreesForConstruction` deletes every tree whose 7-radius cylinder
collides with a new building's footprint (BuildAssistant's client notice), as
`tournament_desert_props_load_and_construction_clears_scenery` checks. DoShadow
trees cast decal shadows ([MODELS](MODELS.md#shadows)). Not ported: camera-distance sort order, logic-side topple forces (`W3D_TOPPLE_OPTIONS`) and the
Z offset of an HLOD's bone under a non-unit Scale.

## Roads

`W3DRoadBuffer::loadRoads` runs over the map's ObjectsList and the stock `Road`
definitions (`TerrainRoadCollection`: Texture, RoadWidth, RoadWidthInTexture; `newRoad`
prepends, so road types draw in reverse INI order within a stacking level, and only the
first MaxRoadTypes have textures). `addMapObjects` pairs each ROAD_POINT1 object with
the next ROAD_POINT2 one (a zero-length pair gets x + 0.25) and offsets the ends by half
the textured width. `addMapObject` drops duplicate segments and keeps chains linked
through `checkLinkBefore`/`checkLinkAfter`, and `updateCountsAndFlags` counts
same-type endpoints. `insertTeeIntersections` turns two extra meetings into a Y (no
near-straight pair, arms scored around 135°), an H (a side tee leaning past 60°) or a
right-angle TEE, and three into a FOUR_WAY, offsetting the arms' ends as `offsetY`,
`offsetH`, `offset3Way` and `offset4Way` do. `insertCurveSegments` puts 30° CURVE pieces
of CORNER_RADIUS (TIGHT_CORNER_RADIUS for tight corners) times the width at chained
corners, and mitres small angles, ROAD_CORNER_ANGLED corners and failed fits.
`insertCrossTypeJoins` caps ROAD_JOIN ends with an ALPHA_JOIN, clipped against
another type's road within 0.55 widths, and raises the joining type's stacking.

`loadFloat4PtSection` samples each quad one column per cell along the road, collapses
each column to its two edges at the highest `getMaxCellHeight` corner under it, floats
it `MAP_HEIGHT_SCALE / 8` up and drops interior columns that their neighbors
interpolate within 1.1 height steps. UVs measure from the anchor along the road and
its normal, a quarter texture per scale unit, from each piece's cell of the road
sheet (segments at v = 85/512, curves, Y, H, tees, four-ways and joins at their
offsets). Segments over 500 vertices or 2,000 indices are rejected. Each type loads
its segments in corner order, skipping any that would pass MaxRoadVertex 3,000 or
MaxRoadIndex 5,000. `updateSegLighting` takes `getStaticDiffuse` at the nearest
height sample, which the shader computes from that sample's normal. `drawRoads`
follows the extra blends with RoadShader2Stage (road texture with three mip levels,
repeat addressing, cloud and macro noise, alpha blended without depth writes), by
stacking level, before scorches and trees.

Source-derived synthetic `road::tests` check a straight band's height, columns and
UVs, terrain following, curves versus mitres, and TEE, FOUR_WAY and Y insertion.
`stock_tournament_desert_roads_build_within_limits` loads Tournament Desert's
DirtRoad4, Sidewalk, DirtPath1 and GravelRoad pieces, their curves, textures and
limits. Not ported: dynamically lit road retessellation (compiled out in the
original) and view-window road culling. Bridges follow in [Bridges](#bridges).

## Tread tracks

Drawables whose W3DModelDraw has TrackMarks (stock USA: Crusader, Paladin,
Microwave, Tomahawk and Sentry Drone tread marks; Humvee, Ambulance, Avenger and
Dozer tire marks) bind one of MaxTerrainTracks (100) tracks when created
(`bindTrack`). The width is `computeTrackSpacing`'s distance between the TREADFX01 and
TREADFX02 bones plus 4, else 14, and edges are spaced one cell apart. Each transform
change (`reactToTransformChange`) adds an edge (`addEdgeToTrack`). The first point
only anchors, and an edge needs a point a cell from the anchor. It goes across the
travel direction against the ground normal at half the width each side, 2 units up,
with alternating V; it is transparent after a restart, while the track is still short,
or after the vehicle was more than 9 above the ground (`setAirborne`). A fogged or
stealthed owner caps the track instead (`addCapEdgeToTrack`, a transparent end edge).
The High StaticGameLOD limits apply: 100 edges, the oldest edges past 25 fading out,
and each edge fading over 60,000 ms of sync time (1000/30 ms per logic frame).
`update` keeps the original walk, in which a faded edge drops the oldest edge while
the walk continues. A destroyed owner unbinds its track, which is released once
empty. `flush` draws each track of two or more edges as one strip, newest bound
first, with `_PresetAlphaShader` and the scorch light (first terrain ambient plus
half its diffuse) times the edge alpha, after the scorches and before the shroud.

Source-derived synthetic `tracks::tests` check edge spacing, width, height, UVs and
restart alphas, caps, distance and time fades, removal and release.
`stock_crusader_lays_tread_marks` drives a Crusader across Tournament Desert and
checks its TREADFX width and the EXTnkTrack strip. On a bridge layer each anchor and
edge takes `getLayerHeight` and the deck normal, BRIDGE_OFFSET_FACTOR (0.25) above the
deck (`stock_humvee_lays_tire_marks_on_a_bridge_deck`). Not ported: rebinding after
the pool fills, the TrackMarks LOD switch
(MakeTrackMarks stays on) and view culling.

## Standing water and map props

The live skirmish draws Tournament Desert's two standing-water polygons through
`WaterRenderObjClass::renderWater` and `drawTrapezoidWater`: the original paired
polygon fan, bilinear patches subdivided at eight map cells (1–50 per axis),
`FeatherWater` layers and their first-corner height increments. WaterSet's
time-of-day `DiffuseColor`, WaterTransparency's `StandingWaterTexture`,
`StandingWaterColor` and `AdditiveBlending` select the material. Legacy lighting
uses terrain lights and the original packed-material red/blue ordering. The
surface UV wobble, feathered waves and surface/bubble/noise combination follow
`setupFlatWaterShader`; the water is multiplied by the map's shroud texture.
Animation advances with the viewer's logic tick and freezes while paused.

With `ShowSoftWaterEdge`, `TransparentWaterDepth` and
`TransparentWaterMinOpacity` enabled, BaseHeightMap's partial-depth terrain
triangles write destination alpha through the original 256-entry shoreline ramp.
Scene objects preserve that alpha, and water blends against it afterward.
Shore triangles use the terrain's saved
diagonal and regenerate after construction changes the height samples. The water
height query shares PolygonTrigger's rounding and polygon selection with logical
ground classification; the rendered mesh remains independent of gameplay.

`GameLogic::startNewGame` routes PROP and non-fence CLEARED_BY_BUILD scenery
(except OPTIMIZED_TREE) through `W3DTerrainVisual::addProp`, selecting the model
from its normal draw module for the weather (SNOW) and time of day (NIGHT). `W3DPropDraw` also supplies
ModelName directly. `W3DPropBuffer::addProp` applies template Scale, map angle
and ground-relative elevation. Tournament Desert supplies 35 props of 12 types.
Types share W3D geometry, materials and textures, with the original 64-type and
4,000-prop limits. Props use global object lighting, location-based shroud culling
and the projected fog material pass. They do not cast shadows in the original
prop-buffer path. BuildAssistant's `clearRemovableForConstruction` emits a pure
client notice before moving obstructing objects. The viewer removes overlapping
trees (radius 7) and props (the W3D header spheres accumulated in HLOD subobject
order) using the original unscaled cylinders: radius twice the sphere radius and
height five times it. Restart restores both buffers.

Source-derived synthetic `water::tests::trapezoids_and_shorelines_keep_original_geometry`
checks patch subdivision, nonplanar interpolation, shoreline diagonals and depth
rejection, and validates the water shader headlessly. `w3d::sphere_tests` checks
original sphere accumulation. Local integration
`water::tests::tournament_desert_water_loads_settings_textures_and_shores` loads
both stock areas, INI settings, all three textures and shoreline triangles.
`prop::tests::tournament_desert_props_load_and_construction_clears_scenery` loads
every placed stock prop and its materials, drives a USA dozer's construction
notice, checks nearby/distant/elevated scenery and restart, and confirms client
clearing leaves the core checksum unchanged. This is source-derived and local
integration evidence; appearance has not been compared with the retail renderer.

### Rivers, map.ini water and skyboxes

River polygon triggers draw through `drawRiverWater`: the river starts at its
`riverStart` point, the two banks are walked outward from there into quads, and V
runs along the river as `vScale × i`, with `vScale` from the river's length. The
vertex stage scrolls V with the water clock plus `sin(2π·v − 3t)/22` ripples; the
surface texture times the WaterSet color adds the `TWAlphaEdge.tga` bank edge and
sparkles, and alpha is the WaterSet diffuse alpha times the edge alpha (additive
when `AdditiveBlending`). Rivers also count for the shoreline height query
(`getWaterHeight` includes them). The `map.ini` beside a map (loaded by
`GameLogic::startNewGame`) overrides the retail WaterSet and WaterTransparency
fields, including the skybox ones; a malformed file leaves the retail values.

The skybox is `new_skybox.w3d` with its five textures replaced by
WaterTransparency's `SkyboxTextureN/E/S/W/T`, scaled by `SkyBoxScale` and
raised to `SkyBoxPositionZ`, centered on the camera. It draws only while scripts
hold `DRAW_SKYBOX_BEGIN` (GlobalData `m_drawSkyBox`, cleared each game);
`DRAW_SKYBOX_END` stops it. No stock skirmish map enables it.

Synthetic `water::tests::rivers_pair_banks_from_the_river_start` checks bank
pairing, quad order and V scaling. Local integration
`water::tests::sky_box_takes_map_ini_textures` checks the retail skybox and a
campaign map's `map.ini` textures; `scripts::tests::sky_box_and_radar_actions_set_their_flags`
checks the script actions. GPU output has not been compared with the retail game.

### Shore waves

`WaterTracksRenderSystem::loadTracks` reads the `.wak` file beside the map: 20-byte
records of a start, an end and a `waveType`, counted by the last four bytes. 24 stock
maps have one, among them the shell map, md_usa02, md_usa05, md_chi02 and md_gla03.
A record that repeats a bound wave is skipped but still uses up a count. Each wave
(`waveTypeInfo`: pond, ocean, close ocean, close ocean double or radial) starts its
`m_waveDistance` behind the start point and runs along start->end. Its front widens
from the initial fraction of its final width, reaches the beach, decelerates to a stop
at the start point and retreats. Meanwhile its back compresses forward and the wave
fades over `m_fadeMs`, then the cycle restarts. Wave types with a second-wave offset
add a second, mirrored wave that far into its cycle. Every drawn frame advances the
waves 33 ms, including while paused. The quads draw on `wave256.tga` with white
vertices and the wave's alpha, 1.5 above the water under the wave's tail, two-sided
and shrouded, after the water and sky box. They draw only with the soft water edge on
and a nonzero TransparentWaterDepth. Source-derived
`waves::tests::wak_waves_travel_to_the_beach_and_fade` and local integration
`waves::tests::stock_wak_files_load`. Not ported: the D3D z-bias of 8.

## Bridges

Road bridges come from map BRIDGE_POINT1/POINT2 pairs (`W3DBridgeBuffer::loadBridges`,
200 at most) and Roads.ini `Bridge` templates. `W3DBridge::load` splits the model
into its left, span and right sections by bone (non-sectional models stretch one
piece), floats both ends 0.25 above the height map and `getIndicesNVertices` repeats
the span to fill the length (with the original's `vecZ` quirk), within the bridge
buffer's 12,000 vertices and 24,000 indices. They draw after scorches with the
template texture, alpha tested at 96, with terrain lighting, clouds and fog. `getBridgeInfo` gives the
deck rectangle. Tournament Island's points are unpaired, so the original builds no
bridges there either.

TerrainLogic keeps the bridge list: road bridges at map load, then each landmark
(IsBridge) map object, created first on the neutral team with its box geometry as
the deck (`Bridge::Bridge(Object*)`). `Pathfinder::addBridge` gives them layers
from LAYER_GROUND + 1. Each layer's cells follow
`PathfindLayer::classifyLayerMapCell`: cells with all four corners on the deck are
clear, side cells are BRIDGE_IMPASSABLE, end cells are clear, and entry cells half
a cell past each end connect the layer to the ground both ways. Ground cells under
a deck less than 10 above them become BRIDGE_IMPASSABLE. Each layer has one zone,
merged with its entry cells' ground zones, and the blocks of its end cells link
hierarchical searches across it. A* changes layers at entry cells
(`checkChangeLayers`), paths keep each node's layer, `Path::optimize` crosses at
most three steps onto or off a layer, and `computePointOnPath` reports the layer,
which `updateLayer` keeps while the object stays on the deck
(`objectInteractsWithBridgeLayer`). Goals and positions on a layer also claim the
ground at bridge ends. Attack searches (`findAttackPath`) and group column searches
(`findGroundPath`, whose `optimizeGroundPath` also crosses at most three steps) start
on the mover's layer and change layers the same way. A goal keeps the layer under it
(`getLayerForDestination`): group destinations take that layer's height,
`adjustDestination` and `tightenPath` test that layer's cells, and `computePath`
checks the destination cell on it. Physics, locomotors and height-above-terrain
checks use the layer's height (`getLayerHeight`). A map object starts on
`getLayerForDestination`'s layer (`GameLogic::startNewGame`), so units a mission
places on a deck stay there (`movement::humvee_placed_on_a_bridge_starts_on_its_deck`),
and a scattering weapon aims at the victim's layer height (`Weapon::fireWeaponTemplate`). Local stock-data gameplay on
Winding River checks a Humvee parking on the deck and driving off it to attack, and
three Rangers marching in columns over it (`movement::humvee_on_a_bridge_paths_to_its_attack_target`,
`movement::rangers_march_in_columns_over_a_road_bridge`).

A landmark bridge (`BridgeBehavior`) gets its Roads.ini `Bridge` entry's four
towers once the map's systems exist (`Bridge::Bridge(Object*)`, `createTower`): on
the bridge's team at the deck corners, pushed out across the deck by each tower's
major radius, the "from" pair turned around, indestructible with the bridge
(`setIndestructible` mirrors it). Damage and healing pass between the span and its
towers as a share of each part's maximum (`onDamage`/`onHealing`); stock towers are
ImmortalBody at 1 health, so their health never drops and they never pass anything
on, nor die from the span's death. Bridges and towers heal even when dead
(`attemptHealing`). Each damage state change of a bridge with a Roads.ini entry runs
`TerrainLogic::updateBridgeDamageStates`: turning to rubble destroys the layer
(`Pathfinder::changeBridgeState`: its cells are BRIDGE_IMPASSABLE, the ground entry
cells no longer lead onto it, its zone links no blocks and the zones recalculate at
the next zone update) and every object on the layer still touching the deck takes
HUGE falling damage (DEATH_SPLATTED); leaving rubble restores the layer. A rubble
layer carries nothing (`considerBridgeHealth`). On death the span kills its towers,
drops what stands on the deck (on the layer, not above it, inside the deck polygon)
to the ground layer to fall, or kills it without physics
(`handleObjectsOnBridgeOnDie`), and then fires each BridgeDieFX/BridgeDieOCL once
its Delay has passed (ParentObject OCLs are made by the bridge; others go to a
random spot on the deck). Killing Fields' train bridge is unattackable but
destructible by splash damage; Alpine Assault's is indestructible.

Source-derived synthetic `bridge::tests::bridge_cells_and_heights_follow_terrain_logic`
checks the cell tests and deck plane; `route::bridge_layer_carries_a_path_over_a_trench`
routes across a trench only the bridge spans, then not once the layer is destroyed,
and again once it is restored. `landmark::tests::point_inside_area_counts_crossings`
checks the deck polygon test. Local integration
`bridge::tests::kandahar_bridge_repeats_its_span_to_fill_the_length` and
`winding_river_bridges_pair_their_points` check the stock layout and pairing.
Stock-data gameplay tests `movement::humvee_crosses_a_road_bridge` (Winding River)
and `movement::humvee_crosses_a_landmark_bridge` (Killing Fields) drive across on
the deck; `movement::landmark_bridge_towers_outlast_the_destroyed_span` places
Killing Fields' towers and splashes its train bridge to rubble. Not ported:
GenericBridge objects for road bridges (immortal, with towers compiled out, so they
change no stock play); bridge repair and its scaffolds (`BridgeScaffoldBehavior`,
`createScaffolding`), unreachable in Zero Hour because
`ActionManager::canRepairObject` refuses bridges and towers; the Roads.ini damage and
repair transition sounds, FX and OCLs (no stock landmark entry has any). A BridgeDieFX or BridgeDieOCL with a Bone plays at that bone of the
dead bridge's RUBBLE model, placed by the bridge's transform
(`getSingleLogicalBonePosition`), or at the bridge's position when the model lacks it
(the Tsing Ma bridge's EXPLOSION02; local integration
`templates::tests::tsing_ma_rubble_model_holds_its_die_effect_bones`).

An attack on a span (European, Tsing Ma and Asian flood bridges are attackable) uses
`TerrainLogic::getBridgeAttackPoints`, a point half the deck's width in from each end:
the weapon range check reaches either point (`Weapon::isWithinAttackRange`), the
attack path heads for the nearer one (`computeAttackPath`), turrets aim at it and
projectiles fly to it (`fireWeaponTemplate`); a body still turns toward the span's
centre. Local integration
`installed_team_preparation::stock_bridge_attack_range_reaches_its_end_points` checks the
points and the range on Killing Fields' train bridge. The skirmish AI's broken-bridge check is in
[SCRIPTS](SCRIPTS.md). The
BRIDGE_BROKEN and BRIDGE_REPAIRED conditions are in [SCRIPTS](SCRIPTS.md).

## Trains

`RailroadBehavior` (RailroadGuideAIUpdate.cpp): on its first update a locomotive
anchors on the waypoint nearest it and follows each waypoint's first link until the
path ends or returns to the anchor (a loop). Waypoints whose names end in `Station`
or `Disembark` brake the train to a stop for WaitAtStationTime (passengers leave at a
Disembark point), and a `PingPong` point reverses it. While stopped the whole train is a
pathfinding wall (`createAWallFromMyFootprint`) and whistles at a quarter of the wait.
A `Tunnel` segment keeps the cars' height. Otherwise the cars snap to the ground. The
locomotive accelerates by `+0.02` then `Acceleration` per frame up to SpeedMax, and
brakes by `Braking` below 0.1. A carriage already within two major radii behind it
starts a proximity chain. Otherwise it builds its CarriageTemplateName list on its team.
Each carriage keeps two major radii behind its puller's hitch, turned about its rear,
so the train bends through curves. A carriage left unpulled for three frames coasts
with `Friction`, and on a non-looping track the cars hide off its ends and are destroyed
at the far end. Collisions follow `onCollide`. The engine kills a stranded train, the
power, factory, defense and technology structures and the demo traps it hits, and
whatever has a PhysicsBehavior at SpeedMax ≥ KillSpeedMin. Below that speed it shoves
and crushes them. Boarders pass while it waits. Carriages have no
`Object::m_physics` (only modules named PhysicsBehavior take it), so the train never
shoves its own cars. Map-object worlds load the map's waypoints and trigger areas
even without a skirmish. Stock-data gameplay test
`movement::alpine_train_runs_its_loop_and_kills_on_the_rails` checks the alpine loop,
the twelve carriages and a Ranger run over. Winding River's carriages have no
locomotive and stay put. SET_TRAIN_HELD keeps a train at its station.
Each car's clickety-clack plays at the volume its previous clack set (its conductor's
speed / 10, set after playing), and an impact plays at `playImpactSound`'s MuLaw
scaling of the victim's averaged speed and mass (`train_impact_volume_follows_victim_speed_and_mass`).
Not ported: rebuilding the track after loading a save (the track is saved instead).

## Walls

Map `WALK_ON_TOP_OF_WALL` pieces create the shared LAYER_WALL (15), using their box
or round geometry. Four-corner classification makes fully covered cells clear and
partial cells impassable; the outer edge is pinched to cliff. Unlike bridges, walls
have no ground entry cells. `AIData WallHeight` supplies an absolute height;
`getLayerForDestination` considers the wall when the destination is farther from
the ground than half the wall height, then chooses the closest layer;
`getHighestLayerForDestination` chooses it only above the wall. An object already
on the wall keeps its layer. Waypoint placement preserves the wall height.
Removing a piece from the pathfind map (its death) takes it off the wall: everything
on LAYER_WALL standing on that piece takes HUGE falling damage (DEATH_SPLATTED), and
the wall cells are classified again inside the same allocation. The wall keeps the
pieces' geometry, so the removed piece is the one at the object's position.

Source-derived synthetic `terrain::wall_layer_pinches_edges_and_uses_absolute_height`
checks cell classification, height selection and removing a piece. Local integration
`skirmish::map_backlogs` loads the fortress arches on Fallen Empire and Iron Dragon.

## Remaining scope

Every stock map decodes and draws its terrain, standing water, rivers and road
bridges. No stock map uses custom blend edges. Stock GameData uses WaterType 0,
so the mirror-reflection water types are not needed. Script water
(`WATER_CHANGE_HEIGHT`, `WATER_CHANGE_HEIGHT_OVER_TIME`) is in
[SCRIPTS](SCRIPTS.md). The animated water grid is unreachable: `TerrainLogic::newMap`
enables it only for a map with a `WaveGuide1` waypoint that GameData's
VertexWaterAvailableMaps also names. Those are NVidiaDemo, CHI03, GLA01 and USA06,
none of them Zero Hour maps, and any other map returns before enabling it. View-frustum culling of props and shared-instance models (posed actors are
culled, [MODELS](MODELS.md#compressed-animation-and-visibility)) and non-mesh HLOD bounding
subobjects, which change draw cost but not the picture, are not ported; shadow limits are
in [MODELS](MODELS.md#shadows).
The render mesh never feeds gameplay; gameplay uses the
[logical ground terrain](#logical-ground-terrain-provider).
Other maps' rendering has fewer installed checks than Tournament Desert's. `skirmish::map_backlogs` lists, for each official
multiplayer map in MapCache.ini, what loading it with two AI players reaches that is
not ported (`rsage_scenario::map_gaps`: map object modules, what they create, script
conditions and actions) or why it does not start; a map's gameplay is complete when its
list is empty. `skirmish::map_match_backlogs` then plays each of those maps: two
Medium stock AIs (a faction pair rotated over the maps, starts 1 and 2) with the map
objects for 48,000 frames, listing reached unported boundaries, panics and skirmish
AIs that never build up (ScoreKeeper at most 2,000). The list is empty. A general on an
older map whose embedded skirmish sides lack its Side is not a skirmish AI and stays
idle, as in `Player::initFromDict` (GLA Toxin on Armored Fury, GLA Demolition on
Scorched Earth).
`skirmish::mission_backlogs` does the same for every Campaign.ini mission map loaded
with its own sides (`rsage_scenario::mission_gaps`); Campaign.ini's demo mission map
is not installed.

## Map world chunks

The map reader also decodes the chunks that place the world, as bounded readers of the
original formats: ObjectsList v1–3 (`WorldHeightMap::ParseObjectData`: position,
angle, flags, template name and `readDict` properties; v≤2 forces Z to 0 and objects
outside the original Z range are dropped), SidesList v1–3 (side Dicts, build lists
with version-3 fields and Z forced to 0, team Dicts; nested PlayerScriptsList bytes
are counted, scripts are not loaded), WaypointsList v1 links and the WorldInfo Dict.
Dict keys resolve through the map's symbol table; all five value types are kept.

```bash
target/release/rsage --json assets map \
  'maps/tournament desert/tournament desert.map'   # summary.world inventory
```

Tournament Desert lists 784 objects (28 waypoints, 20 links), 14 sides and 14 teams.
All 150 installed maps decode. BlendTileData v6 has no saved cliff rows, so the
reader derives them as `initCliffFlagsFromHeights` does (corner height spread over
9.8). A texture class without a Terrain.ini entry is skipped.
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
Bridge decks are layered over it ([Bridges](#bridges)). Terrain deformation and
separate modified logical/visual copies are not implemented.

Height sampling floors `coordinate * 0.1f`, adds the map border, selects the
triangle with `fy > fx` and uses the original operation order. The outer rows
clip to the nearest sample and return an up normal, including finite coordinates
far outside the map (`off_map_ground_queries_keep_the_edge_height`, source-derived).
Normal smoothing retains X3's repeated `d6-d0` delta. Normalization ports the Win32/x86 WWMath inverse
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
boundary lists give a zero XY extent. Negative dimensions in unused saved boundaries
are retained (Final Crusade and Sand Serpent); selecting one is rejected.
Source-derived synthetic `terrain::unused_negative_boundary_preserves_active_extent`
checks this distinction. Host validation bounds dimensions,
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
target/release/rsage --json assets terrain \
  'maps/tournament desert/tournament desert.map' --point 950 1350 \
  --ray 950 1350 200 1061.5 1350 200
```

### Evidence

The query/extent methods and the x86 inverse-square-root body are ported from the
source. Packed cliff row parsing is tested independently of the query implementation;
synthetic tests reject malformed maps and non-finite queries and keep the edge height
off map. World tests cover immutable identity, cloning and unchanged creation
RNG/positions. Evidence is synthetic/source-derived plus local integration (the stock
gameplay tests), not stock-executable verification or complete terrain/gameplay parity.

[Partition attachment](PARTITION.md) extends that fixture.
