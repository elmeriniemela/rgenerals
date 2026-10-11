# Next task: original Ranger animation decoding and explicit idle playback

## Outcome

Replace the textured Ranger's static base pose with a selected original idle clip
in the existing model/combat views. Keep CLI simulation and viewer presentation
headlessly verifiable. This is an animation asset/playback slice; full draw-state
selection, random idle choice, fire/death conditions and terrain textures remain
separate tasks.

The user accepted the fixed-position range view. Original Ranger UV/material and
texture loading are implemented; [MODELS](MODELS.md) owns scope/evidence. Visual
review of the new textures is pending. User commands (agents must not execute):

```bash
python3 tools/demo.py model
python3 tools/demo.py combat --scenario scenarios/ranger-range-boundary.json --paused
```

## First reads

- `crates/rsage-assets/src/w3d.rs`: original hierarchy/base transforms, influences,
  geometry and material data. `docs/SOURCE_INDEX.md`: targeted animation sources.
- Stock `AmericaInfantryRanger` default W3DModelDraw idle references; inventory the
  selected installed `AIRngr_SKL.AIRngr_STA` clip through VFS. Confirm its actual
  channel/compression format before implementing the minimum needed reader.
- Original `WW3D2/{hanim,htree}.cpp`, W3D channel structs and compressed-animation
  reader if the selected asset requires it. Trace frame sampling, interpolation,
  pivot visibility and transform composition. Inspect W3DModelDraw frame-window
  and playback-mode handling before choosing a presentation binding.
- `crates/rsage-viewer/src/{model,terrain,playback}.rs`: immutable textured draw
  plan, per-instance transforms and shared-core tick controls.
- `tools/{check_model,check_viewer}.py`, D11–D15 in DECISIONS, [MODELS](MODELS.md).

## Required behavior

1. Decode a clearly selected original idle clip with bounded channel/frame counts,
   finite floats and explicit unsupported branches. Keep installs read-only and
   stock animation bytes out of fixtures/releases. Report source, clip/frame rate,
   channel metadata and sampled pose hashes through typed CLI/headless output.
2. Port original sampling/composition arithmetic literally. Verify synthetic cases
   with extracted original routines and actual installed clip sample hashes using
   an independent/source-derived check. Preserve the existing base-pose inspection
   and hash as a fallback/diagnostic mode.
3. Play the explicitly selected clip on textured Rangers without claiming original
   random idle selection or full model-condition behavior. Use deterministic host
   animation time tied to scenario ticks for combat; pause/step/restart must produce
   identical poses. Standalone viewing may use a presentation clock only.
4. Share animation assets across instances. Keep per-instance pose state outside
   simulation, and preserve original texture bindings, scale, authoritative
   positions, every scenario checksum and headless draw preparation.

## Acceptance

- Reader, sampling, shader/layout and pause/restart checks pass headlessly without
  a GPU; installed sample hashes agree with the stated source-derived oracle.
- `python3 tools/verify.py --full --profile artifacts/stock.json` passes, including
  all seven CLI/diagram/combat trace comparisons.
- Give the user ready commands for animated single-model/live-combat review.
  Agents never launch windows, GPU checks, screenshots or desktop inspection.
- Update MODELS/parity/source index and this brief. Record animation visual review
  as pending until the user reports it. Keep original draw/lighting parity open.

## Follow-up

Original fire/death condition binding, terrain tile textures/blending and normal
attack approach/legality/LOS providers remain separate tasks. Preserve the full
unit parity gate; no stock executable oracle has been run.
