# Infantry ground controller

The original TWO_LEGS controller now drives authoritative Ranger positions through
PhysicsBehavior. This is a bounded ground-controller subsystem: zero minimum speed,
zero turn pivot, NO_Z_MOTIVE_FORCE, legal ground positions and unmodified locomotor
limits. It is synthetic/source-derived plus local integration evidence, not stock
executable verification or completed movement-order gameplay.

## Demo and input boundary

```bash
python3 tools/demo.py combat --scenario scenarios/ranger-locomotor-goals.json --paused
```

Unit 1 receives its first controller goal at 1 second, holds at 6 seconds, turns
toward a second goal at 8 seconds, returns at 14 seconds and holds/fires at 20 seconds.
The shared core owns position, orientation, velocity and terrain contact. The viewer
uses actual controller orientation, with the game XY/Z to display XZ/Y axis swap;
headless checks compare every prepared instance position and controller yaw.
Idle/fire animation previews remain; walking-animation selection is not ported.
User visual-review state is tracked only in [NEXT](NEXT.md).

`locomotor_probes` are explicit diagnostic goal-provider inputs, not GameMessages.
A nonnull goal follows AIUpdate's POSITION_EXPLICIT call convention: path distance
zero and maximum healthy speed. Null invokes infantry maintain/stop. Existing
GameMessage move commands still hold at their unported pathfinder boundary.
No synthetic path or per-frame authored position is used. The original explicit
braking correction directly moves XY after the first braking frame; this source
behavior is retained rather than presented as ordinary path following.

## Original controller behavior

The host consumes the existing generated Locomotor INI tables, selects SET_NORMAL,
applies constructor defaults and damaged-field fallbacks, and rejects unsupported
appearance/Z/pivot/minimum-speed/friction/surface configurations. Stock Ranger uses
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
timing/order is still unported. This avoids changing frozen fixture RNGs before the
full lifecycle is integrated. The diagnostic host supplies healthy, nonstunned,
unblocked input; damaged limits, wandering and blocked branches have arithmetic
coverage. Damage thresholds, bonuses/statuses, invalid-position recovery, other
locomotor appearances, nonzero pivots/minimum speeds/Z forces, extra friction,
Pathfinder, water/layers, collision callbacks and attack approach/chase remain open.
The provider assumes legal terrain; it does not certify a route is passable.

The C++ harness extracts whole original constructor, controller/wrapper/turn/limit,
forward-speed/scrub and physics methods. Unsupported services abort rather than
invent results; legal terrain and no-Z-force branches are explicit bindings.
Thirty-six synthetic cases compare 4,320 complete frames bit for bit, including
RNG state, position/orientation/velocity/acceleration, wander, braking, blocked and
turn flags. Synthetic world tests cover input validation without mutation, wake
ordering, hold, cloning, destruction and constructor draw count. Local stock checks
cover goal/hold/return, loaded limits and per-tick CLI/viewer agreement. The
current demo also runs an autonomous duel through
[ATTACK](ATTACK.md#idle-acquisition-and-return-fire).

Opt-in worlds use `rsage-object-world-locomotor-v1`: configuration includes the
controller definitions and probe records; state includes cursor, goals, wander,
turn/braking flags and object BRAKING status. Reports live inside the shared final
and per-tick physics reports. Existing legacy, object, terrain and force-demo
checksums remain unchanged. The new demo ends at `658da39c`.

```bash
python3 tools/reference/locomotor.py --check
python3 tools/verify.py --component combat --profile artifacts/stock.json
python3 tools/verify.py --full --profile artifacts/stock.json
```

Full headless acceptance passed all 22 outer steps:
`artifacts/verification/20261011T183424Z-1f7091d8/summary.json`.
After strengthening the blocked-turn regression, affected combat/reference/stock
and CLI/viewer checks also passed:
`artifacts/verification/20261011T183612Z-25bd0ee5/summary.json`.
