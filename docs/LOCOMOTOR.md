# Ground controllers

Original TWO_LEGS, FOUR_WHEELS and TREADS controllers drive authoritative ground positions
through PhysicsBehavior; MOTORCYCLE (the Combat Bike) uses the FOUR_WHEELS controller, as the
original does. A TREADS TurnPivotOffset (the Sentry Drone) turns the object around that point
of its bounding circle (`rotateObjAroundLocoPivot`); the treads' relative angle is still measured
from the center. A TWO_LEGS pivot stays unsupported. The supported configurations use zero minimum speed and
NO_Z_MOTIVE_FORCE. Evidence is synthetic/source-derived plus stock-data integration;
no stock executable has been used as an oracle. [MOVEMENT](MOVEMENT.md) owns the
live GameMessage path.

## Input boundary

The shared core owns position, orientation, velocity and terrain contact; move orders
reach the controllers through the pathfinder ([MOVEMENT](MOVEMENT.md)); an AIUpdate
frame without a locomotor command invokes maintain/stop. The original explicit braking
correction directly moves XY after the first braking frame; this source behavior is
retained.

## Original controller behavior

The host consumes the existing generated Locomotor INI tables, selects SET_NORMAL,
applies constructor defaults and damaged-field fallbacks, and rejects unsupported
appearance/Z/minimum-speed/friction/surface configurations. Legs require a zero pivot. Stock Ranger uses
BasicHumanLocomotor: speed 20/30, damaged speed 10/30, acceleration 100/900,
damaged acceleration 50/900, braking 100/900, turn rate 500 degrees/second and
StickToGround Yes. Ground/rubble surfaces are accepted; passability is not inferred.

The controller preserves three constructor logic RNG draws even when wander width
is zero. Wander offset/increment/direction persist without additional tick draws.
Turning normalizes to (-PI, PI], uses the original angle-to-position-to-angle round
trip and retains TURN_NONE for the final partial turn. Speed is reduced according
to the preturn angle difference; acceleration/braking force is mass-scaled and
clipped to the required delta. Slowdown retains the 1.05 fudge. Blocked motion
scrubs XY velocity and turns without rewriting the physics turning flag;
airborne/downhill motive restrictions are retained.
Physics forward speed keeps its unusual signed square root of squared component
products, rather than replacing it with a dot product.

The original wrapper marks even zero motive force, distinguishes locomotor braking
from the object's previous BRAKING status, and preserves the one-frame delay before
explicit XY correction. Maintain clears locomotor braking and scrubs XY only while
motive is active; object BRAKING status persists until another move update sets it.
The AI update runs the controller before the physics phase; physics is awakened by
motive force. Partition coverage follows module updates. Destruction removes
controller state.

`Locomotor::fixInvalidPosition` samples the 3x3 neighborhood at ten-unit offsets
when a ground mover enters illegal terrain. It applies the original mass-scaled
forces away from invalid cells before pursuing the next path point, allowing an
already escaping mover to continue. Dozers and ALLOW_INVALID_POSITION bypass
recovery. Synthetic evidence: `invalid_cliff_position_pushes_back_without_impeding_escape`.

A set of several locomotors (Colonel Burton's, the Saboteur's and the Combat Bike's
ground and cliff locomotors) constructs each in set order with its draws.
`chooseGoodLocomotorFromCurrentSet` runs before each AI update: the set's first
locomotor legal on the object's pathfind cell becomes current (none legal keeps the
current one) and drops precise-Z and ultra-accurate movement. The CLIMBER appearance
moves by `moveTowardsPositionClimb`: CLIMBING starts more than a cell above or below
the path goal and ends within a unit; while climbing, ground falling away one unit
toward the goal turns the climber around to back down it, and a slope steeper than
one divides the speed by four times the slope. Group speed is not recomputed on a
change. Evidence: `movement::colonel_burton_backs_down_a_cliff`.

## Scope and evidence

Controllers are created after object creation in object-ID order. The three draws are
literal, but original locomotor-set creation timing/order outside the current spawn path
is still unported. Damaged limits, wandering and blocked branches have arithmetic
coverage; the live appearances, pivots, Z behaviours and upgrades are described below,
in [AIRCRAFT](AIRCRAFT.md) and in [UPGRADES](UPGRADES.md). Live routing and attack
approach are covered by [MOVEMENT](MOVEMENT.md).
The provider assumes legal terrain; it does not certify a route is passable.

