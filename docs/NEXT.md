# Next: empty the 7c presentation-gap inventory

7c is active ([PLAN](PLAN.md#milestones)). Its inventory,
`inventory::presentation_gaps` ([VIEWER](VIEWER.md#presentation-gaps)), lists the
stock content still drawn without a port, most reached first.

## Outcome

- **AnimatedParticleSysBoneClientUpdate** (32 templates: rocket pads, the train
  bridge, cinematic aircraft): each client frame, `updateBonesForClientParticleSystems`
  moves the draw's ParticleSysBone systems to their bones in the current animated
  pose, not the pristine one `BoneDraw::parse` reads.
- **W3D emitters** (exdrtexp01, exhydrant, exleaffall): `W3D_CHUNK_EMITTER`
  (ParticleEmitterClass) systems in a model, created with its render object.
- **BeaconClientUpdate** (MultiplayerBeacon): the house-color BeaconSmoke system and
  its radar pulses; needs the beacon placement message first.
- **DRAWABLE particles** (CarCrushGlassDebris): each particle a Drawable of the
  ParticleName template.
- **VERTSLIDER IMAGE** (WOLCustomLobby.wnd): `W3DGadgetVerticalSliderImageDraw`.

Each port removes its line from the pinned list and adds its name to the dispatch's
ported set.

## First reads

- [VIEWER](VIEWER.md#particles) and [MODELS](MODELS.md).
- In the original source: `W3DModelDraw::updateBonesForClientParticleSystems`,
  `AnimatedParticleSysBoneClientUpdate`, `W3DAssetManager`'s emitter prototypes,
  `BeaconClientUpdate` and `ParticleSystem::createParticle`.

## Acceptance

`inventory::presentation_gaps` passes with the shortened list, and each port has its
own exact-name test.
