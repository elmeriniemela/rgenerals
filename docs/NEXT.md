# Next task: Ranger rifle-fire animation preview

## Outcome

Make the textured Rangers show the original primary rifle-fire animation during
combat probes, retaining the idle preview and headless verification. This is a
bounded presentation slice; movement, death animation/lifecycle, random idle
selection and the full original draw-module condition machinery remain separate.

Raw idle decoding/playback is implemented; [MODELS](MODELS.md) owns scope/evidence.

## Visual review

The user accepted the combat, range, textured and explicit idle-animation demos.
New rifle-fire playback is not implemented yet. User commands (agents must not execute):

```bash
python3 tools/demo.py model
python3 tools/demo.py combat --scenario scenarios/ranger-range-boundary.json --paused
python3 tools/demo.py model --base-pose
```

## First reads

- Stock `AmericaInfantryRanger` primary rifle ATTACKING draw conditions, referenced
  animation clips and modes. Inventory the selected installed clip through VFS.
- `GameEngineDevice/Source/W3DDevice/GameClient/Drawable/Draw/W3DModelDraw.cpp`:
  animation selection, condition transitions, frame/rate handling, recoil/muzzle
  visibility. Trace Drawable model-condition providers before defining a binding.
- `crates/rsage-assets/src/w3d/animation.rs`: verified raw channel reader and
  specialized original non-interpolated sampling. Use SOURCE_INDEX for other
  formats only if required by the selected stock fire clip.
- `crates/rsage-viewer/src/{animation,model,terrain,presentation}.rs`: tick-driven
  idle clock, shared clip/pose upload and authoritative event snapshots.
- `tools/{check_animation,check_viewer}.py`, D11–D16, [MODELS](MODELS.md).

## Required behavior

1. Resolve the stock primary rifle-fire clip, original playback mode and required
   channel formats. Preserve original arithmetic, frame rules and asset indexing;
   reject unsupported branches. Never copy stock bytes to fixtures/releases.
2. Document the source condition/provider boundary. Existing combat probes lack
   full original Drawable/AI/module lifecycle; any fixture event-to-condition
   adapter must be explicitly labeled, without claiming full draw-state parity.
3. Support independent per-actor clip/pose state outside simulation. Select idle
   and rifle-fire poses for each actor according to the documented adapter; share
   immutable decoded clips/textures. Preserve muzzle material behavior and clearly
   distinguish diagnostic event timing from original recoil visibility.
4. Derive combat presentation time from authoritative ticks. Pause/step/restart,
   sparse redraws and speed changes must preserve each actor's pose at each tick.
   Keep explicit single-clip and base-pose inspection available.

## Acceptance

- Synthetic/source-derived clip sampling and installed pose comparisons pass
  headlessly, including transitions and any required new animation format.
- CLI/headless viewer reports expose per-actor clip/frame/pose hashes; all seven
  core scenario traces, positions and checksums remain unchanged.
- `python3 tools/verify.py --full --profile artifacts/stock.json` passes. Agents
  run no GPU/window/screenshot/desktop verification.
- Give the user ready animated combat commands, then mark new visual review pending.
  Update MODELS/parity/source index and this brief; avoid unrelated renderer polish.

## Follow-up

The user wants demos to increasingly resemble the original game. Preserve that
priority: terrain textures/blending, original effects and animation are useful
visible increments alongside gameplay. No decision to defer visuals until the
production object world is complete has been made.

Original death-condition binding/callbacks, terrain tile textures/blending, normal
attack approach/legality/LOS and movement remain open. Preserve the full-unit
parity gate; no stock executable oracle has been run.
