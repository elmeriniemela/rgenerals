# Next: firestorm and nuke scorch marks

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals. A
stock terrain gap remains in [TERRAIN](TERRAIN.md): scorches from
`FirestormDynamicGeometryInfoUpdate` and `NeutronMissileSlowDeathUpdate` are not
ported, so China's firestorms and nuclear missiles leave no burn marks. The logic
already ports both modules. Fix new play-test reports first, tracing the original
call sites (D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- The firestorm and the neutron missile's slow death add their scorches with
  the original radius, scorch type and timing, as the Particle Cannon's beam
  does.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- [TERRAIN](TERRAIN.md) scorch section, `crates/rsage-viewer/src/scorch.rs` and the
  original `FirestormDynamicGeometryInfoUpdate.cpp` and
  `NeutronMissileSlowDeathUpdate.cpp` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Exact-name tests cover each module's scorch radius and timing. Relevant unit
  tests, formatting and Clippy pass headlessly.
