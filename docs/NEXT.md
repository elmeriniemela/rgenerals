# Next: the W3D material features stock models still reject

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
The model loader rejects unsupported material branches explicitly
([MODELS](MODELS.md)): prelit meshes, alternate shared color arrays, multitexture
stages, bump mapping, other mapper classes and per-face UV remapping. List which
stock models and map objects of every faction reach each branch, then port the
branches they use from `MeshMdlClass`, `MeshMatDescClass`, `VertexMaterialClass`
and the mapper classes, most-used first. Fix new play-test reports first, tracing
the original call sites (D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Every stock model loads and draws its materials as the original does, or the
  branch it reaches stays listed as a boundary with the models using it.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c), [MODELS](MODELS.md) and
  [WORKFLOW](WORKFLOW.md#verification).
- `crates/rsage-assets/src/w3d.rs`, `crates/rsage-viewer/src/model.rs` and the
  original `meshmdl.cpp`, `meshmatdesc.cpp`, `vertmaterial.cpp` and `mapper.cpp` via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Unit tests cover each ported branch; a local-integration test loads the stock
  models that reach it. Relevant unit tests, formatting and Clippy pass headlessly.
