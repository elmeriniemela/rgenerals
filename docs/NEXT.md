# Next: empty the 7c presentation-gap inventory

7c is active ([PLAN](PLAN.md#milestones)). Its inventory,
`inventory::presentation_gaps` ([VIEWER](VIEWER.md#presentation-gaps)), lists the
stock content still drawn without a port, most reached first.

## Outcome

- **W3D emitters** (exdrtexp01, exhydrant, exleaffall): `W3D_CHUNK_EMITTER`
  (ParticleEmitterClass) render objects; WaterSpray's model EXHydrant is one.
- **DRAWABLE particles** (CarCrushGlassDebris): each particle a Drawable of the
  ParticleName template.
- **VERTSLIDER IMAGE** (WOLCustomLobby.wnd): `W3DGadgetVerticalSliderImageDraw`.

Each port removes its line from the pinned list and adds its name to the dispatch's
ported set.

## First reads

- [VIEWER](VIEWER.md#particles) and [MODELS](MODELS.md).
- In the original source: `W3DAssetManager`'s emitter prototypes and
  `ParticleSystem::createParticle`.

## Acceptance

`inventory::presentation_gaps` passes with the shortened list, and each port has its
own exact-name test.
