# Stock Ranger model checkpoint

The viewer displays the original Ranger mesh with its original skeleton, stock
diffuse textures and condition-driven idle/rifle-fire/run clips in every map
scenario ([VIEWER](VIEWER.md)). The CLI and viewer use the same bounded W3D reader
and base-pose builder, outside authoritative gameplay.

```bash
./target/release/rsage --json assets model --profile artifacts/stock.json \
  art/w3d/airngr_skn.w3d
cargo run --release -p rsage-viewer -- scenarios/ranger-move-attack.json --paused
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

## CLI and original-routine verification

```bash
python3 tools/reference/w3d.py --check
python3 tools/reference/materials.py --check
RSAGE_PROFILE=artifacts/stock.json cargo test --profile checked -p rsage-scenario --test installed content::
```

The CLI reports both asset sources/hashes, recursive chunk inventory, mesh counts,
geometry hashes, pivot metadata, HLOD attachments, omitted subobjects, posed bounds
and a posed-geometry SHA-256. Texture metadata includes verified source/path,
dimensions, stored/decoded mip counts and file/RGBA hashes. Material metadata
includes original shader bytes, colors/opacity, per-triangle texture IDs and
wire/UV hashes. Vertex/index/UV/pixel arrays are not serialized. With
`--timings`, `assets.model` measures read/decode/hierarchy resolution/pose building
separately from profile/VFS mounting.

The source generator extracts original `HTreeClass::read_pivots`, `Base_Update`,
`Build_Matrix3D`, `Matrix3D::Translate`, `Multiply`, `Transform_Vector` and
`MeshGeometryClass::get_deformed_vertices`, with original W3D struct declarations.
A small host harness supplies buffers, identity matrices and inactive capture
services. It uses the preserved `ALLOW_TEMPORARIES` arithmetic branch. Four
synthetic cases cover identity, quarter-turn, mixed non-unit quaternions, child
composition, ignored root-local transforms, bone links and signed zero. Rust
compares transform and posed vertex/normal float bits; source hashes and compiler
flags accompany the committed synthetic vectors. No stock bytes enter fixtures.

A W3D file with meshes but no HLOD (the tank shell `AVTankShel`) loads as a bare mesh
on the identity pivot, as `Create_Render_Obj` builds it; the scrolling tread UV mapper
of tank models (`AVLeopard`) is accepted and drawn unscrolled.

The local integration checker independently walks the installed wire records,
checks asset/mesh hashes and passes actual pivot bytes and local vertices/normals
through the extracted original routines. Its full posed-geometry hash must equal
the Rust loader. The viewer's installed test additionally checks presentation
preparation headlessly. Agents never launch a
window or GPU check; the user runs the visual commands above separately.

The installed Ranger passes the source-derived static-pose and UV/DXT1 CPU checks,
and independent TGA/material wire checks. Its posed hash remains
`3d49239e122ea0d8976d67bd9cfeb41d1854b881c0be07fc3e8ef54e4aba3dff`.
User visual-review state is recorded only in [UAT](UAT.md). Earlier GPU
and base-pose inspection evidence predates the headless-only rule. This is not
stock-executable, original renderer or idle-animation compatibility.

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
VFS. Decoded pixels exist only in memory, and reports contain hashes/metadata.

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
Alpha test retains the original 0x60 GREATEREQUAL reference. Other
shader/mapping/color-array/detail/prelit branches reject, as does per-face UV remapping;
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
original face order within each run. Body color is neutral except diagnostic gold
hits and gray health zero; actor identity stays in colored HUD bars. Original
ambient lighting, specular, fog, anisotropy/mip filtering, team-color replacement,
culling and complete draw-state visibility are not claimed. Original muzzle
hide/recoil code is traced, but the host's existing four-tick event indicator
controls muzzle visibility pending draw-module integration.

`tools/reference/materials.py` extracts the whole original UV reader and
RGB565/Combine_Colors helpers plus the DXT1 branch of `Get_Pixel`. Synthetic
vectors cover fractional/out-of-range/signed-zero UVs, both endpoint orderings,
all selectors, equal endpoints and transparency. Synthetic Rust tests additionally
cover TGA channels/alpha/all origins, malformed lengths/dimensions/mips, VFS DDS
preference/fallback, material counts/IDs and unsupported branches. Source file
hashes and compiler flags accompany vectors; no stock pixels enter fixtures.

The `installed` test's `content` module independently walks installed material records and feeds
actual UV/DDS bytes to the original C++ oracle in memory, comparing decoded hashes;
it independently traverses TGA rows/channels. The viewer's installed test compares the
headless draw batches against the installed bindings and retains every scenario
tick comparison. Naga validates shaders and checks host/shader vertex locations,
types and uniform sizes without a GPU. These establish source-derived CPU/data
agreement; GPU execution, new texture appearance and stock executable behavior
are not verified by agents.

Texture limits: 32 MiB per stored file, 4,096 per dimension, four million pixels
per image, 64 texture references per mesh and 64 MiB aggregate decoded model
texture bytes. A present but unsupported/corrupt DDS fails explicitly instead of
silently falling back to TGA. This is bounded subset rejection, not original
malformed-input/failure-recovery parity.

Full headless acceptance on 2026-10-11 passed all 18 steps; all seven scenario
traces remained unchanged; headless CLI/viewer texture metadata and draw bindings
agree. The release viewer includes the updated texture/status labels. New visual
texture review was subsequently accepted by the user; agents performed no
GPU/window/screenshot verification.

## Original raw idle animation subset

The explicit preview selects installed `AIRngr_SKL.AIRngr_STA` from
`art/w3d/airngr_sta.w3d`: raw W3D animation 4.1, 168 frames at 30 fps, 48 channels
(X/Y/Z/quaternion on 12 pivots). Stock Ranger default W3DModelDraw references this
clip alongside other idles with `AnimationMode = ONCE`. The preview deliberately
selects and loops one clip; original weighted/random idle choice, ONCE completion
and reselection are not claimed. It is not an original attack or death pose.

```bash
# Sample selected poses headlessly (repeat --frame to batch samples):
./target/release/rsage --json assets animation --profile artifacts/stock.json \
  --frame 0 --frame 30 --frame 83.5 art/w3d/airngr_sta.w3d
