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

## Scope and evidence

Controllers are created after object creation in object-ID order. The three draws are
literal, but original locomotor-set creation timing/order outside the current spawn path
is still unported. Damaged limits, wandering and blocked branches have arithmetic
coverage. Damage thresholds, bonuses/statuses, invalid-position recovery, other locomotor appearances, nonzero minimum speeds/Z forces, extra friction,
water/layers and collision callbacks remain open. Live routing and attack approach
are covered by [MOVEMENT](MOVEMENT.md).
The provider assumes legal terrain; it does not certify a route is passable.

The C++ harness extracts whole original constructor, controller/wrapper/turn/limit,
forward-speed/scrub and physics methods. Unsupported services abort rather than
invent results; legal terrain and no-Z-force branches are explicit bindings.
108 synthetic cases compare 12,960 complete frames, including RNG state,
position/orientation/velocity/acceleration, wander, braking, blocked and turn flags.
The vectors recorded the host's `sinf`/`cosf`, while simulation trig is portable
(`rsage-compat::numeric`, binary64 rounded once), so values agree to 1e-2 (relative
above 1) rather than bit for bit; in four cases the ULP crosses a controller
threshold late in the run (hover lift, a turn step) and the comparison ends at that
frame. (The generator no longer builds against the current physics harness.) The current demo also runs an autonomous duel through
[ATTACK](ATTACK.md#idle-acquisition-and-return-fire).

Yaw uses pinned `libm` binary64 `atan2`, rounded once to binary32, to retain
the frozen source-derived vectors across host math libraries. Ubuntu 24.04's
glibc 2.39 `atan2f` differs by one ULP on the first infantry turn from the
glibc 2.44 oracle-generation host. The unchanged full vectors pass with either
host's trig functions; a focused regression also covers signed zero and quadrants.
This scopes yaw rounding to these vectors, not Windows CRT or stock-executable
parity; oracle regeneration still depends on the generation host's math library.

Movement worlds hash each controller's wander, turn/braking flags and object BRAKING
status. Reports live inside the final and per-tick physics reports.

```bash
python3 tools/locomotor.py --check
```

## Crusader treads

`moveTowardsPositionTreads` (zero pivot only) turns by `rotateTowardsPosition`, slows
with the turn angle (`goalSpeed = (1 - |rel|/(PI/4)) * desired`, 0.6 x speed inside two
path cells while still turning), then brakes with its own `m_brakingFactor` (clamped to
5). Stock `CrusaderLocomotor`: speed 30/25 damaged, acceleration/braking 1000,
turn rate 180 degrees/second. 48 oracle cases / 6,720 frames match within the tolerance above
(the oracle now compiles with `-fexcess-precision=fast` so float literals such as
`0.6f` stay single precision; other vectors are unchanged). Pivot offsets and
tread-mark/animation presentation are unported.

## USA dozer wheels

AmericaVehicleDozer uses FOUR_WHEELS despite its tracked model. Its stock definition
supplies speed 30/30, damaged speed 25/30, acceleration 30/900 (damaged 8/900),
braking 50/900, turn rate 90 degrees/second (damaged 60), MinTurnSpeed 25/30,
TurnPivotOffset -0.5 and CanMoveBackwards Yes. Original wheel logic retains reverse
and three-point flags, speed-scaled turning, projected half/end passability checks,
slowdown, the 90-frame donut timer and the braking-factor overwrite to 1.0.
Pivot turning preserves the planar matrix column across updates, including original
Matrix3D multiplication order and cached atan2 yaw refresh after physics translation.
No additional RNG draws occur. The oracle now binds the original matrix methods;
its wheel cases cover pivots, reverse, three-point turns, braking, damaged limits,
blocked projection and stun. Stock dozer integration covers routing, stop and resume.
Construction, repair/mine tasks, suspension, crushing collisions and vehicle groups
remain outside this slice. The source arithmetic agreement does not establish full
runtime compatibility.

## Airborne HOVER (Chinook)

`ChinookLocomotor` (HOVER, Surfaces AIR, ZAxisBehavior SURFACE_RELATIVE_HEIGHT,
PreferredHeight 100) runs through the same wrapper. Motion is the original
`moveTowardsPositionOther` (force along the pre-rotation direction, 1.05-fudged
slowdown, braking at `Braking`); `handleBehaviorZ` and `calcLiftToUseAtPt` apply
mass-scaled lift against gravity after every move or hold, and `maintainCurrentPositionHover`
brakes a drifting hold. Airborne objects never count as blocked. Yaw keeps the
transform-row rounding after idle physics refreshes. Flying movers build the
two-node `getAircraftPath` immediately (`canComputeQuickPath`), measure
`computeFlightDistToGoal`, skip ground goal/occupancy bookkeeping and the ground
arrival sanity check, and `checkForAdjust` assumes aircraft paths exist; a goal on a
cliff cell still moves to the nearest legal cell like the original. The diagonal
overshoot visible in `base::base_expansion` comes from the original
`getForwardSpeed2D` product quirk (above), not from the port.

The oracle gained 40 HOVER cases (sloped synthetic surface, damaged lift, hold,
Z damping/speed limit, airborne blocked input; 6,400 frames) that match within the same tolerance.
`AllowAirborneMotiveForce` replaces a misspelled host token. Water surfaces,
pitch/roll suspension, tall-building path jogs and ChinookAIUpdate's
passenger/airfield/combat-drop states remain unported. Sources: [SOURCE_INDEX](SOURCE_INDEX.md).
The viewer draws the Chinook in its static bind pose; rotor animation is unported.

WINGS also accepts RELATIVE_TO_HIGHEST_LAYER for the Hellfire drone (highest layer
is ground until bridges are ported). SET_PANIC supplies the Battle Drone's repair
movement; PRECISE_Z_POS can be toggled independently of ULTRA_ACCURATE, and
CloseEnoughDist3D measures 3D arrival. These paths are covered by the stock
[drone tests](UPGRADES.md#drones). Aircraft goals are owned by [PATHFINDING](PATHFINDING.md);
runway flight and THRUST missiles by [AIRCRAFT](AIRCRAFT.md) and [PROJECTILE](PROJECTILE.md).

## Ground force and translation physics

Terrain-backed object worlds now run the original PhysicsBehavior force,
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
kill-when-resting follow the original update ([OCL](OBJECTS.md#death-effects-and-objectcreationlists); 24 extracted-C++ cases).
Containment, freefall/stun state, deck/layer handling, fall-damage application and
landing callbacks remain open. The core calculates source falling-damage amounts
but reports the unported application boundary. No overlap is treated as a collision.
The module remains a stub in worlds without logical terrain.

### Shared state and evidence

Terrain-backed worlds add the physics definitions to the configuration identity and
hash velocities, acceleration, previous acceleration, motive expiry and airborne/update
flags into the world checksum. The CLI reports final/per-tick physics state. The viewer
prepares instances from absolute gameplay XYZ plus a model-foot offset.

The C++ oracle extracts whole original force, friction, translation update and
sleep methods. Its nonrotating/nonbouncing ground-layer harness records callbacks
instead of invoking unported modules. Twenty-four synthetic cases cover 2,880
frames with exact float-bit comparison: slope/air friction, force accumulation,
motive expiry, clamp/stop, held/braking/stick flags, landing and damage amounts.

```bash
python3 tools/physics.py --check
```
