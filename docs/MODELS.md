# Stock Ranger model checkpoint

The viewer can now display the original Ranger mesh with its original skeleton
in a static base pose on Tournament Desert. The CLI and viewer use the same
bounded W3D reader and base-pose builder, outside authoritative gameplay.

```bash
RUSTUP_TOOLCHAIN=stable cargo build --release --locked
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
collision `PICKBOX` is inventoried and omitted from drawing. The effect mesh is
included in its base pose; original animation visibility/alpha blending are
pending. Diagnostic blue shading replaces original materials. The base pose has
outstretched arms, rather than an idle-animation frame.

## CLI and original-routine verification

```bash
bash tools/check.sh
python3 tools/reference/w3d.py --check
python3 tools/check_model.py --profile artifacts/stock.json \
  > artifacts/model-parity.json
python3 tools/check_model.py --profile artifacts/stock.json --viewer \
  > artifacts/model-viewer-parity.json
```

The CLI reports both asset sources/hashes, recursive chunk inventory, mesh counts,
geometry hashes, pivot metadata, HLOD attachments, omitted subobjects, posed bounds
and a posed-geometry SHA-256. Mesh vertex/index arrays are not serialized. With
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
the Rust CLI. `--viewer` additionally opens a 30-frame changing-camera preview and
requires exact model and map metadata agreement between CLI and viewer. It needs
a graphical desktop and working Vulkan driver. The headless comparison needs
neither; its current scope is a model with a referenced hierarchy.

The installed Ranger passes these checks on Intel Graphics (MTL), and the rendered
base pose has been visually inspected. This is **source-derived** and **local
integration** evidence, not stock-executable, original renderer or idle-animation
compatibility. Earlier terrain and every-tick scenario checks remain available
through `tools/check_terrain.py` and `tools/check_viewer.py`.

## Supported format and limits

The reader bounds nested chunk lengths/counts before parsing mesh headers 4.1–4.2,
positions, normals, triangles, single-bone vertex influences, hierarchy versions
3.0–4.1 and HLOD 1.0 attachment/LOD arrays. It selects the last HLOD LOD array for
this static inspection. It resolves one referenced hierarchy by asset name;
external subobject models are unsupported and fail explicitly. Normal and skinned
mesh types are supported; hidden meshes and known collision-box subobjects are
omitted and reported. Other chunks are inventoried/skipped.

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
shading never enter simulation state. Materials, texture sampling, original
lighting, shadows, runtime LOD selection, animation, model-condition changes and
full render-object behavior remain open.

Next use real model instances to show shared-core combat events, keeping temporary
placement explicit and all CLI/viewer tick checks identical. Texture and idle/fire/
death animation support then make those scenarios easier to inspect as original
geometry, attack legality and movement providers are ported.
