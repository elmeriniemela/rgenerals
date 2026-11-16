# Stock Ranger model checkpoint

The viewer displays the original Ranger mesh with its original skeleton, stock
diffuse textures and condition-driven idle/rifle-fire/run clips in every map
scenario ([VIEWER](VIEWER.md)). The CLI and viewer use the same bounded W3D reader
and base-pose builder, outside authoritative gameplay. Raw animation loading also accepts
a single clip embedded beside a model's hierarchy and meshes, for the
[construction scaffolds](CONSTRUCTION.md#presentation-and-evidence); ambiguous
multiple raw clips still reject.

```bash
./target/release/rsage --json assets model \
  art/w3d/airngr_skn.w3d
```

`AmericaInfantryRanger` in stock `data/ini/object/americainfantry.ini` selects
`AIRngr_SKN` in its default W3DModelDraw condition. Its idle animations reference
`AIRngr_SKL`; the W3D HLOD itself names that skeleton. The loader resolves the
hierarchy file through the same verified VFS, including base-game fallback and
Zero Hour overrides. This is asset inspection; the original draw module and its
condition-state selection are not ported by this checkpoint.

The local model contains a 172-vertex / 155-triangle skinned body and a
12-vertex / 6-triangle rigid muzzle-effect mesh, with 16 skeleton pivots. The
collision `PICKBOX` is inventoried and omitted from drawing. Original Ranger
materials and textures are supported as described below. The muzzle mesh shows
during the shot indicator; this timing is diagnostic, not original draw-module/recoil
timing. The idle clip uses the original animation data below.

## CLI inspection

The CLI reports both asset sources and file hashes, recursive chunk inventory, mesh
counts, pivot metadata, HLOD attachments, omitted subobjects and posed bounds. Texture
metadata includes verified source/path, dimensions, stored/decoded mip counts and the
file hash. Material metadata includes original shader bytes, colors/opacity and
per-triangle texture IDs. Vertex/index/UV/pixel arrays are not serialized.

`HTreeClass::read_pivots`, `Base_Update`, `Build_Matrix3D`, `Matrix3D::Translate`,
`Multiply`, `Transform_Vector` and `MeshGeometryClass::get_deformed_vertices` are
ported from the source (the preserved `ALLOW_TEMPORARIES` arithmetic branch).
Synthetic tests reject malformed chunks, indices, pivots and float values. No stock
bytes enter fixtures.

A W3D file with meshes but no HLOD (the tank shell `AVTankShel`) loads as a bare mesh
on the identity pivot, as `Create_Render_Obj` builds it; the scrolling tread UV mapper
of tank models (`AVLeopard`) is accepted and drawn unscrolled.

Agents never launch a window or GPU check; the user runs the visual commands above
separately. This is not stock-executable, original renderer or idle-animation
compatibility.

## Supported format and limits

The reader bounds nested chunk lengths/counts before parsing mesh headers 4.1–4.2,
positions, normals, triangles, single-bone vertex influences, hierarchy versions
3.0–4.1 and HLOD 1.0 attachment/LOD arrays. It selects the last HLOD LOD array for
this static inspection. It resolves one referenced hierarchy by asset name;
external subobject models are unsupported and fail explicitly. Normal and skinned
mesh types are supported; hidden meshes and known collision-box subobjects are
omitted and reported. Missing local HLOD prototypes (including the Pathfinder's
absent toe helpers) are omitted as `HLodClass::Init` does when `Create_Render_Obj`
returns NULL; external subobjects still fail. Texture stages without a stored UV
chunk are accepted; the static preview supplies zero coordinates (no GPU-fidelity
claim for those faces). Supported material chunks are decoded; unrelated chunks
are inventoried/skipped, and unsupported prelit/material branches reject.

Limits: 32 MiB per file, 16 nesting levels, 16,384 chunks, 500,000 vertices total
per document, 500,000 triangles per mesh, 4,096 pivots, 32 LODs and 4,096 subobjects
per LOD. Dimensions/counts, float finiteness, index/bone ranges, duplicate required
chunks and parent-before-child ordering are checked. Unsupported old hierarchy
root fixups, geometry types and unresolved dependencies reject. These are bounded
host constraints; they do not claim identical malformed-input handling to the
original unchecked engine.

Base update assigns pivot zero the identity root and composes each later parent
with its local translation/quaternion matrix. Quaternions are not normalized.
Each skinned vertex uses its single original bone; rigid meshes use their HLOD
attachment. Normal transforms omit translation. Original matrix arithmetic order,
including mixed float/double quaternion expressions, is retained for this subset.

The viewer preserves model scale, maps original XYZ to GPU XZY and places the
model at the map's central grid sample, aligning its minimum Z above that sample.
This is labeled presentation-only placement, not object creation, terrain collision
or a gameplay height query. A static GPU buffer holds the posed mesh; camera and
shading never enter simulation state. Original lighting, shadows, runtime LOD
selection, animation, model-condition changes and full render-object behavior
remain open; the material subset below does not establish renderer parity.

The combat viewer now reuses this geometry for two instances following shared-core
health/attack events, with display-only placement; see [VIEWER](VIEWER.md).
Broader materials and full idle/fire/death condition selection remain open alongside normal
attack legality and movement providers.

## Original Ranger material and texture subset

The installed body binds `ZHCA_AIRanger.tga`, a 64×64 32-bit truecolor TGA. The
muzzle mesh binds `MuzzFlsh_front.tga` and `MuzzFlsh_side.tga`; the original loader's
DDS preference resolves those to 64×64 DXT1 files with seven stored mips. All
three texture dependencies stay in the original installation, accessed through
VFS. Decoded pixels exist only in memory, and reports contain metadata.

The supported W3D path draws the first pass and UV stage per mesh (later passes are
skipped; stage-0 environment mapping uses the stored UVs; a non-finite UV, as in the
stock Raptor, draws as zero), with bounded vertex
material/shader arrays. Material/shader IDs may be single or per-vertex/per-face;
triangles with mixed vertex materials reject. Untextured meshes use white texels. Texture IDs may be single or per-triangle (0xffffffff,
as in the stock supply center, leaves a face untextured), preserving face indexing and
contiguous binding runs. UVs use original `U, 1.0f - V` arithmetic. The body uses
white ambient/diffuse, zero emissive, opacity one, ONE/ZERO blending and depth
writes. The muzzle uses zero diffuse, white emissive, opacity zero, ONE/ONE blending
and no depth writes. Both use LEQUAL. Opacity zero does not hide additive RGB.
Alpha test retains the original 0x60 GREATEREQUAL reference. A pass's per-vertex
DCG/DIG/SCG color arrays are read past (the vertex material's colors draw), and an unlit
PriGradient DISABLE shader draws the texture full bright, without lighting (the power
plant's control rod glow). Other
shader/mapping/detail/prelit branches reject, as does per-face UV remapping;
a texture's info chunk (mip levels, colormap/bumpmap type, as on the stock airfield) is
read past. Geometry-only synthetic
models retain the diagnostic white fallback.

TGA support is uncompressed 24/32-bit truecolor, no palette/interleave; it converts
BGR(A) to RGBA, preserving 32-bit alpha. `TextureLoadTaskClass` toggles YORIGIN
before `Targa::Load`; `Open`'s already-open return retains that toggle, and
`Load_Image` normalizes the resulting X/Y origin flags. Thus uploaded row zero is
top-left, including for the installed bottom-left TGA. DDS support is 2D,
power-of-two DXT1 with complete blocks and a validated stored mip chain. CPU pixel
expansion retains original 565 shifts (no bit replication), 255-sum/256 integer
color interpolation and transparent selector behavior. This follows the original
**software fallback**, not hardware compressed-texture sampling.

The viewer uploads the top mip once per texture and shares it across both actors.
It uses repeat U/V defaults, linear filtering, original diffuse/emissive/opacity,
and the supported depth/blend flags. The immutable draw plan is prepared on both
headless and graphical paths; opaque batches precede additive batches and preserve
original face order within each run. Health zero tints the model gray; house-color
meshes use the player's color ([VIEWER](VIEWER.md#stock-interface)). Original ambient
lighting, specular, anisotropy/mip filtering, palette texture remapping, culling and
complete draw-state visibility remain outside this subset. The muzzle mesh appears
on the observed shot frame, including projectile launches and misses, following
`W3DModelDraw::doWeaponFireFX`'s one-client-frame visibility. Recoil and weapon FX
remain unported; no substitute shot lines or hit-color flashes are drawn.

The UV reader, RGB565/Combine_Colors helpers and the DXT1 branch of `Get_Pixel` are
ported from the source. Synthetic Rust tests cover TGA channels/alpha/all origins,
malformed lengths/dimensions/mips, VFS DDS preference/fallback, material counts/IDs
and unsupported branches; no stock pixels enter fixtures. Naga validates shaders and
checks host/shader vertex locations, types and uniform sizes without a GPU. GPU
execution, texture appearance and stock executable behavior are not verified by
agents.

Texture limits: 32 MiB per stored file, 4,096 per dimension, four million pixels
per image, 64 texture references per mesh and 64 MiB aggregate decoded model
texture bytes. A present but unsupported/corrupt DDS fails explicitly instead of
silently falling back to TGA. This is bounded subset rejection, not original
malformed-input/failure-recovery parity.

## Original raw idle animation subset

The explicit preview selects installed `AIRngr_SKL.AIRngr_STA` from
`art/w3d/airngr_sta.w3d`: raw W3D animation 4.1, 168 frames at 30 fps, 48 channels
(X/Y/Z/quaternion on 12 pivots). Stock Ranger default W3DModelDraw references this
clip alongside other idles with `AnimationMode = ONCE`. The preview deliberately
selects and loops one clip; original weighted/random idle choice, ONCE completion
and reselection are not claimed. It is not an original attack or death pose.

```bash
# Sample selected poses headlessly (repeat --frame to batch samples):
./target/release/rsage --json assets animation \
  --frame 0 --frame 30 --frame 83.5 art/w3d/airngr_sta.w3d
```

`Animatable3DObjClass::Anim_Update` dispatches raw clips to the specialized
`HTreeClass::Anim_Update(HRawAnimClass*)`. This path rounds frame with nearest-even
`Float_To_Long`, resets rounded frames >= NumFrames to zero and performs no
interpolation. Root-local animation is ignored. Each later pivot composes its
parent with the original base transform, applies channel translation in local
axes at scale one and postmultiplies a channel quaternion matrix if present.
Quaternions are not normalized. Missing/out-of-window translation channels use
zero; out-of-window quaternion channels use identity. Duplicate channel bindings
retain the last assignment. Original channel loading skips exporter excess bytes;
reported padding/trailing bytes are not mistaken for samples. The original
`Do_Data_Compression` returns immediately, so its inactive conversion is excluded.

The preview's LOOP progression retains the original NumFrames-1 subtraction and
second-overrun reset. Combat feeds deterministic frame-rate/30 deltas for every
observed simulation tick, even when several ticks pass between redraws. Pause,
single-step, playback speed and restart therefore produce the same poses at the
same ticks. Standalone viewing supplies a presentation clock only. The existing
base pose, scale, texture bindings and core positions stay available; one shared
clip/phase and posed vertex upload serve both diagnostic actors. CPU-deformed
positions/normals update the existing vertex buffer; original UVs and triangle
bindings are retained. Attack/death state selection and independent actor phases
remain subsequent host work, outside authoritative simulation.

`assets animation` reports verified clip source/file hashes, names, frame rate,
channel spans/types/pivots and exporter-excess lengths, plus requested/rounded
sample frames and posed bounds. Samples contain no
serialized stock vertex/channel arrays. It supports at most 512 requested samples
and four million total sampled vertices per batch. Raw files are limited to 32 MiB,
65,536 frames, 240 fps and 16,384 channels. Only 4.1 raw X/Y/Z and quaternion
channels are supported; compressed, Euler, bit/visibility, pre-3.0 fixup, missing
pivot and mismatched-hierarchy paths reject explicitly. This is bounded subset
handling, not original malformed-file recovery parity. Original visibility is
implicitly true for this clip, which has no visibility channels.

The MotionChannel loader/vector/quaternion readers, raw HTree update and the selected
LOOP branch are ported from the source. The main turret's default-state `Turret` and
`TurretPitch` bones use `handleClientTurretPositioning`'s `Control_Bone` rotations:
Z by the AI angle plus `TurretArtAngle`, Y by `-(pitch + TurretArtPitch)`.
Controls postmultiply each pivot and carry its children, including
on models without clips via a bind pose. Alternate turrets, condition-specific
turret bones, recoil, scale changes and visibility channels remain unported.
Synthetic tests cover embedded clips, malformed channels and
retained exporter excess; the viewer test checks the upload layout. Clock tests cover
pause, batched redraws, speed-independent ticks and restart. Synthetic checks use
the model pipeline's actual buffer descriptors to verify that every attribute fits
within its stride and that vertex/instance strides match the uploaded Rust types;
the pipeline derives both strides from those types. Shaders and upload layout are
checked without a GPU. These are source-derived CPU and headless
presentation checks, not GPU/stock executable or full original animation system
compatibility.

## Per-actor rifle-fire preview

Every viewer scenario binds per-unit clips from object conditions (D29).

The installed Ranger's first W3DModelDraw selects `AIRngr_SKL.AIRngr_ATA` with
`AnimationMode = LOOP` for plain `USING_WEAPON_A`. Its raw clip has six frames at
30 fps and 50 channels.
The shared typed template loader resolves this reference and mode from VFS INI
data. Other models with an unambiguous default and plain idle, firing, moving or
dying clip use the same per-object animation tracks. Full condition matching and
inheritance remain unported.

`Object::adjustModelConditionForWeaponStatus` projects primary weapon use from the
last-shot frame, attack state, reload and delay. Ranger's `USING_WEAPON_A` loop
continues through reload and between shots and stops when the attack ends. The
Missile Defender's more specific `FIRING_A` selects `NITHNT_SKL.NITHNT_ATA` in ONCE
mode on the shot frame. Its `BETWEEN_FIRING_SHOTS_A` state waits for that clip when
`WaitForStateToFinishIfPossible` matches the firing state's `TransitionKey`, then
returns to idle; stopping or moving interrupts the wait. This ports the corresponding
`W3DModelDraw` wait rule for these plain states, not its whole state machine.

Each simulation tick advances client tracks outside World, even without redraws;
pause/step/speed/restart preserve poses and checksums. The first explicit idle and
dying clips are selected without client randomness. Stand/fire transition clips,
compound and injured states, random clip/speed selection, recoil, particle trails,
impact FX and death callbacks remain unported.

## Run animation

Object worlds also play the Ranger's plain `MOVING` condition state,
`AIRngr_SKL.AIRngr_RNA` (LOOP, 56 frames at 30 fps) with its `DistanceCovered` of 30
read from the same draw module. The track selects it while the AI's
MODELCONDITION_MOVING flag is set (the original sets it on path following and clears
it after a quarter second blocked) and the unit is not using its primary weapon;
fire wins over MOVING. `W3DModelDraw::adjustAnimSpeedToMovementSpeed` is ported:
each tick the frame-rate multiplier becomes natural duration / (distance ÷ physics
speed × MSEC_PER_LOGICFRAME_REAL), kept while speed is zero; a clip change restarts
at frame zero with multiplier 1. CLIMBING, MOVING|ATTACKING aliases, injured run
clips, stand/run transition clips and client random speed remain unported.

Decoded clips, textures, indices and material bindings are shared. CPU poses feed
separate contiguous vertex regions for each actor, with shared indexed draws and
matching instance indices. Opaque/additive ordering is shared across actors. Existing top-level animation reports
still describe the explicit idle reference; `rifle_clip`, `actor_poses` and
`actor_animation_trace` describe the actual per-actor preview.

Evidence: synthetic tests cover independent IDs, repeated shots, firing-clip completion
between shots, interruption, idle return, health zero, pause, sparse redraws/speed/restart
and draw offsets. Local integration checks the stock Missile Defender clip and wait key. This is source-derived
CPU sampling and a synthetic binding; it is not GPU, original draw-state or
stock-executable verification.

The schema-2 object scenario now consumes object condition inputs instead of the
shot-event timeout. It shares the same raw clips/sampler and per-actor buffer
layout. Redraws reuse pose buffers. [OBJECTS](OBJECTS.md) owns that path's scope and evidence.

## Static dozer

The unified scenario viewer reads AmericaVehicleDozer's W3DTruckDraw default model,
AVCONSTDOZ_A. Its idle/movement states have no animation clip, so it uses shared
static geometry with authoritative per-instance positions and yaw. Suspension,
track scrolling, construction animation and full draw-state selection remain open.
The required alpha material uses original SRC_ALPHA/ONE_MINUS_SRC_ALPHA factors
for both color and alpha, with its depth-write mask. Stored specular colors are
inactive because the accepted shader disables the secondary gradient (the original
sets SPECULARENABLE false). Opaque geometry precedes blended batches; original
transparent sorting is not claimed.

DDS DXT5 decoding follows the original Get_Pixel CPU fallback, including rounded
alpha interpolation and the 255-sum/256 color helper. Headless viewer checks cover static buffers, alpha/depth bindings, per-tick world agreement
and restart. This is source-derived/stock-data evidence, without GPU or stock
executable verification.

Completed stock power-plant draw groups and their required material/shader arrays
are covered in [CONSTRUCTION](CONSTRUCTION.md#presentation-and-demo). Construction
meshes, cranes and normal plant animation remain unported.

## Condition models

The first W3DModelDraw keeps every ConditionState in order
(`W3DModelDrawModuleData::parseConditionState`). Each state has its condition flag sets
(a line such as `REALLYDAMAGED RUBBLE` is one set, AliasConditionState lines add sets,
and NONE is empty) and its Model, inherited from DefaultConditionState when absent.
IgnoreConditionStates is kept as well. A drawn static object picks its model each
frame with `findBestInfo`: after clearing ignored flags, `SparseMatchFinder` takes the
state set sharing the most of the object's flags, then the one with the fewest flags
the object lacks, trying each state's sets last first. The viewer derives DAMAGED,
REALLYDAMAGED or RUBBLE from the body damage state (`Drawable::setBodyDamageState`;
fogged ghosts use their frozen health), NIGHT under the map's night lighting, and
POWER_PLANT_UPGRADED once the upgrade completes, and WEAPONSET_PLAYER_UPGRADE
for an upgraded weapon set on a visible object. Every non-default condition model
loads up front, so a damaged power plant draws ABPWRPLANT_D and a burning one
ABPWRPLANT_E.

Source-derived synthetic `condition_models_match_most_flags_then_fewest_extra` checks
the matching over the power plant's states, and
`stock_power_plant_condition_models_parse` checks the stock parse and model. Animated
(posed) templates keep their base model; other condition flags (MOVING, firing,
construction, SNOW, garrison and door states), per-state animations, transitions and
upgrade-driven visibility overrides remain unported.

Static matched states apply HideSubObject/ShowSubObject with the original
`parseShowHideSubObject` inheritance: names are case-insensitive, repeated names
replace their hide bit in place, and None clears the inherited list. As in
`doHideShowSubObjs`/`doHideShowBoneSubObjs`, a named mesh and meshes attached to
its bone's descendants change visibility in list order; meshes sharing its bone
are not descendants. Orphan fog ghosts use their matched state's visibility too.
The client uploads a per-instance mask for the first 32 meshes; larger models,
animated models, additional draw modules, UpgradeSubObject overrides and visibility
persistence between states on a reused render object remain boundaries.

Source-derived synthetic assertions in
`named_templates_share_cached_data_and_reject_unknown_blocks` cover inheritance,
aliases, replacement and clearing. `hide_show_subobjects_follow_descendants_and_order`
checks descendant propagation and overrides with synthetic hierarchy/name inputs
on locally loaded meshes. The material-layout and shader validation tests check
the host/shader mask inputs headlessly; these are not graphical runtime evidence.

## Shadows

Templates with `Shadow = SHADOW_DECAL` (stock USA infantry: 14 × 14 `ShadowI`) get
`W3DProjectedShadowManager::addShadow`'s decal. The texture is ShadowTexture plus `.tga`
(ThingTemplate::validate defaults to `shadow`, or `shadows` for boxes), with clamp
addressing and no mips. A zero ShadowSize uses the model's bounding box. The V size is
stored negative and ShadowOffset in texture units. Each frame `queueDecal` covers the
height samples under the rotated box (along the owner's x axis, v at -90°, at most 104
samples a side) 0.1 above the ground, projects UVs from the owner and splits cells on
the unflipped diagonal. `flushDecals` multiplies the frame by the texture
(`_PresetMultiplicativeShader`). Hidden and fogged owners cast none
(`enableShadowInvisible`). DoShadow trees (`drawTrees`) add `shadow.tga` decals sized by
their model box's X plus Y extents, except while falling or down. Decals draw after the
terrain passes and before trees and objects.

Source-derived synthetic `decal::tests` check the sample coverage, height, UVs at two
facings and the size and offset storage. `stock_ranger_decal_and_tree_shadow_settings`
checks the stock Ranger and dogwood settings and textures.

`Shadow = SHADOW_VOLUME` templates (most USA vehicles, aircraft and structures) get
`W3DVolumetricShadowManager::addShadow`'s caster. `W3DShadowGeometry::initFromHLOD`
takes every posed mesh except skins and alpha-blended meshes without
W3D_MESH_FLAG_CAST_SHADOW, welds exactly coincident vertices, and links each
triangle to at most three neighbors sharing an opposite-running edge (back-to-back
faces excluded). ShadowSizeX is the sun's minimum elevation (`tan`, 45° for the
Crusader and Humvee). The sun is 10,000 units back along the first object light.
Each frame (`Update`), every drawn, unfogged caster takes its extrusion floor:
airborne objects (2 or more off the ground) reach the terrain's lowest point plus
0.1; immobile ones use `updateOptimalExtrusionPadding`'s corner rays and terrain
samples, which also clamp the elevation at cliff edges; others take 0.1.
`updateMeshVolume` then sizes the extrusion so the mesh box's top corners reach
the floor. `buildSilhouette` keeps the edges between light-facing and other
triangles, oriented by the lit one, plus lit triangles' neighborless edges, and
`constructVolume` extrudes each edge into a side quad. `renderShadows` counts the
volumes in the stencil without color or depth writes: camera-facing faces
increment and the others decrement, saturating. `renderStencilShadows` then
multiplies the frame by the map's shadow color (default `0x7fa0a0a0`) wherever the
count is at least 1, after the objects and before particles.

Source-derived synthetic `shadow::tests` check welding, neighbors, a closed cube
silhouette, the extrusion length, the elevation clamp, the sun and the floor rule.
`stock_crusader_volume_counts_one_inside_its_shadow` puts a stock Crusader under
Tournament Desert's sun and camera and shows that the eye-to-ground stencil count is
positive inside its shadow and zero outside, which fixes the camera-facing winding.
`stock_volume_casters_and_length_scales` checks the stock caster settings. GPU
output is unverified headlessly. Not ported: animated poses (turret, barrel and
recoil transforms use the bind pose), the view-frustum update culling, the
player-color occluder stencil bits, alpha and additive decals, and bridge layers.

