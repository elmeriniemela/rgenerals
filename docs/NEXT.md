# Next task: original Ranger diffuse texture and material

## Outcome

Make the existing Ranger asset/combat views show the original Ranger texture,
using original W3D UV/material bindings and verified installation assets. This is
the next bounded presentation slice requested by the user; do not wait for the
larger animation or terrain-texture implementation. Keep animation, other units
and terrain blending outside this task.

The fixed-position range probe is implemented; see [GEOMETRY](GEOMETRY.md).
The user accepted the earlier static combat scene. Visual verification of the new
range view remains pending. User command (agents must not execute it):
`python3 tools/demo.py combat --scenario scenarios/ranger-range-boundary.json --paused`.

## First reads

- `crates/rsage-assets/src/w3d.rs`: bounded mesh/HLOD/hierarchy reading and posed
  vertices; reuse existing file/chunk/geometry validation. `vfs.rs`: verified reads.
- `Libraries/Source/WWVegas/WW3D2/w3d_file.h` under the pinned original source:
  texture names/info, material passes, per-vertex/triangle material/texture IDs,
  `W3D_CHUNK_TEXTURE_STAGE` UV records and original shader/vertex-material structs.
- Locate original mesh material/texture loading in the same WW3D2 tree by those
  symbols. Trace texture name resolution and DDS/TGA preference in the original
  loader before choosing a decoder. Read only formats used by installed AIRngr_SKN.
- `crates/rsage-viewer/src/{terrain,render}.rs`, `terrain.wgsl`: immutable model
  geometry and two per-instance transforms/colors; preserve original scale/pose.
- `tools/check_model.py`, `tools/check_viewer.py`: source-derived pose, typed asset
  serialization, headless presentation and all seven scenario tick comparisons.
- Scope: [MODELS](MODELS.md), [VIEWER](VIEWER.md), D11–D14 in DECISIONS.

## Required behavior

1. Inventory Ranger material/texture references through production readers and
   resolve texture assets through the verified VFS. Never copy stock pixels to
   fixtures/releases or invent replacement textures.
2. Port the required UV/material binding and bounded image decoding literally,
   retaining sampler orientation, channels, alpha, material visibility and wire
   indexing semantics for this subset. Reject unsupported branches clearly.
3. Expose source/texture dimensions, bindings and decoded-content hashes through
   typed CLI/headless reports. Validate synthetic decoding/UV cases and installed
   record/pixel agreement against independent/source-derived checks as appropriate.
4. Upload stock texture(s) once, reuse them for both models, and keep health/attack
   overlays readable. Preserve earlier diagrams and inspections, original base
   pose and all simulation/scenario checksums. No animation or full original
   lighting/shadow/terrain-texture fidelity is implied.

## Acceptance

- Focused reader/shader tests and headless data comparisons pass without a GPU.
- `python3 tools/verify.py --full --profile artifacts/stock.json` passes; old four
  traces and all three new fixed-position range cases remain unchanged.
- Give the user ready commands for visual review of single-model and live combat
  views. AI agents must never launch windows, GPU checks, screenshots or desktop
  inspection. Record new visual verification as pending until the user reports it.
- Update MODELS/parity/source index and this brief; keep investigation details in
  their canonical feature doc and avoid unrelated formats/frameworks/polish.

## Follow-up

Original idle/fire/death animation, terrain tile textures/blending, and normal
attack approach/legality/LOS providers remain separate tasks. Preserve the full-unit
parity gate; no stock executable oracle has been run.
