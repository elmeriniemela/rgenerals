# Models, animation and materials

The game client draws stock W3D models with their original materials, house colors,
textures, light environments, condition-selected models and clips, and shadows. The
CLI (`assets model`, `assets animation`) and the game client share one bounded W3D
reader and pose builder outside authoritative gameplay. Files resolve through the VFS
(`Data/English/Art/W3D` wins over `Art/W3D`); a model or clip the original's asset
manager cannot create stays undrawn or unanimated silently. Evidence: synthetic reader
tests and stock-data preparation tests (local).

## Supported format and limits

Mesh headers 4.1–4.2, single-bone skinning, hierarchy 3.0–4.1, HLOD attachments
(missing local prototypes are omitted as `HLodClass::Init` does); bounded file, chunk
and vertex counts. Collision boxes and hidden meshes are omitted.

## USA lighting, materials and textures

Vertex materials, shaders, texture stages and mappers, house-color textures, mip
chains, object light environments, stealth and additive passes follow the original
material path; missing textures use the original recovery.

## Original raw idle animation subset

Raw clips sample like `HRawAnimClass`, including channel defaults and bone visibility.

## Compressed animation and visibility

`HCompressedAnimClass` timecoded and adaptive-delta clips decode with their packet
rules and visibility channels.

## Per-actor combat animation

Each actor uses its matched W3DModelDraw state with firing, recoil and muzzle-flash
controls.

## Run animation

MOVING clips play at a rate matched to speed.

## Static dozer

W3DTruckDraw models and wheel and suspension presentation.

## Instance scale

Each drawable starts at its template's Scale.

## Condition models

The first W3DModelDraw keeps its ConditionStates in source order (aliases,
transitions, weighted animations, hide/show); `SparseMatchFinder` picks the state;
turrets, weapon bones and attached modules follow the chosen model.

## Shadows

SHADOW_DECAL decals (`W3DProjectedShadowManager`), volume shadows and
behind-building occluder markers.

## Not ported

- Prelit meshes, alternate shared color arrays, bump-map detail functions and mapper
  classes other than UV, environment, linear offset and grid: the local stock
  material inventory (`w3d::tests::stock_material_inventory_reports_used_and_rejected_branches`)
  finds none of them.
- HLOD level selection: every stock HLOD has a single LOD (the material inventory
  checks it), and RTS3DScene never calls `Prepare_LOD`.
- Anisotropic and trilinear texture filtering: `WW3D::Set_Texture_Filter` is never
  called, so the stock bilinear mode gives every texture point mip selection.
- External subobject models, morph animations and multiple embedded clips (rejected).
- `prg01.w3d`'s one mesh is HIDDEN with CAST_SHADOW, so RocksG01 would cast only a
  volume shadow; no stock map places RocksG01.
- Occluder view-frustum culling, more than 7 marked players and bridge layers.