python3 tools/reference/animation.py --check
RSAGE_PROFILE=artifacts/stock.json cargo test --profile checked -p rsage-scenario --test installed content::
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
sample frames, transform/geometry hashes and posed bounds. Samples contain no
serialized stock vertex/channel arrays. It supports at most 512 requested samples
and four million total sampled vertices per batch. Raw files are limited to 32 MiB,
65,536 frames, 240 fps and 16,384 channels. Only 4.1 raw X/Y/Z and quaternion
channels are supported; compressed, Euler, bit/visibility, pre-3.0 fixup, missing
pivot and mismatched-hierarchy paths reject explicitly. This is bounded subset
handling, not original malformed-file recovery parity. Original visibility is
implicitly true for this clip, which has no visibility channels.

`tools/reference/animation.py` reuses the extracted original pivot/matrix/skin
harness and adds whole original MotionChannel loader/vector/quaternion readers,
raw HTree update and the selected LOOP branch. Its nearest-even conversion service
is a host stub; original numeric/x87 behavior is separately covered by the
foundation oracle. Capture, scale changes and visibility channels are inactive.
Twenty synthetic cases cover signed zeros, non-unit rotations, parent composition,
partial/missing/root/duplicate channels, exporter excess, rounding ties and loop
reset quirks. Rust compares transform/vertex/normal bits and upload layout; source
hashes/compiler flags accompany synthetic vectors.

The independent installation checker passes actual pivot/channel/geometry bytes
in memory through those original C++ routines. All 168 integer frames and seven
fractional/reset samples must match Rust transform/geometry hashes; stock arrays
are never committed. The viewer comparator checks CLI pose agreement at every
animated combat tick for all seven scenarios, preserving all core traces. Clock
tests cover pause, batched redraws, speed-independent ticks and restart; shaders
and upload layout are checked without a GPU. These are source-derived CPU and
headless presentation checks, not GPU/stock executable or full original animation
system compatibility. User visual-review state lives in [UAT](UAT.md).

