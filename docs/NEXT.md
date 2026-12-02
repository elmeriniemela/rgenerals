# Next: stock texture loading and missing-dependency behavior

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
Use the stock W3D inventory in [MODELS](MODELS.md) to port texture-load behavior
from `W3DAssetManager`, `TextureLoadTaskClass` and `DDSFileClass`: supported DDS
variants, extension handling and missing-texture recovery. Trace the original
fallback before changing load failures, and distinguish unused exported models
from dependencies reached by stock objects and scenery. Fix new play-test reports
first, tracing the original call sites (D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Stock scene assets use the original texture-loading and fallback behavior;
  remaining unsupported formats and dependencies stay explicit, with model paths.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c), [MODELS](MODELS.md) and
  [WORKFLOW](WORKFLOW.md#verification).
- `crates/rsage-assets/src/texture.rs`, `crates/rsage-assets/src/w3d.rs` and the
  original texture loader, asset manager, DDS and Targa sources via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Synthetic Rust tests cover ported formats and recovery paths; local-integration
  tests load the affected stock models. Relevant unit tests, formatting and Clippy
  pass headlessly. No stock pixels enter fixtures.
