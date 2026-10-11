# Stock Ranger model checkpoint

The viewer can now display the original Ranger mesh with its original skeleton
with its stock diffuse textures in a static base pose on Tournament Desert. The CLI and viewer use the same
bounded W3D reader and base-pose builder, outside authoritative gameplay.

```bash
python3 tools/demo.py model
python3 tools/demo.py combat --scenario scenarios/ranger-range-boundary.json --paused
# Direct asset metadata / viewer commands:
./target/release/rsage --json assets model --profile artifacts/stock.json \
  art/w3d/airngr_skn.w3d
./target/release/rsage-viewer --profile artifacts/stock.json \
  --map 'maps/tournament desert/tournament desert.map' \
  --model art/w3d/airngr_skn.w3d
```

The camera starts near the model. WASD/right drag pans, Q/E/left drag orbits,
the wheel zooms, and R returns to the model. Omit `--model` to retain the full-map
terrain preview. Existing combat scenario launches also remain available.

`AmericaInfantryRanger` in stock `data/ini/object/americainfantry.ini` selects
`AIRngr_SKN` in its default W3DModelDraw condition. Its idle animations reference
`AIRngr_SKL`; the W3D HLOD itself names that skeleton. The loader resolves the
hierarchy file through the same verified VFS, including base-game fallback and
Zero Hour overrides. This is asset inspection; the original draw module and its
condition-state selection are not ported by this checkpoint.

The local model contains a 172-vertex / 155-triangle skinned body and a
12-vertex / 6-triangle rigid muzzle-effect mesh, with 16 skeleton pivots. The
collision `PICKBOX` is inventoried and omitted from drawing. Original Ranger
materials and textures are supported as described below. The muzzle mesh is hidden
in standalone inspection and shown during the combat shot indicator; this timing
is diagnostic, not original draw-module/recoil timing. The base pose still has
outstretched arms rather than an idle-animation frame.

## CLI and original-routine verification

```bash
bash tools/check.sh
python3 tools/reference/w3d.py --check
python3 tools/reference/materials.py --check
python3 tools/check_model.py --profile artifacts/stock.json \
  > artifacts/model-parity.json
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

The local integration checker independently walks the installed wire records,
checks asset/mesh hashes and passes actual pivot bytes and local vertices/normals
through the extracted original routines. Its full posed-geometry hash must equal
the Rust CLI. `tools/check_viewer.py` additionally compares typed map/model
metadata and combat presentation preparation headlessly. Agents never launch a
window or GPU check; the user runs the visual commands above separately.

The installed Ranger passes the source-derived static-pose and UV/DXT1 CPU checks,
and independent TGA/material wire checks. Its posed hash remains
`3d49239e122ea0d8976d67bd9cfeb41d1854b881c0be07fc3e8ef54e4aba3dff`.
The user accepted earlier combat and fixed-position range views; visual review of
the new textures is pending. Earlier GPU
and base-pose inspection evidence predates the headless-only rule. This is not
stock-executable, original renderer or idle-animation compatibility.

## Supported format and limits

The reader bounds nested chunk lengths/counts before parsing mesh headers 4.1–4.2,
positions, normals, triangles, single-bone vertex influences, hierarchy versions
3.0–4.1 and HLOD 1.0 attachment/LOD arrays. It selects the last HLOD LOD array for
this static inspection. It resolves one referenced hierarchy by asset name;
external subobject models are unsupported and fail explicitly. Normal and skinned
mesh types are supported; hidden meshes and known collision-box subobjects are
omitted and reported. Supported material chunks are decoded; unrelated chunks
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
Broader materials and idle/fire/death animation remain open alongside normal
attack legality and movement providers.

## Original Ranger material and texture subset

The installed body binds `ZHCA_AIRanger.tga`, a 64×64 32-bit truecolor TGA. The
muzzle mesh binds `MuzzFlsh_front.tga` and `MuzzFlsh_side.tga`; the original loader's
DDS preference resolves those to 64×64 DXT1 files with seven stored mips. All
three texture dependencies stay in the original installation, accessed through
VFS. Decoded pixels exist only in memory, and reports contain hashes/metadata.

The supported W3D path has one pass, vertex material, shader and UV stage per
mesh. Material/shader IDs may be a single zero or an all-zero per-vertex/per-face
array. Texture IDs may be single or per-triangle, preserving face indexing and
contiguous binding runs. UVs use original `U, 1.0f - V` arithmetic. The body uses
white ambient/diffuse, zero emissive, opacity one, ONE/ZERO blending and depth
writes. The muzzle uses zero diffuse, white emissive, opacity zero, ONE/ONE blending
and no depth writes. Both use LEQUAL. Opacity zero does not hide additive RGB.
Other shader/mapping/color-array/detail/alpha-test/prelit branches reject, as do
texture animation/clamp info and per-face UV remapping. Geometry-only synthetic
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

`tools/check_model.py` independently walks installed material records and feeds
actual UV/DDS bytes to the original C++ oracle in memory, comparing decoded hashes;
it independently traverses TGA rows/channels. `tools/check_viewer.py` compares the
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

Full headless acceptance on 2026-10-11 passed all 18 steps:
`artifacts/verification/20261011T115319Z-978b46ae/summary.json`. All seven scenario
traces remain unchanged; headless CLI/viewer texture metadata and draw bindings
agree. The release viewer includes the updated texture/status labels. New visual
review remains pending; agents performed no GPU/window/screenshot verification.
