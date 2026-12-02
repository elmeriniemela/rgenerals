# Next: static map lights and scripted lighting

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals.
Port stock map light objects and the infantry-lighting script override through the
active scene path. Trace map properties and light creation into `RTS3DScene`'s
standard `LightList`, preserving its order, culling and interaction with global
and dynamic lights. Fix new play-test reports first, tracing original call sites
(D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- Stock maps retain their local lights, and script lighting changes reach the
  viewer with the original scope and reset behavior. Simulation remains independent
  of rendering; unsupported light branches stay explicit.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c),
  [MODELS](MODELS.md#usa-lighting-materials-and-textures),
  [TERRAIN](TERRAIN.md#dynamic-light-pulses) and [WORKFLOW](WORKFLOW.md#verification).
- `crates/rsage-assets/src/map/objects.rs`, `crates/rsage-viewer/src/light.rs`,
  script dispatch and the original `MapObject`, `RTS3DScene`, `LightEnvironmentClass`
  and `ScriptActions::doSetInfantryLightingOverride` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived synthetic Rust tests cover properties, selection and script
  lifecycle; local integration exercises stock maps with light objects headlessly.
  Relevant exact tests, formatting and Clippy pass. No graphical checks or copied
  stock assets.
