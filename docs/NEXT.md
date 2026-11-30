# Next: MOTORCYCLE and THRUST body motion

Milestone 7a ([PLAN](PLAN.md#milestones)) waits on the user's per-faction play-test
sign-off. Milestone 7b's backlogs are empty, and 7c owns the original visuals. One
stock presentation gap remains in [VIEWER](VIEWER.md#playing): `Drawable`'s
`calcPhysicsXformMotorcycle` and `calcPhysicsXformThrust`. GLA Combat Bikes draw
without their lean, wheelie and airborne pitch, and THRUST locomotors draw without
their wobble. `sway.rs` already ports the wheel, tread, hover and wing appearances.
Fix new play-test reports first, tracing the original call sites (D32 in
[DECISIONS](DECISIONS.md)).

## Outcome

- A Combat Bike leans into turns, pitches with acceleration and in the air, and
  keeps its wheel info as the original's MOTORCYCLE xform does. THRUST objects with
  a wobble rate sway as `calcPhysicsXformThrust` does.

## First reads

- [STATUS](STATUS.md), [PLAN](PLAN.md#milestones) (7c) and
  [WORKFLOW](WORKFLOW.md#verification).
- [VIEWER](VIEWER.md#playing), `crates/rsage-viewer/src/sway.rs` and the original
  `Drawable.cpp` via [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Source-derived `sway::tests` cover the MOTORCYCLE lean and airborne pitch and the
  THRUST wobble. Relevant unit tests, formatting and Clippy pass headlessly.
