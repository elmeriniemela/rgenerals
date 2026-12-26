# USA models, lighting and materials

The USA skirmish game client draws stock models with their original materials, house
textures, mip chains and object light environments. The Ranger supplies a small
inspection example: its original skeleton, textures and condition-driven
idle/rifle-fire/run clips are available in every map
scenario ([GAME](GAME.md)). The CLI and game client use the same bounded W3D reader
and base-pose builder, outside authoritative gameplay. Raw and compressed clips
share the model sampler, including bone visibility. A single clip can be embedded
beside a model's hierarchy and meshes, as in the
[construction scaffolds](CONSTRUCTION.md#presentation-and-evidence); ambiguous
multiple clips still reject.

```bash
./target/release/rgenerals-cli --json assets model \
  art/w3d/airngr_skn.w3d
```

`AmericaInfantryRanger` in stock `data/ini/object/americainfantry.ini` selects
`AIRngr_SKN` in its default W3DModelDraw condition. Its idle animations reference
`AIRngr_SKL`; the W3D HLOD itself names that skeleton. The loader resolves the
hierarchy file through the same verified VFS, including base-game fallback and
Zero Hour overrides. As in `GameFileClass::Set_Name`, a model, hierarchy or clip
under `Data/English/Art/W3D` wins over `Art/W3D` (the Toxin Terrorist's
`UITRST_SKNP`). A model or clip the original's asset manager cannot create
either stays undrawn or unanimated without a game client diagnostic: a missing file, a
model with nothing visible (the box-only `EXAMineGroup`) or a file without an
animation (stock INI clips such as `NVCBOMBER_D.NVCBOMBER_D`); a morph animation
is still reported as unsupported. Evidence: local integration
`stock_models_the_original_cannot_create_are_skipped_silently`. This asset inspection is separate from the live game client's
[condition-state selection](#condition-models).

The local model contains a 172-vertex / 155-triangle skinned body and a
12-vertex / 6-triangle rigid muzzle-effect mesh, with 16 skeleton pivots. The
collision `PICKBOX` is inventoried and omitted from drawing. Original Ranger
materials and textures are supported as described below. The muzzle mesh shows
using the draw module's firing and recoil controls. The idle clip uses the original
animation data below.

## CLI inspection

The CLI reports both asset sources and file hashes, recursive chunk inventory, mesh
counts, pivot metadata, HLOD attachments, omitted subobjects and posed bounds. Texture
metadata includes verified source/path, dimensions, stored/decoded mip counts, the
file hash and failed load attempts. Generated missing textures have no file source
or hash. Material metadata includes original shader bytes, colors/opacity and
per-triangle texture IDs. Vertex/index/UV/pixel arrays are not serialized.

`HTreeClass::read_pivots`, `Base_Update`, `Build_Matrix3D`, `Matrix3D::Translate`,
`Multiply`, `Transform_Vector` and `MeshGeometryClass::get_deformed_vertices` are
ported from the source (the preserved `ALLOW_TEMPORARIES` arithmetic branch).
Synthetic tests reject malformed chunks, indices, pivots and float values. No stock
bytes enter fixtures.

A W3D file with meshes but no HLOD (the tank shell `AVTankShel`) loads as a bare mesh
on the identity pivot, as `Create_Render_Obj` builds it. Pristine bone queries on
these meshes return no named pivots instead of requiring an HLOD; stock Silent River
and Tournament Plains use this path. Source-derived synthetic evidence:
`w3d::pristine_bones_accept_bare_meshes_without_inventing_named_pivots`. Tank tread mappers
(`AVLeopard`) scroll using the original rates and synchronized W3D time.

The user assesses appearance in the game client. Source-derived rendering and local integration evidence do
not establish full runtime compatibility with the original executable.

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

The game client preserves model scale, maps original XYZ to GPU XZY and places the
model at the map's central grid sample, aligning its minimum Z above that sample.
This is labeled presentation-only placement, not object creation, terrain collision
or a gameplay height query. A static GPU buffer holds the posed mesh; camera and
shading never enter simulation state. Runtime LOD selection and full render-object
behavior remain open; lighting/materials, animation, condition models and shadows
have their own sections below.

The combat game client reuses this geometry for two instances following shared-core
health/attack events, with display-only placement; see [GAME](GAME.md).
The live game client uses the [condition animation state machine](#condition-models).

## USA lighting, materials and textures

The installed body binds `ZHCA_AIRanger.tga`, a 64×64 32-bit truecolor TGA. The
muzzle mesh binds `MuzzFlsh_front.tga` and `MuzzFlsh_side.tga`; the original loader's
DDS preference resolves those to 64×64 DXT1 files with seven stored mips. All
three texture dependencies stay in the original installation, accessed through
VFS. Decoded pixels exist only in memory, and reports contain metadata.

The W3D path retains one to four material passes with up to two texture stages per
pass, including the USA power plant's glow layers, command-center alpha details,
Sentry Drone reflections and fountains. Each stage keeps its UVs, mapper, sampler
flags and single/per-triangle texture bindings through animation. Each pass keeps
its vertex materials and shader. Material/shader IDs may be single or
per-vertex/per-face; triangles with mixed vertex materials reject.
Texture IDs may be single or per-triangle (0xffffffff leaves a face untextured),
preserving face order and contiguous runs of both stage bindings. Absent stages and
unbound textures use white texels; disabling texturing or leaving stage zero unbound
also disables stage one. Both current and obsolete texture-coordinate chunks use
original `U, 1.0f - V` arithmetic; non-finite UVs, as in the stock Raptor, become
zero. DCG selects the shared DX8 diffuse vertex colors; DIG modulates
their RGB while retaining alpha. SCG and length-checked per-face UV remapping IDs
are ignored by the original DX8 path.

Ambient, diffuse, emissive, specular, shininess and opacity retain their material
values; finite opacity is not restricted to 0..1. File Translucency and PostDetail*
fields are ignored by `Parse_W3dVertexMaterialStruct` and `Convert_Shader`.
With a bound stage-zero texture, PriGradient DISABLE selects its RGBA directly,
including the control rod glow; untextured meshes retain their diffuse lighting.
Stage one's DetailColorFunc and DetailAlphaFunc reproduce the thirteen color and
four alpha operations, saturating each texture stage. SecondaryGradient enables
specular after the cascade; alpha testing uses its resulting alpha. All four source
and six destination blend factors and eight depth comparisons from `ShaderClass`
retain their depth-write flags. This includes screen-blended cathedral windows,
the pyramid's ZERO/SRC_COLOR blend and ALWAYS-depth locaters. GPU pipelines cover
only states used by each model and its stealth copies. Opacity zero does not hide
ONE/ONE additive RGB. Alpha testing uses the original 0x60 GREATEREQUAL reference.
Back faces are culled unless the mesh declares
TWO_SIDED. Only MUZZLEFX subobjects follow the muzzle visibility gate; other
additive surfaces remain visible. Muzzle visibility and barrel recoil follow
[weapon draw controls](#condition-models); weapon FX use the
[particle pipeline](GAME.md#particles).

`LightEnvironmentClass`, `RTS3DScene` and `DX8Wrapper` supply the model lighting
rules: map object ambient plus three directional lights, GameData's time-of-day
infantry diffuse scales, standard map lights and enabled dynamic FX lights whose
spheres intersect the model. Selection ranks contributions at the transformed model center and retains
the strongest four, preserving ties. Weak point contributions fold into ambient;
point ambient and diffuse then use the original DX8 distance attenuation per
vertex. Only the strongest light supplies white specular, with the fixed-function
infinite-viewer half vector. ReceivesDynamicLights opts objects out of pulses;
standard lights still apply. Standard lights retain map file order, preceding the
dynamic list. `W3DTerrainVisual` sets their far ranges without enabling
`LightClass::FAR_ATTENUATION`, so their center ranking and ambient remain
unattenuated, while DX8 vertex lighting still uses those ranges. Negligible diffuse
rejects a model light even when its ambient is nonzero. Optimized props and trees
retain their original global-only lighting. The script infantry override replaces
the time-of-day scale for infantry global diffuse only; see
[SCRIPTS](SCRIPTS.md#faction-script-calls).
Fogged building snapshots use fixed, fog-scaled global lighting, without point
lights or advancing texture animation. Lights and texture time stay outside the
authoritative world.

`mapper.cpp` supplies UV, SCALE, LINEAR_OFFSET, ENVIRONMENT, CHEAP_ENVIRONMENT and
GRID mapping independently on both stages. Linear offsets advance at the original
negative rates on the 33 ms W3D clock, wrapping or applying ClampFix. Environment
mappers project the reflection
vector or normal into camera space. GRID uses FPS, Log2Width, Last and Offset,
truncating the millisecond frame period, wrapping forwards or backwards and freezing
at zero FPS. Its matrix translates UVs without scaling them, as on the EMP sphere.
Invalid shifts, overflowing frame ranges and zero-length periods reject explicitly.
`W3DAssetManager` supplies house recoloring on either stage:
ZHCA's non-opaque alpha mask selects HSV hue/saturation replacement while retaining
value, then makes every texel opaque; ZHCD rewrites its first sixteen palette
pixels. Recolored textures regenerate their mips. HOUSECOLOR mesh materials replace
ambient and diffuse with the owning player's color. Texture array layers retain
the original plus the stock multiplayer colors, shared across instances. The color is
the object's indicator color (a script's custom color, else its apparent owner's,
night colors on night maps) when the model is made (W3DModelDraw's m_hexColor); a
later change (capture, defection, custom color) recolors the model only when its
draw module sets OkToChangeModelColor, so a sedan turned car bomb keeps its old color
(`installed_team_preparation::stock_defected_models_recolor_only_when_allowed`).

TGA support is raw or RLE 24/32-bit truecolor, no palette/interleave; it converts
BGR(A) to RGBA, preserving 32-bit alpha. `TextureLoadTaskClass` toggles YORIGIN
before `Targa::Load`; `Open`'s already-open return retains that toggle, and
`Load_Image` normalizes the resulting X/Y origin flags. Thus uploaded row zero is
top-left, including for the installed bottom-left TGA. `Targa::DecodeImage` RLE
packets may cross rows before origin normalization. DDS support is 2D,
power-of-two DXT1/DXT3/DXT5 with complete blocks and a validated stored mip chain.
DXT1/5 CPU pixel expansion retains original 565 shifts (no bit replication),
255-sum/256 integer color interpolation and transparent selector behavior, following
the original **software fallback**. DXT3 uses four-color blocks with explicit
four-bit alpha, as in the original compressed-surface path; its original software
fallback is unimplemented. See Microsoft's
[DXT alpha format description](https://learn.microsoft.com/en-us/windows/win32/direct3d9/textures-with-alpha-channels).

`DDSFileClass` substitutes the last three filename bytes with `dds`, regardless of
extension; the uncompressed loader then tries the requested name as TGA. A missing
or invalid DDS can recover through that TGA. If neither loads,
`TextureLoadTaskClass::Apply_Missing_Texture` supplies `MissingTexture::_Init`'s
128×128 RGBA (255, 0, 255, 127) surface and mips, preserving model geometry. The
unused embedded missing-texture bitmap is not copied. The port fills every row
deterministically instead of retaining the source's final uninitialized row.
Failed attempts remain metadata; valid unsupported formats still reject explicitly.

For mipmapped DDS, `DDSFileClass` drops the last two stored levels (or retains one
when at most two are stored). `Begin_Compressed_Load` further caps the chain when
either dimension reaches four. No lower levels are synthesized. The game client generates
byte-space box mips for TGA and recolored textures. Sampling uses linear magnification,
minification and mip interpolation, with texture-info ClampU/ClampV, NOLOD and
maximum-mip flags. The immutable draw plan is prepared on both headless and
graphical paths; opaque batches precede blended batches and preserve original face
order within each run. Presentation health tints remain game client behavior
([GAME](GAME.md#stock-interface)). A stealthed object's translucent and heat vision
copies follow every model's opaque draws, in the batch's alpha-blend (additive kept)
and additive no-depth-write pipelines ([ATTACK](ATTACK.md#stealth)).

Remaining boundaries are prelit meshes, alternate shared color arrays, bump
mapping, other mapper classes, anisotropy and
complete render-object/LOD semantics. Unsupported material branches reject
explicitly. The local stock inventory reaches no prelit, alternate color or bump
branches; its used material branches are supported. DXT2/4, uncompressed DDS,
paletted/grayscale/16-bit TGA and device-specific format/reduction choices remain
unsupported. Software decoding and
wgpu fixed-function emulation do not promise identical hardware sampling or
floating-point output.

The UV reader, RGB565/Combine_Colors helpers and the DXT1 branch of `Get_Pixel` are
ported from the source. Synthetic Rust tests cover TGA channels/alpha/all origins,
RLE packets, DXT3 alpha, original mip selection, malformed lengths/dimensions/mips,
VFS DDS preference/TGA/missing recovery and extension handling, material counts/IDs
and unsupported branches, independent stages and mapper arguments, GRID reset and
timing parameters, shader factors, multipass DCG/DIG sharing, house recoloring and mip
generation. No stock pixels enter fixtures. Source-derived light tests check
selection, weak-light folding, infantry scales and point parameters. Naga validates
shaders and host/shader vertex, storage and uniform layouts without a GPU. Local
integration tests prepare the stock USA catalog, retain animation source indices
across passes, freeze fog snapshots and exercise the skirmish's CPU write budget
and windowless GPU draw path. They do not assess the appearance.

The local-integration test
`w3d::material_inventory_tests::stock_material_inventory_reports_used_and_rejected_branches`
in `rgenerals-assets` inventories every mesh-containing stock W3D file through VFS.
It writes material metadata, model paths, texture recoveries and grouped load boundaries to
`artifacts/w3d-material-inventory.json`, without copying model or texture bytes.
Separate animation/hierarchy files and unreadable chunks are listed separately.
The top-level chunk kinds no loader reads (`w3d::READ_CHUNKS`) join the game client's
[presentation-gap inventory](GAME.md#presentation-gaps).
Explicit INI model references identify affected definitions; their absence does not
prove an export unused, since maps and scripts can load models directly. Local
integration covers all nine installed DXT3 textures and the WorldBuilder light
models, China power-plant snow variants, affected civilian buildings and exports
with absent `.jpg`/`.bmp` dependencies. These use missing-texture recovery without
discarding the model. The remaining mesh-load boundary is `prg01.w3d`, with no
visible supported meshes.
Stock preparation tests cover the command center, drone, airport, fountain,
cathedral, Sneak Attack, pyramid, locater and EMP materials without a GPU.

Texture limits: 32 MiB per stored file, 4,096 per dimension, four million pixels
per image, 64 texture references per mesh and 64 MiB aggregate decoded model
texture bytes. DDS headers and exact stored payload lengths are checked before
decoding. Oversized files, VFS read failures and valid unsupported formats still
reject; malformed content uses bounded recovery. Original unchecked reads,
uninitialized surface contents and device-dependent conversions are not reproduced.

## Original raw idle animation subset

The asset inspector samples installed `AIRngr_SKL.AIRngr_STA` from
`art/w3d/airngr_sta.w3d`: raw W3D animation 4.1, 168 frames at 30 fps, 48 channels
(X/Y/Z/quaternion on 12 pivots). Stock Ranger default W3DModelDraw references this
clip alongside other weighted idles with `AnimationMode = ONCE`. The live game client
uses the [condition animation state machine](#condition-models) for idle selection,
completion and reselection.

```bash
# Sample selected poses headlessly (repeat --frame to batch samples):
./target/release/rgenerals-cli --json assets animation \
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
bindings are retained. The live game client uses independent per-actor phases and the
[condition state machine](#condition-models), outside authoritative simulation.

`assets animation` reports verified clip source/file hashes, names, frame rate,
channel spans/types/pivots and exporter-excess lengths, plus requested/rounded
sample frames and posed bounds. Samples contain no
serialized stock vertex/channel arrays. It supports at most 512 requested samples
and four million total sampled vertices per batch. Raw files are limited to 32 MiB,
65,536 frames, 240 fps, 16,384 channels and eight million decoded scalar values.
The reader accepts 4.1 raw X/Y/Z and quaternion channels, raw bit visibility and the
compressed formats below. Cross-hierarchy clips resolve their declared skeleton
through verified model/animation files or the VFS and validate channels against
that source pivot count. HTree sampling applies channels by index to target pivots;
source-only indices are ignored and target-only pivots retain base transforms.
Separately loaded source skeletons retain path, source and SHA-256 provenance.
Euler channels, pre-3.0 fixup, missing declared skeletons and out-of-source-range
channels still reject explicitly. This is bounded subset handling,
not original malformed-file recovery parity. Ranger idle visibility is implicitly
true because that clip has no visibility channels.

The MotionChannel loader/vector/quaternion readers, raw HTree update and the selected
LOOP branch are ported from the source. The current condition state's main-turret
`Turret` and `TurretPitch` bones (inherited from the default state, so the TOW
Humvee's WEAPONSET_PLAYER_UPGRADE state turns TurretUp01), in the body draw module or
any further W3DModelDraw (the Strategy Center's ABStrategy_A8 gun,
`strategy_center_gun_turret_poses`), use `handleClientTurretPositioning`'s
`Control_Bone` rotations: Z by the AI angle plus `TurretArtAngle`, Y by
`-(pitch + TurretArtPitch)`. Controls postmultiply each pivot and carry its children,
including on models without clips via a bind pose. Weapon FX bone positions still
read the default state's main turret. Each state's AltTurret, AltTurretPitch and their
art angles (`m_turrets[1]`, only the scripted USA battleships) pose the same way with
TURRET_ALT's angle and pitch (`battleship_alt_turret_poses_with_its_own_aim`).
Synthetic tests cover embedded clips, malformed channels and
retained exporter excess; the game client test checks the upload layout. Clock tests cover
pause, batched redraws, speed-independent ticks and restart. Synthetic checks use
the model pipeline's actual buffer descriptors to verify that every attribute fits
within its stride and that vertex/instance strides match the uploaded Rust types;
the pipeline derives both strides from those types. Shaders and upload layout are
checked without a GPU. These are source-derived CPU and headless
presentation checks, not GPU/stock executable or full original animation system
compatibility.

## Compressed animation and visibility

`HCompressedAnimClass::Load_W3D` accepts compressed version 0.1 with timecoded or
adaptive-delta channels from `w3d_file.h`. Timecoded motion linearly interpolates
vectors between keys; the next key's binary-movement flag holds the previous value
until that key. Quaternion interpolation follows `Fast_Slerp`'s hemisphere choice,
near-equal linear branch and `WWMath::Fast_Sin`/`Fast_Acos` table formulas, without
normalization. Adaptive channels expand signed low/high nibbles in interleaved
16-frame component packets. The first 16 filter coefficients are generated from
`motchan.cpp`; the remaining entries use its sine formula, multiplied by the
channel's Scale. Sampling interpolates decoded adjacent frames and clamps beyond
the final frame. Decoding is bounded and stateless, without the original mutable
two-frame decompression cache or malformed-file recovery behavior.

The generic HTree path retains fractional compressed frame time; the raw path
keeps nearest-even integer frames and its wrap-to-zero rule. Raw `BitChannelClass`
visibility reads packed low-to-high bits and DefaultVal outside FirstFrame/LastFrame.
`TimeCodedBitChannelClass` selects the last reached timecode (or its first key
before the first timecode, as the source does, rather than DefaultVal). Duplicate
channels retain the last binding, the root stays visible, and controlled pivots
are forced visible by Capture_Update. Visibility does not propagate from parent
to child bones. As in `HLodClass::Update_Sub_Object_Transforms`, each mesh takes
animation visibility from its HLOD attachment bone, independently of vertex skin
influences. Pose upload suppresses animation-hidden meshes independently of explicit
HideSubObject state; ShowSubObject cannot override animation-hidden geometry.
An actor samples a pose only in the condition model its state selects (the slot
rule instances, shadows and fog ghosts share); its regions in the other condition
models keep their last pose until selected. Their instances are parked at
`terrain::PARKED` and get no draw call, and models without instances record no
commands (synthetic
`model::pose_tests::actor_vertex_regions_and_instance_indices_stay_aligned`). As W3D
culls render objects outside the view frustum, an independently posed instance whose
bind-pose bounding sphere, doubled for animation, misses the frustum gets no draw
call either (synthetic `terrain::tests::frustum_culling_keeps_spheres_reaching_the_view`);
shared-instance draws and shadow volumes are not culled. Pose upload skips models whose
pose revision is unchanged and otherwise compares only the actor regions posed since
the last upload, writing the 128-vertex blocks that changed through one reused staging
belt; instance buffers are written only when they change, parked placeholder instances
are not lit, and the frame reuses the instances computed while posing (synthetic
`model::tests::pose_uploads_skip_unchanged_regions`; local integration
`installed_team_preparation::pose_revisions_change_whenever_pose_vertices_do`, which
also resamples every drawn region from scratch, requires the same pose and keeps the
uploaded copy equal to the vertices). Fogged ghosts' frozen regions are compared
again only when a ghost snapshot is taken or dropped. Particle effect bones reuse the
last sample while its inputs repeat (local integration
`installed_team_preparation::reused_bone_samples_match_fresh_ones`).

Source-derived synthetic tests cover binary keys, quaternion interpolation,
16-frame packet boundaries, signed deltas, per-component packets, raw defaults,
truncation, frame rounding and controlled bones. Local integration
`stock_usa_compressed_idle_and_command_center_visibility_sample_headlessly` checks
AITECH_SKL.AITECH_STA fractional poses and the Air Force command center's embedded
bit channels. The USA skirmish preparation test also checks that both clips reach
the live condition-state binding; upload checks stay CPU-only. These are
source-derived and local integration evidence, without graphical or original
executable runtime verification.

## Per-actor combat animation

Every game client scenario uses the matched first W3DModelDraw state for each actor
(D29), through the [condition animation state machine](#condition-models).
The installed Ranger's `USING_WEAPON_A` selects `AIRngr_SKL.AIRngr_ATA` in LOOP
mode (six frames at 30 fps). `Object::adjustModelConditionForWeaponStatus` supplies
primary use, shot and between-shot conditions from the last shot, attack state,
reload and delay. The Ranger keeps firing through reload and between shots until
weapon use ends. The Missile Defender's `FIRING_A` selects `NITHNT_SKL.NITHNT_ATA`
in ONCE mode; `BETWEEN_FIRING_SHOTS_A` waits for the matching TransitionKey when
requested, while a different state can interrupt the wait.

Each logic tick advances client tracks outside World, independently of redraws;
pause, single stepping, speed and restart preserve the simulation checksum. Tracks
are retained by actor ID through deletion and production. Decoded clips, textures,
indices and materials are shared, while each actor has its own pose vertex region
and matching instance index. Inactive model variants retain off-screen placeholders
so switching a damaged model cannot shift another actor's vertex region.
`actor_poses` describes sampled primary-model poses. Clip visibility channels follow
the [shared sampler](#compressed-animation-and-visibility). No logic waits on a death
clip: the slow deaths keep their own timers ([OBJECTS](OBJECTS.md#infantry-death-lifecycle)).

## Run animation

The Ranger's plain `MOVING` state references `AIRngr_SKL.AIRngr_RNA` (LOOP,
56 frames at 30 fps), with DistanceCovered 30. MOVING comes from the AI's existing
model-moving flag (path following, cleared after a quarter second blocked).
Compound moving, injured, dying and primary-weapon conditions use the same sparse
state matching as structures, rather than a fixed idle/fire/run priority.
`W3DModelDraw::adjustAnimSpeedToMovementSpeed` scales playback by natural duration /
(distance ÷ physics speed × MSEC_PER_LOGICFRAME_REAL), retaining the multiplier at
zero speed. Entry frame and initial speed follow the state's animation flags and
speed range. Moving on an unpinched cliff cell adds CLIMBING (Colonel Burton), or
RAPPELLING while his locomotor backs down the face, kept when the unit stops there
(`AIInternalMoveToState::update`; `movement::colonel_burton_backs_down_a_cliff`). ATTACKING follows the attack state, and a flung corpse is
EXPLODED_FLAILING until it lands, then EXPLODED_BOUNCING (evidence
`combat::rocket_killed_ranger_is_flung`). `World::model_flags` lists these with the
docking conditions. A map whose WorldInfo `weather` is SNOWY sets SNOW on every
drawable (`Object::friend_bindToDrawable` with ForceModelsToFollowWeather), as the
map's night lighting sets NIGHT. A USA skirmish never reaches the other conditions:
SPECIAL_CHEERING needs a LAN or online game (`MSG_META_ALL_CHEER`), PREORDER the
original's Preorder registry key (`SkirmishGameOptionsMenu`) and DISGUISED GLA's
disguise (`StealthUpdate`). A missile jammed by China's ECM draws JAMMED
([PROJECTILE](PROJECTILE.md)).

## Static dozer

The unified scenario game client reads AmericaVehicleDozer's W3DTruckDraw default model,
AVCONSTDOZ_A. Its idle/movement states have no animation clip, so it uses shared
static geometry with authoritative per-instance positions and yaw; construction
clips use the shared condition inputs. W3DTruckDraw spins the TIRE bones by
TireRotationMultiplier × speed, steers the front pairs by calcPhysicsXformWheels'
smoothed wheel angle and raises each tire by its suspension height offset (front
offsets for the mid front pair, rear ones for the mid rear and mid mid pairs), with
Dust/DirtSpray/PowerslideSpray attached systems. A landing after more than three
airborne frames plays the truck's own copy of its TruckLandingSound; a powerslide
starts TruckPowerslideSound and ending it removes the sound. W3DTankDraw scrolls
TREADSL/TREADSR UVs per actor (their own mapper scrolling stopped) and runs
TreadDebrisLeft/Right while moving. The GLA Quad Cannon's W3DTankTruckDraw combines the
truck's tires and systems with drive-only tread scrolling:
- every TREADS mesh is a middle tread;
- its tires do not reverse when backing up;
- its mid tires never spin;
- tread debris is compiled out.

A civilian police car's W3DPoliceCarDraw holds its clip at `m_curFrame`. That frame
starts at a client-random 0..10 and advances a quarter frame per draw, wrapping at
the clip's end. An owned dynamic light eight above the car takes the frame's color
over a 3..20 far attenuation range. When the car goes, the light fades over five
frames. The original's ambient is half its diffuse; rgenerals's lights have one color
(`installed_team_preparation::stock_police_car_flashes_its_light`, local
integration). The chassis pitch, roll and height are the
[client physics xform](GAME.md#playing). Civilian and convoy trucks (BigRig,
TankerTruck, ConvoyTruck*) bend at their CabBone: the cab turns Rotate_Z by
CabRotationMultiplier times the wheel angle, clamped between straight ahead and the
angle to the AI path's cached point on path, and the TrailerBone by
-TrailerRotationMultiplier times the wheel angle, each closing RotationDamping of the gap
per frame (`stock_big_rig_articulates_its_cab_and_trailer`). Source-derived synthetic `draw_state::vehicle::tests` and
`sounds::tests::truck_landing_and_powerslide_sounds`, and stock-data headless
evidence (`dozer_tires_spin_and_crusader_treads_scroll_while_driving`,
`humvee_suspension_crusader_chassis_and_state_turret`).
The required alpha material uses original SRC_ALPHA/ONE_MINUS_SRC_ALPHA factors
for both color and alpha, with its depth-write mask. Stored specular colors are
inactive because the accepted shader disables the secondary gradient (the original
sets SPECULARENABLE false). Opaque geometry precedes blended batches; original
transparent sorting is not claimed.

DDS DXT5 decoding follows the original Get_Pixel CPU fallback, including rounded
alpha interpolation and the 255-sum/256 color helper. Headless game client checks cover static buffers, alpha/depth bindings, per-tick world agreement
and restart. This is source-derived/stock-data evidence, without GPU or stock
executable verification.

Completed stock power-plant draw groups and their required material/shader arrays
are covered in [CONSTRUCTION](CONSTRUCTION.md#presentation-and-demo). Construction
meshes and cranes follow that feature's lifecycle inputs through the shared sampler.

## Instance scale

Each drawable starts at its template's `Scale` (`m_assetScale`; the
InstanceScaleFuzziness term is commented out in the original). EMPUpdate replaces it
with the pulse's own scale (see [AIRCRAFT.md](AIRCRAFT.md#emp)). The scale multiplies
the instance's axes, so it also applies to picking. Shadows, decals and bone-attached
effects are not scaled.

## Condition models

The first W3DModelDraw keeps each ConditionState in source order, including alias
flag sets, its default-inherited Model, animations, mode, flags, speed range and
hide/show operations (`W3DModelDrawModuleData::parseConditionState`). TransitionState
entries are separate from ordinary matching and clear inherited transition/wait
keys. The first Animation or IdleAnimation line replaces inherited animations;
None clears them, and the third token repeats an entry for weighted random
selection (minimum one). Flag modifiers update inherited animation flags.

After IgnoreConditionStates clears ignored flags, `SparseMatchFinder` selects the
state with the most flags in common, then the fewest extra flags, trying each
state's aliases last first. The game client supplies body DAMAGED/REALLYDAMAGED/RUBBLE,
NIGHT, MOVING, DYING, FRONTCRUSHED/BACKCRUSHED, the current slot's
USING_WEAPON_x with FIRING_x/BETWEEN_FIRING_SHOTS_x/RELOADING_x/PREATTACK_x
(`WeaponSet::getModelConditionForWeaponSlot`), POWER_PLANT_UPGRADED and
WEAPONSET_PLAYER_UPGRADE. Entering PREATTACK sets the animation loop duration to
the remaining pre-attack frames, as `Drawable::setAnimationLoopDuration` does.
[Construction](CONSTRUCTION.md#presentation-and-evidence) supplies construction/sale
inputs and [production](PRODUCTION.md) supplies its published active/complete/door
phases. Fog model
snapshots retain their captured health. Every available condition and transition
model loads up front; Model None hides the actor. Default and damaged models use
the same per-actor sampling path, including the shared Ranger model.

The client state machine follows `setModelState`, `adjustAnimation` and
`doDrawModule`: duplicate pending requests keep the transition running; matching
WaitForStateToFinishIfPossible keys defer a request until completion; keyed
TransitionState clips run before their destination; another request can interrupt.
An animation-free state on the same model leaves the current clip running.
Random clip selection, weighted idle entries, idle reselection avoiding the previous
entry, RESTART_ANIM_WHEN_COMPLETE, speed ranges, RANDOMSTART, explicit first/last
frames and shared MAINTAIN_FRAME_ACROSS_STATES flags are supported with the original
precedence and frame-fraction formula. Client randomness is separate from World.
MANUAL, LOOP, ONCE, reverse and ping-pong modes follow
`Animatable3DObjClass::Compute_Current_Frame`, including looping at NumFrames - 1
and its oversized-delta fallback. Playback currently advances at logic-frame
boundaries. Source-driven sale duration overrides use setAnimationLoopDuration;
arbitrary script duration overrides remain open.

`Drawable::getShouldAnimate` and `setPauseAnimation` pause each draw independently:
AnimationsRequirePower defaults to Yes; No ignores power loss but still pauses for
hacking, paralysis, EMP, subdual and unmanned state. PRODUCED_AT_HELIPAD exempts
those non-power disables. Pausing switches to MANUAL at the current frame before
completion handling; resuming restores the saved mode. Both edges reset the rate
multiplier and ping-pong direction, as Set_Animation does. Model replacement resets
the pause latch; a clip change on the same geometry retains the original quirk of
restarting playback while that latch remains set. A script's
OBJECT_STATUS_SCRIPT_UNPOWERED pauses every draw that considers power, helicopters
included (`disable_types_preserve_helipad_and_power_precedence`).

The first draw, plain auxiliary modules and scaffolds share the condition parser
and sampler, with independent tracks and per-model actor regions. An invisible
default still retains its conditions/transition keys so erection and teardown can
run before changing geometry. Auxiliary production doors/cranes replace static
attachments. `PowerPlantUpdate::extendRods` sets POWER_PLANT_UPGRADING when
PowerPlantUpgrade completes or Overcharge turns on. After RodsExtendTime its update
swaps it for POWER_PLANT_UPGRADED, and turning Overcharge off clears both at once.
The rods module plays its clip once from the first frame, then holds the last
(local integration `control_rods_extend_after_the_upgrade`, including a damaged
plant's own rods model).
`BattlePlanUpdate` supplies the Strategy Center's three sets of door conditions and
its pack/unpack duration to the auxiliary animations. `ParticleUplinkCannonUpdate`
supplies UNPACKING, DEPLOYED and PACKING for the dish. `GarrisonContain` supplies
GARRISONED for occupied buildings, hiding fully stealthed garrisons from enemies.
`stock_strategy_center_plans_animate_auxiliary_draws` is local integration evidence
for the three plans' unpack, active and pack geometry and seven-second animations.

After each state's operations, `hideAllHeadlights` shows sub-objects whose name
contains HEADLIGHT (the Humvee's and Dozer's HEADLIGHT01) only at night, without
hierarchy propagation (stock integration
`humvee_suspension_crusader_chassis_and_state_turret`).

`parseShowHideSubObject` uses case-insensitive names, replaces repeated names in
place, and clears inherited operations for None. `doHideShowSubObjs` propagates a
named mesh's visibility to meshes attached to descendant bones, in operation order;
meshes sharing its bone are not descendants. Live actors retain condition visibility
while reusing a model and reset it on model replacement. Persistent
[upgrade overrides](UPGRADES.md#other-upgrade-modules) apply after these operations
on primary and plain auxiliary draws, including replacement models. An explicit
show does not undo animation-channel hiding. Independent pose regions apply
visibility for every mesh, including indices above 31. `W3DGhostObject` snapshots
retain the selected geometry, sampled animation frame and mesh visibility for
primary and auxiliary draws. Frozen vertex regions survive
live model changes and destruction; named `MUZZLEFX` meshes are suppressed as in
`W3DRenderObjectSnapshot`. Their lifetime follows the
[fog memory rules](GAME.md#playing).

A plain module with AttachToBoneInAnotherModule is an auxiliary draw offset by
`getAttachToDrawableBoneOffset`. That offset is the bone's pristine translation
in the first of the drawable's default models that has it (zero if none),
turned by the drawable's transform, physics xform included. The Technical's
gunner and gun sit on the truck's Dum_Turret this way, and their muzzle bones
carry the offset (local integration
`stock_technical_gunner_module_attaches_to_the_turret_bone`). The original
caches the offset once per module data from its public bones; rgenerals finds any
bone by name. Condition-specific and alternate turret bones remain boundaries. Shared bindings
also consume [transport/rappel](TRANSPORT.md#lifecycle) and
[parachute](AIRCRAFT.md#payload-delivery) conditions. Cliff-climbing/rappelling
and physical freefall after canopy destruction remain boundaries.

`WeaponFireFXBone`, `WeaponRecoilBone` and `WeaponMuzzleFlash` inherit per slot,
like WeaponLaunchBone. `W3DModelDraw::validateWeaponBarrelInfo` combines numbered
barrels across those fields, retains a preceding FX bone for a muzzle-only barrel,
and falls back to bare names. Per-step shots drive `handleClientRecoil`: initial
rate, damping, maximum travel and settle speed use the draw module's INI fields.
Recoil translates the controlled bone on local negative X; muzzle subobjects flash
during recoil, or for the firing frame when no recoil bone exists. A model change
resets these controls. The visible geometry and [particle hooks](GAME.md#particles)
share the current pose, including recoil, turret and animation controls.
`draw_state::effects::tests::recoil_impulse_flash_and_settle` is source-derived
synthetic evidence for impulse restart, flash lifetime and settling; the stock
Patriot/Crusader particle test exercises the connected live firing path headlessly.

`Drawable::updateDrawableClipStatus` feeds each installed weapon slot's
`Weapon::getRemainingAmmo`/`getClipSize` into every primary and plain auxiliary
binding. `ProjectileBoneFeedbackEnabledSlots` opts slots in. Inherited
`WeaponLaunchBone` prefixes address numbered meshes (`01`, `02`, ...), hiding
spent rounds from the front; `WeaponHideShowBone` instead hides its single named
group after any spent round. Reloading reports zero until ready, even though the
internal counter is already filled; [pre-attack timing](ATTACK.md#weapon-coverage)
preserves the reload before the next wind-up. Clip operations
share the hierarchy sampler and frozen fog poses; upgrade overrides apply last.
Unlimited clips leave mesh visibility alone, as in the source guard.

Source-derived synthetic tests in `draw_state::tests` cover transition completion,
interruption, waits, animation modes/endpoints, start-frame precedence, shared phase,
movement speed, idle reselection, visibility persistence, disable precedence,
pause/resume modes, transition endpoints and the same-geometry pause latch. The
template-cache test covers INI inheritance, weighted entries, aliases, flag
modifiers, clearing, projectile-bone inheritance and the power default/opt-out.
`projectile_feedback_tracks_slots_reloads_and_model_changes` checks source-derived
numbered/explicit visibility, slot opt-in, model replacement, unlimited clips and
overrides. `tomahawk_projectile_mesh_follows_shots_and_clip_reload` checks the stock
missile mesh and seven-second reload on Tournament Desert headlessly (local
integration); `combat::tomahawk_structure_attack` covers the live attack path.
`particle_cannon_animation_pauses_and_resumes_with_power` checks stock clips against
live power loss and restoration on Tournament Desert headlessly (local integration).
`hide_show_subobjects_follow_descendants_and_order` checks hierarchy propagation on
locally loaded meshes; `posed_visibility_culls_meshes_above_the_static_mask_limit`
checks independent actor uploads beyond 32 meshes.
`fog_freezes_primary_and_auxiliary_poses_after_changes_and_destruction` checks
stock factory body/door snapshots in shared and auxiliary pose regions through
model/visibility changes, reveal toggling, destruction, revisiting and restart.
This is local Tournament Desert integration with synthetic door and visibility
requests isolating the source-derived snapshot behavior.
`upgrade_subobjects_follow_each_actor_across_model_changes_and_shadows` checks
stock Bomb Truck load visibility across all material-pass vertex copies in primary
geometry, damaged geometry and their sampled shadows, with a synthetic
damage-condition request, while a second truck keeps its original load. This is
isolated local integration of the shared draw path, without extending faction coverage.
`usa_condition_animations_switch_models_and_keep_actor_pose_regions` is local
Tournament Desert integration for plant damage models, Ranger idle playback,
restart and checksum independence. Shader/layout checks remain headless; this is
source-derived and local integration evidence, without graphical or stock-executable
runtime verification. Missing clips and any unsupported channel formats are reported
and retain the available animation or bind pose; supported compressed and bit
channels use the [shared sampler](#compressed-animation-and-visibility). The source-derived synthetic tests
`cross_hierarchy_sampling_intersects_pivots_without_retargeting_names` and
`animation_reuse_verifies_the_declared_hierarchy_and_keeps_source_bounds` cover
source/target pivot intersections, provenance and malformed channels. Local
integration `stock_usa_damaged_aircraft_and_battle_drone_reuse_their_original_clips`
loads damaged Chinook, Comanche, cargo-plane and Sentry clips and both Battle Drone
upgrade clips through their declared skeletons.

## Shadows

Templates with `Shadow = SHADOW_DECAL` (stock USA infantry: 14 × 14 `ShadowI`) get
`W3DProjectedShadowManager::addShadow`'s decal. The texture is ShadowTexture plus `.tga`
(ThingTemplate::validate defaults to `shadow`, or `shadows` for boxes), with clamp
addressing and no mips. A zero ShadowSize uses the model's bounding box. The V size is
stored negative and ShadowOffset in texture units. Each frame `queueDecal` covers the
height samples under the rotated box (along the owner's x axis, v at -90°, at most 104
samples a side) 0.1 above the ground, projects UVs from the owner and splits cells on
the terrain's load-time `getFlipState` diagonals ([TERRAIN](TERRAIN.md#scorch-marks)). `flushDecals` multiplies the frame by the texture
(`_PresetMultiplicativeShader`). Hidden and fogged owners cast none
(`enableShadowInvisible`). `setShadowsEnabled(false)` also removes decal and volume
shadows from a toppling object (ToppleUpdate), from infantry whose slow death sinks
(`SlowDeathBehavior::beginSlowDeath`) and from shrubbery a neutron scorch blast reached;
W3DTreeDraw trees ignore the last one. DoShadow trees (`drawTrees`) add `shadow.tga` decals sized by
their model box's X plus Y extents, except while falling or down. Decals draw after the
terrain passes and before trees and objects.

Terrain decals (`W3DModelDraw::setTerrainDecal`) are SHADOW_ALPHA_DECALs of
`TerrainDecalTextureName` drawn with `_PresetAlphaShader`, their opacity in the diffuse
alpha. They use positive V, offsets in texture units, and the template's ShadowSize
(the bounding box for a zero) unless `setTerrainDecalSize` overrides it. HordeUpdate
gives horde members EXHorde (EXHorde_UP with NATIONALISM, EXHordeC_UP with FANATICISM
as well), and vehicles EXHordeB/EXHordeB_UP at 3.5 times their major radius. The
decal fades in by 0.03 a frame on joining the horde and out on leaving it. It is
dropped while the scripts turn drawIconUI off, and not shown on a portable structure.
ArmorUpgrade's Upgrade_AmericaChemicalSuits gives EXChemSuit. CreateCrateDie's crates
get EXJunkCrate at 2.5 times their major radius, fading in. Death fades the decal out
(sinking infantry at 0.2 a frame); a chem suit, whose fade target is already zero,
keeps it on the corpse as in the original
(`terrain_decal::tests::stock_red_guard_horde_fades_in_its_decal`).

Source-derived synthetic `decal::tests` check the sample coverage, height, UVs at two
facings, flipped cells and the size and offset storage. `stock_ranger_decal_and_tree_shadow_settings`
checks the stock Ranger and dogwood settings and textures.

`Shadow = SHADOW_VOLUME` templates (most USA vehicles, aircraft and structures) get
`W3DVolumetricShadowManager::addShadow`'s caster. `W3DShadowGeometry::initFromHLOD`
takes every posed mesh except skins and, without W3D_MESH_FLAG_CAST_SHADOW,
alpha or translucent meshes (`MeshClass::Load_W3D`: a first-pass polygon shader
that alpha-tests or blends; later passes do not count, so the Comanche's body casts), welds exactly coincident vertices, and links each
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
volumes in the stencil without color or depth writes in two passes over every
volume: camera-facing faces increment (D3DCULL_CW, INCR), then the others decrement
(D3DCULL_CCW, DECRSAT), so ground seen through an airborne caster's column stays
unshaded. `renderStencilShadows` then
multiplies the frame by the map's shadow color (default `0x7fa0a0a0`) wherever the
count is at least 1, after the objects and before particles.

Source-derived synthetic `shadow::tests` check welding, neighbors, a closed cube
silhouette, the extrusion length, the elevation clamp, the sun and the floor rule.
`stock_crusader_volume_counts_one_inside_its_shadow` puts a stock Crusader under
Tournament Desert's sun and camera and shows that the eye-to-ground stencil count is
positive inside its shadow and zero outside, which fixes the camera-facing winding;
`airborne_volume_shades_only_the_ground_beneath_it` checks the pass order.
`stock_volume_casters_and_length_scales` checks the stock caster settings. An
object drawn by a primary or static sampled model casts from its pose, as
`W3DVolumetricShadow::Update` reads each mesh's current transform: the drawn
condition model's meshes follow its clip and turret, and hidden sub-objects and
meshes cast nothing. `stock_comanche_rotor_shadow_turns_with_the_animation` and
`comanche_shadow_follows_its_rotor_animation` check the turning rotor and the
hidden rocket pods. As `updateMeshVolume` keeps `m_objectXformHistory`, an object's
volume is extruded again only when its pose, the sun or the terrain changes, it turns
past `cosAngleToCare` (0.2 degrees) or it rises or sinks more than
`SHADOW_EXTRUSION_BUFFER`; otherwise the kept object-space volume is drawn at the
current transform (synthetic `volumes_rebuild_only_past_the_turn_and_rise_limits`).
The history is per object rather than per mesh, so a pose change rebuilds all of an
object's meshes. GPU output is unverified headlessly.

Behind-building markers follow `W3DScene::flushOccludedObjectsIntoStencil` with
GameData UseBehindBuildingMarker: SCORE, SCORE_CREATE, SCORE_DESTROY and
MP_COUNT_FOR_VICTORY objects are potential occludees once their safe occlusion
frame has come (creation, and each exit from a garrison, plus DefaultOcclusionDelay
3000 ms; a dead garrison rider waits 1000 s; at the start of the game the delay
counts as past), and STRUCTURE objects are potential occluders. Opaque occludees
draw first and write their player color index into stencil bits 4–6, the other
objects follow, occluders set bit 0x80 where they pass the depth test, and a
full-screen quad per marked player blends its player color at
OccludedColorLuminanceScale 0.5 value and half alpha where the stencil holds both;
shadow volumes count in bits 0–3 only outside occludees.
`stock_behind_building_markers_classify_occluders_and_occludees` checks the roles,
the colors and a trained Ranger's delay. Not ported: the view-frustum update
culling, translucent occludees' stencil-only pass, more than 7 marked players,
and bridge layers.
