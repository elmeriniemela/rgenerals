# Ground controllers

Original TWO_LEGS, FOUR_WHEELS and TREADS controllers drive authoritative ground positions
through PhysicsBehavior. The supported configurations use zero minimum speed and
NO_Z_MOTIVE_FORCE. Evidence is synthetic/source-derived plus stock-data integration;
no stock executable has been used as an oracle. [MOVEMENT](MOVEMENT.md) owns the
live GameMessage path; the older goal-provider demo remains available.

## Demo and input boundary

```bash
cargo run --release -p rsage-viewer -- scenarios/ranger-locomotor-goals.json --paused
```

Unit 1 receives its first controller goal at 1 second, holds at 6 seconds, turns
toward a second goal at 8 seconds, returns at 14 seconds and holds/fires at 20 seconds.
The shared core owns position, orientation, velocity and terrain contact. The viewer
uses actual controller orientation, with the game XY/Z to display XZ/Y axis swap;
headless checks compare every prepared instance position and controller yaw.
Idle/fire animation previews remain; walking-animation selection is not ported.
User visual-review state is tracked only in [UAT](UAT.md).

`locomotor_probes` are explicit diagnostic goal-provider inputs, not GameMessages.
A nonnull goal follows AIUpdate's POSITION_EXPLICIT call convention: path distance
zero and maximum healthy speed. Null invokes infantry maintain/stop. Live move orders use the shared pathfinder ([MOVEMENT](MOVEMENT.md)).
No synthetic path or per-frame authored position is used. The original explicit
braking correction directly moves XY after the first braking frame; this source
behavior is retained rather than presented as ordinary path following.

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
The AI update runs the controller before the physics phase. Probe inputs wake AI
through the original wake-delay rule; physics is awakened by motive force. Partition
coverage follows module updates. Destruction removes controller state and ignores
later inputs for that object.

## Scope and evidence

Controller construction is deliberately opt-in after object creation, in diagnostic
object-ID order. The three draws are literal, but original locomotor-set creation
timing/order outside the current spawn path is still unported. This avoids changing frozen fixture RNGs before the
full lifecycle is integrated. The diagnostic host supplies healthy, nonstunned,
unblocked input; damaged limits, wandering and blocked branches have arithmetic
coverage. Damage thresholds, bonuses/statuses, invalid-position recovery, other locomotor appearances, nonzero minimum speeds/Z forces, extra friction,
water/layers and collision callbacks remain open. Live routing and attack approach
are covered by [MOVEMENT](MOVEMENT.md).
The provider assumes legal terrain; it does not certify a route is passable.

The C++ harness extracts whole original constructor, controller/wrapper/turn/limit,
forward-speed/scrub and physics methods. Unsupported services abort rather than
invent results; legal terrain and no-Z-force branches are explicit bindings.
108 synthetic cases compare 12,960 complete frames bit for bit, including
RNG state, position/orientation/velocity/acceleration, wander, braking, blocked and
turn flags. Synthetic world tests cover input validation without mutation, wake
ordering, hold, cloning, destruction and constructor draw count. Local stock checks
cover goal/hold/return, loaded limits and per-tick CLI/viewer agreement. The
current demo also runs an autonomous duel through
[ATTACK](ATTACK.md#idle-acquisition-and-return-fire).

Yaw uses pinned `libm` binary64 `atan2`, rounded once to binary32, to retain
the frozen source-derived vectors across host math libraries. Ubuntu 24.04's
glibc 2.39 `atan2f` differs by one ULP on the first infantry turn from the
glibc 2.44 oracle-generation host. The unchanged full vectors pass with either
host's trig functions; a focused regression also covers signed zero and quadrants.
This scopes yaw rounding to these vectors, not Windows CRT or stock-executable
parity; oracle regeneration still depends on the generation host's math library.

Opt-in worlds use `rsage-object-world-locomotor-v1`: configuration includes the
controller definitions and probe records; state includes cursor, goals, wander,
turn/braking flags and object BRAKING status. Reports live inside the shared final
and per-tick physics reports.

```bash
python3 tools/reference/locomotor.py --check
RSAGE_PROFILE=artifacts/stock.json bash tools/check.sh
```

Full headless acceptance passed at that checkpoint (2026-10-11), including after
strengthening the blocked-turn regression.

## Crusader treads

`moveTowardsPositionTreads` (zero pivot only) turns by `rotateTowardsPosition`, slows
with the turn angle (`goalSpeed = (1 - |rel|/(PI/4)) * desired`, 0.6 x speed inside two
path cells while still turning), then brakes with its own `m_brakingFactor` (clamped to
5). Stock `CrusaderLocomotor`: speed 30/25 damaged, acceleration/braking 1000,
turn rate 180 degrees/second. 48 oracle cases / 6,720 frames match every float bit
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
overshoot visible in `scenarios/chinook-flight.json` comes from the original
`getForwardSpeed2D` product quirk (above), not from the port.

The oracle gained 40 HOVER cases (sloped synthetic surface, damaged lift, hold,
Z damping/speed limit, airborne blocked input; 6,400 frames) that match bit for bit.
`AllowAirborneMotiveForce` replaces a misspelled host token. Water surfaces,
ultra-accurate/precise-Z takeoff and landing, pitch/roll suspension,
tall-building path jogs, aircraft goal cells, WINGS/THRUST and ChinookAIUpdate's
passenger/airfield/combat-drop states remain unported. Sources: [SOURCE_INDEX](SOURCE_INDEX.md).
Demo: `cargo run --release -p rsage-viewer -- scenarios/chinook-flight.json --paused`
(static Chinook bind pose; rotor animation is unported).
