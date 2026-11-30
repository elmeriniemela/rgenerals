# Next: neutron blasts burn what they reach

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals. A
stock gap remains in [TERRAIN](TERRAIN.md): `NeutronMissileSlowDeathUpdate`'s blasts
set no MODELCONDITION_BURNED on what they reach. So trees and props hit by China's
nuclear missile keep their unburned look, and their shadows stay. Fix new play-test
reports first, tracing the original call sites (D32 in [DECISIONS](DECISIONS.md)).

## Outcome

- A neutron blast sets BURNED on each object it reaches, as
  `NeutronMissileSlowDeathUpdate::doBlast` does. Burned trees and props draw their
  BURNED condition, and a toppled burned tree's stump stays burned
  (`ToppleUpdate`).

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- [TERRAIN](TERRAIN.md) scorch section, and the original
  `NeutronMissileSlowDeathUpdate.cpp` and `ToppleUpdate.cpp` via
  [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- An exact-name stock test checks the BURNED condition after a blast. Relevant unit
  tests, formatting and Clippy pass headlessly.