The constructor, controller/wrapper/turn/limit, forward-speed/scrub and physics
methods are ported from the source; unsupported services are explicit boundaries.
Yaw uses portable `rgenerals-compat::numeric::atan2` (binary64 libm, rounded once): host
`atan2f` implementations differ by an ULP even on a first infantry turn, which would
split replays between machines; a focused test pins the bits, signed zero and
quadrants. The autonomous duel runs through
[ATTACK](ATTACK.md#idle-acquisition-and-return-fire).

Movement worlds hash each controller's wander, turn/braking flags and object BRAKING
status. Reports live inside the final and per-tick physics reports.

## Crusader treads

`moveTowardsPositionTreads` (zero pivot only) turns by `rotateTowardsPosition`, slows
with the turn angle (`goalSpeed = (1 - |rel|/(PI/4)) * desired`, 0.6 x speed inside two
path cells while still turning), then brakes with its own `m_brakingFactor` (clamped to
5). Stock `CrusaderLocomotor`: speed 30/25 damaged, acceleration/braking 1000,
turn rate 180 degrees/second. Float literals such as `0.6f` stay single precision.
A nonzero `TurnPivotOffset` turns the hull around its pivot (`rotateObjAroundLocoPivot`).

## USA dozer wheels

AmericaVehicleDozer uses FOUR_WHEELS despite its tracked model. Its stock definition
supplies speed 30/30, damaged speed 25/30, acceleration 30/900 (damaged 8/900),
braking 50/900, turn rate 90 degrees/second (damaged 60), MinTurnSpeed 25/30,
TurnPivotOffset -0.5 and CanMoveBackwards Yes. Original wheel logic retains reverse
and three-point flags, speed-scaled turning, projected half/end `validMovementTerrain`
checks (structure and impassable cells pass, so a dozer born inside its Command Center
backs out rather than pivoting in place, `movement::dozer_backs_out_of_its_command_center`),
slowdown, the donut timer (within four cells of the goal the wheels brake once 2.5 s
pass; `startMove` on every move and `locoUpdate_maintainCurrentPosition` restart it)
and the braking-factor overwrite to 1.0.
Pivot turning preserves the planar matrix column across updates, including original
Matrix3D multiplication order and cached atan2 yaw refresh after physics translation.
No additional RNG draws occur. Stock dozer integration covers routing, stop and resume.
Construction, repair/mine tasks, crushing collisions and vehicle groups remain outside
this slice; suspension is client presentation ([MODELS](MODELS.md#static-dozer)).

## Ground HOVER (fire wall segments)

`InchForwardLocomotor` (HOVER, Surfaces GROUND RUBBLE, NO_Z_MOTIVE_FORCE, MinSpeed 25)
moves the Dragon Tank's FireWallSegment objects. `moveTowardsPositionHover` runs
`moveTowardsPositionOther` without lift, and its slowdown drops to MinSpeed rather
than to zero, so WanderAIUpdate's short random moves keep the burning segment creeping
until DeletionUpdate removes it (`combat::dragon_tank_lays_a_creeping_fire_wall`).
Every HOVER locomotor's `moveTowardsPositionHover` also keeps its OVER_WATER flag and
model condition: set while the new position is under water (`TerrainLogic::isUnderwater`),
cleared on leaving it, so boats and the amphibious transport show their wake states
(`movement::chinook_flags_over_water_across_a_river`).

## Airborne HOVER (Chinook)

`ChinookLocomotor` (HOVER, Surfaces AIR, ZAxisBehavior SURFACE_RELATIVE_HEIGHT,
PreferredHeight 100) runs through the same wrapper. Motion is the original
`moveTowardsPositionOther` (force along the pre-rotation direction, 1.05-fudged
slowdown, braking at `Braking`); `handleBehaviorZ` and `calcLiftToUseAtPt` apply
mass-scaled lift against gravity after every move or hold, and `maintainCurrentPositionHover`
brakes a drifting hold. Airborne objects never count as blocked. Yaw keeps the
transform-row rounding after idle physics refreshes. Flying movers build their path immediately (`canComputeQuickPath`); for
KINDOF_AIRCRAFT it is `getAircraftPath`. That path starts at the destination's
height and jogs around each KINDOF_AIRCRAFT_PATH_AROUND building whose obstacle cells
it crosses: three points at the building's bounding radius plus two cells, up to 20
segment checks (`segmentIntersectsTallBuilding`). A WINGS flyer first moves a
destination within 100 of such a building to 100 plus that radius off it
(`circleClipsTallBuilding`). A Chinook does not avoid its combat-drop target
(`getBuildingToNotPathAround`). Evidence:
`aircraft::aircraft_path_around_a_tall_building`. They measure
`computeFlightDistToGoal`, skip ground goal/occupancy bookkeeping and the ground
arrival sanity check, and `checkForAdjust` assumes aircraft paths exist; a goal on a
cliff cell still moves to the nearest legal cell like the original. The diagonal
overshoot visible in `base::base_expansion` comes from the original
`getForwardSpeed2D` product quirk (above), not from the port.

`AllowAirborneMotiveForce` replaces a misspelled host token. SURFACE_RELATIVE_HEIGHT
measures the preferred height from `getSurfaceHtAtPt`: the water table where the ground
is under it, else the ground (`aircraft::comanche_flies_over_the_water_surface`; body
pitch and roll are client presentation, [GAME](GAME.md#playing)); its transport flight is in [TRANSPORT](TRANSPORT.md#chinook-transport-flight).
Sources: [SOURCE_INDEX](SOURCE_INDEX.md).

`locoUpdate_moveTowardsPosition` clears braking for WINGS before publishing the
object's BRAKING status, so a jet that passes its goal to one side keeps flying and
circles it; braking would freeze its XY position in the air
(`aircraft::raptor_ordered_inside_its_turn_keeps_flying`).

HOVER and WINGS also accept RELATIVE_TO_HIGHEST_LAYER for the drones. On the ground
layer their preferred height is measured from the highest layer below
(`getHighestLayerForDestination`), so a drone over a bridge holds it above the deck
(`base::humvee_drone_hovers_over_a_bridge_deck`). SET_PANIC supplies the Battle Drone's repair
movement; PRECISE_Z_POS can be toggled independently of ULTRA_ACCURATE, and
CloseEnoughDist3D measures 3D arrival. These paths are covered by the stock
[drone tests](UPGRADES.md#drones). Aircraft goals are owned by [PATHFINDING](PATHFINDING.md);
runway flight and THRUST missiles by [AIRCRAFT](AIRCRAFT.md) and [PROJECTILE](PROJECTILE.md).

The dam flood's `WaterWaveLocomotor` (appearance OTHER, Surfaces AIR, ABSOLUTE_HEIGHT,
PreferredHeight 10.4) moves with `moveTowardsPositionOther` like HOVER. Its lift aims at
the preferred height over zero rather than the surface, and `maintainCurrentPositionOther`
holds position by scrubbing the 2D velocity to zero; the flood is in
[OBJECTS](OBJECTS.md#toppling).

## Ground force and translation physics

Terrain-backed object worlds run the original PhysicsBehavior force,
friction, gravity, translation and sleep path. This is synthetic/source-derived plus local integration evidence, not
stock-executable verification or completed move-command gameplay.

Every unit's movement goes through this path, so every moving gameplay test covers it.

### Original behavior and boundaries

Stock PhysicsBehavior definitions use the existing generated INI tables. The host
projects mass, frame-scaled gravity, friction, minimum fall speed and damage
factor. Original constructor defaults apply; authored friction multiplies by
`1/30` while default friction already is per frame. Terrain is read only; graphics,
I/O and clocks remain outside the authoritative core.

Force accumulates acceleration through inverse mass. Motive force bypasses its
own projection, then suppresses ordinary forward forces for ten frames. Ground
friction separates forward/lateral velocity, clamps coefficients and applies
mass-scaled opposing forces. Significantly airborne objects use aerodynamic
friction; its default zero can make downhill pushes travel further. Gravity is
added before friction, acceleration before velocity, and velocity before position.
Tiny velocity components clamp below 0.001. Terrain contact removes only excess
vertical velocity, preserving the original residual-velocity behavior on slopes.
Braking, held, stick-to-ground and airborne-friction branches have arithmetic tests.

Physics updates use the existing sleepy heap. `SLEEP_NONE`
means the next frame unless the module is already due. At rest, the original exact
zero/ground/motive predicates permit sleep forever. Partition coverage updates
follow module updates. Physics consumes no RNG draws; destruction removes its
state.

World integration supplies ordinary ground flags; locomotors set
braking/stick/friction options. Tumbling rotation (yaw/pitch/roll rates with damping), ground bounce, extra friction and
kill-when-resting follow the original update ([OCL](OBJECTS.md#death-effects-and-objectcreationlists)).
Held riders skip physics. `ALLOW_TO_FALL` and `IS_IN_FREEFALL` override ground
sticking until landing; freefall disables the object and supplies the shared
`FREEFALL` draw condition. Ground contact applies `FALLING` damage with `SPLATTED`
death and clears freefall. Canopy release is owned by
[AIRCRAFT](AIRCRAFT.md#payload-delivery). A stunned object does not move ([ATTACK](ATTACK.md#weapons-armor-and-damage)). Deck/layer handling and general
landing callbacks remain open. No overlap is treated as a collision.
The module remains a stub in worlds without logical terrain.

### Shared state and evidence

Terrain-backed worlds add the physics definitions to the configuration identity and
hash velocities, acceleration, previous acceleration, motive expiry, fall permissions
and airborne/update flags into the world checksum. The CLI reports final/per-tick physics state. The game client
prepares instances from absolute gameplay XYZ plus a model-foot offset.

Force, friction, translation update and sleep follow the original methods; synthetic
tests cover rejected forces, motive expiry and both fall flags through landing
(`physics::fall_flags_override_ground_sticking_and_clear_on_landing`).
