# Next: port the remaining W3D draw modules

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals. The
stock draw modules the viewer does not draw yet are:
- `W3DProjectileStreamDraw`: the ProjectileStreamUpdate ribbons of the toxin,
  cleanup and Dragon Tank flame streams.
- `W3DTankTruckDraw`: the GLA Quad Cannon's treads and wheels.
- `W3DRopeDraw`, `W3DTracerDraw` and `W3DDebrisDraw` for GenericRope, GenericTracer
  and GenericDebris.

Fix new play-test reports first, tracing the original call sites (D32 in
[DECISIONS](DECISIONS.md)).

## Outcome

- Each of these draw modules draws as in the original. The logic supplies the state
  it needs, such as the stream's projectile ids or the rope's length and speed.
- [VIEWER](VIEWER.md#particles) and [MODELS](MODELS.md) drop "other factions'
  specialized draw modules" from their boundaries.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- [VIEWER](VIEWER.md), [MODELS](MODELS.md) and the original `W3D*Draw.cpp` files
  via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Exact-name stock-data viewer tests cover a Toxin Tractor stream and a Quad Cannon's
  treads. Relevant unit tests, formatting and Clippy pass headlessly.
