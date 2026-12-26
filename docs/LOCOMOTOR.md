# Locomotors and physics

The original TWO_LEGS, FOUR_WHEELS (also MOTORCYCLE), TREADS and HOVER controllers
drive authoritative positions through PhysicsBehavior; WINGS and THRUST belong to
[AIRCRAFT](AIRCRAFT.md). Locomotor INI fields come from the generated tables with
constructor defaults and damaged-field fallbacks; unsupported appearance, Z,
minimum-speed or surface configurations are rejected. Move orders reach the
controllers through the pathfinder ([MOVEMENT](MOVEMENT.md)); a frame without a
locomotor command maintains or stops. Evidence: synthetic arithmetic tests,
source-derived ports and stock-data movement tests (local).

## Treads and legs

`moveTowardsPositionTreads` turns, slows with the turn angle and brakes with its own
braking factor; a TREADS TurnPivotOffset (the Sentry Drone) turns around that pivot.
Legs move and turn with the original braking correction.

## USA dozer wheels

FOUR_WHEELS keeps reverse and three-point turns, speed-scaled turning, projected
`validMovementTerrain` checks (a dozer born inside its Command Center backs out), the
donut timer and the braking-factor overwrite. Suspension is client presentation
([MODELS](MODELS.md#static-dozer)).

## Ground HOVER

`moveTowardsPositionHover` without lift creeps the Dragon Tank's fire-wall segments at
MinSpeed. Every HOVER locomotor sets and clears OVER_WATER over water, so boats show
their wake states.

## Airborne HOVER (Chinook)

SURFACE_RELATIVE_HEIGHT lift against gravity (`handleBehaviorZ`, `calcLiftToUseAtPt`)
and hover braking. Flyers build their path at once; aircraft paths jog around
KINDOF_AIRCRAFT_PATH_AROUND buildings (`getAircraftPath`), and WINGS destinations near
them are clipped (`circleClipsTallBuilding`).

## Ground force and translation physics

PhysicsBehavior ports force through inverse mass, motive force, ground and
aerodynamic friction, gravity, the velocity clamp, terrain contact, sleep on the
sleepy heap, tumbling, bounce, kill-when-resting, freefall with FALLING damage and
held riders skipping physics. Without logical terrain the module stays a stub.

## Not ported

- A TWO_LEGS turn pivot; locomotor-set creation timing outside the current spawn path.
- Deck and layer handling and general landing callbacks in physics; overlaps are never
  treated as collisions here ([MOVEMENT](MOVEMENT.md#collisions) owns collisions).
