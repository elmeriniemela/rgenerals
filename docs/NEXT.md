# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

Next port airborne parachute destruction and rider freefall through the existing
physics and shared draw paths, then address play-test reports within the
[milestone 6 checklist](PLAN.md#milestones).
Linked two-turret and AltTurret AI stay reported boundaries for 7a.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- [TRANSPORT](TRANSPORT.md), [AIRCRAFT](AIRCRAFT.md), [MODELS](MODELS.md), then
  original ParachuteContain::onDie/onRemoving and PhysicsBehavior::update via
  [SOURCE_INDEX](SOURCE_INDEX.md). Keep source content
  read-only.

## Acceptance

- Match the original rider release, FreeFallDamagePercent, fall physics and
  FREEFALL condition when an airborne parachute dies; clear freefall on ground
  contact, using the existing authoritative simulation and primary/auxiliary sampler.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