Full headless acceptance on 2026-10-11 passed all 20 steps. This included all
175 installed animation samples and every-tick CLI/animated-viewer agreement for
all seven scenarios. All core checksums and the static base-pose hash remain
unchanged. No agent GPU/window checks ran.

## Per-actor rifle-fire preview

Every viewer scenario binds per-unit clips from object conditions (D29).

The installed Ranger's first W3DModelDraw selects `AIRngr_SKL.AIRngr_ATA` with
`AnimationMode = LOOP` for plain `USING_WEAPON_A`. Its raw clip has six frames at
30 fps, 50 channels, SHA-256
`ddb0cdd9bb281e73df3549de6551ceee274f9140cedce1bd79174b9f3b554036`.
The shared typed template loader resolves this reference and mode from VFS INI
data; the viewer consumes its draw data and rejects another model/mode. It does not implement
condition matching/inheritance. No new animation format is required.

Source boundary: `Object::adjustModelConditionForWeaponStatus` combines weapon
slot, last-shot frame, weapon status, and IS_ATTACKING/AIMING/FIRING object flags.
`WeaponSet::getModelConditionForWeaponSlot` sets USING_WEAPON_A for every non-NONE
primary condition, including reload/between shots. Ranger ignores the individual
primary preattack/firing/between/reload flags. `W3DModelDraw::adjustAnimation`
selects the matching animation/start frame and client random speed multiplier.
Original stand/fire transition clips, condition lifecycle, injured variants,
random draws/speed selection, recoil and death callbacks remain unported.

The **synthetic presentation binding** starts fire at frame zero on an observed
shot (event tick + 1). Subsequent bullets retain loop phase. It holds fire for one
clip-length interval after the last shot (six simulation ticks here), then starts
idle at zero; health zero forces idle/gray. This timeout is a preview choice,
not the source's reload/condition behavior. Each simulation tick updates each
actor's track outside World, even without redraws; pause/step/speed/restart preserve
poses and checksums. It never consumes simulation RNG.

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
The viewer's installed test recomputes every run frame from the moving flags and
physics velocities in binary32 and compares sampled poses with the asset sampler.

Decoded clips, textures, indices and material bindings are shared. CPU poses feed
separate contiguous vertex regions for each actor, with shared indexed draws and
matching instance indices. Opaque/additive ordering and diagnostic muzzle/hit
indicators retain their previous behavior. Existing top-level animation reports
still describe the explicit idle reference; `rifle_clip`, `actor_poses` and
`actor_animation_trace` describe the actual per-actor preview.

Evidence: the existing extracted C++ sampler independently checks all six fire
frames and seven rounding/reset boundaries (13 samples), alongside the 175 idle
samples. Headless comparisons cover every tick of all seven probes in diagram,
shared-idle and rifle modes. Synthetic tests cover independent IDs, repeated shots,
idle return, health zero, pause, sparse redraws/speed/restart and draw offsets.
This verifies source-derived CPU sampling and the synthetic binding; it is not
GPU, original draw-state or stock-executable verification. User review: [UAT](UAT.md).

Full headless acceptance for this slice passed on 2026-10-11. All seven core
checksums stayed unchanged; 21 scenario/presentation runs and 188 installed pose
samples passed. This is source-derived/local headless evidence only.

The schema-2 object scenario now consumes object condition inputs instead of the
shot-event timeout. It shares the same raw clips/sampler and per-actor buffer
layout. Normal redraws reuse pose buffers and omit hashes; inspection retains
hashes for comparison. [OBJECTS](OBJECTS.md) owns that path's scope and evidence.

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
alpha interpolation and the 255-sum/256 color helper. The existing material oracle
now extracts whole Get_Pixel; synthetic blocks cover both alpha endpoint orders,
equal endpoints, all selectors and cross-byte indices. The installed-content check
compares every dozer texture pixel through that source routine in memory. Headless
viewer checks cover static buffers, alpha/depth bindings, per-tick world agreement
and restart. This is source-derived/stock-data evidence, without GPU or stock
executable verification. Manual review is tracked in [UAT](UAT.md).

Completed stock power-plant draw groups and their required material/shader arrays
are covered in [CONSTRUCTION](CONSTRUCTION.md#presentation-and-demo). Construction
meshes, cranes and normal plant animation remain unported.
