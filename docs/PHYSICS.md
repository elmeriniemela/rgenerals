# Ground force and translation physics

Terrain-backed object worlds now run the original PhysicsBehavior force,
friction, gravity, translation and sleep path. The new stock Ranger diagnostic
shows actual authoritative displacement, terrain contact and changing weapon
range. This is synthetic/source-derived plus local integration evidence, not
stock-executable verification or completed move-command gameplay.

## Demo

```bash
python3 tools/demo.py combat --scenario scenarios/ranger-physics-forces.json --paused
```

Space plays, Right steps, R restarts and C resets the camera. At roughly 2 seconds
unit 2 receives an outward force; at 6 seconds a return force brings it back.
Unit 1 moves diagonally at 10 seconds and receives a return force at 14 seconds.
Recorded attack orders at 8 and 16 seconds restart fire after the units return
to range. The HUD shows changing XY/Z, velocity and edge range. FORCE rows are
explicit diagnostic inputs, separate from original GameMessages. There is no
authored path, per-frame position track or constant-speed interpolation.

Normal move orders, chase/approach, avoidance and walking-animation selection
remain unported. Units can be idle while sliding; that reflects the independent
physics state. User visual review is tracked only in [NEXT](NEXT.md).

## Original behavior and boundaries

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

Physics updates use the existing sleepy heap. External forces wake even a sleeping
module; their input phase is after GameMessages and before updates. `SLEEP_NONE`
means the next frame unless the module is already due. At rest, the original exact
zero/ground/motive predicates permit sleep forever. Partition coverage updates
follow module updates. Physics consumes no RNG draws; destruction removes its
state and pending inputs to destroyed recipients are safely ignored.

World integration supplies ordinary ground flags except in the opt-in
[infantry-controller diagnostic](LOCOMOTOR.md), which sets braking/stick/friction options. Projectiles/aircraft, bouncing and kill-on-rest definitions are rejected in
terrain-backed worlds. Rotations, containment, object collision response, extra
friction, freefall/stun state, deck/layer handling, fall-damage application and
landing callbacks remain open. The core calculates source falling-damage amounts
but reports the unported application boundary. No overlap is treated as a collision.
The module remains a stub in worlds without logical terrain.

## Shared state and evidence

Terrain-backed worlds use `rsage-object-world-physics-v1`, extending partition
identity with physics definitions and force inputs, and state with velocities,
acceleration, previous acceleration, motive expiry, airborne/update flags and the
force cursor. Legacy probes and unattached object-world v3 fixtures are unchanged.
CLI/viewer share final/per-tick physics and partition reports. The viewer prepares
instances from absolute gameplay XYZ plus a model-foot offset; older fixed-position
probes retain their presentation offset. Headless checks compare every prepared
instance position with core positions without creating a window/GPU device.

The C++ oracle extracts whole original force, friction, translation update and
sleep methods. Its nonrotating/nonbouncing ground-layer harness records callbacks
instead of invoking unported modules. Twenty-four synthetic cases cover 2,880
frames with exact float-bit comparison: slope/air friction, force accumulation,
motive expiry, clamp/stop, held/braking/stick flags, landing and damage amounts.
Synthetic world tests verify asleep-module wake timing, range changes, partition
updates, cloning, destruction and unchanged random streams. Stock checks cover
force-driven displacement, leaving/returning to range, re-attack and shared reports.

```bash
python3 tools/reference/physics.py --check
python3 tools/verify.py --component combat --profile artifacts/stock.json
python3 tools/verify.py --full --profile artifacts/stock.json
```

Full headless acceptance passed all 21 outer steps, including installed suites:
`artifacts/verification/20261011T181113Z-8ca88618/summary.json`.
At that checkpoint the force demo ended at `8936ddf8` (36 shots, target death tick 670); the existing
terrain-backed command fixture intentionally becomes `b9ff157e` after physics
attachment and absolute Z updates. Its events/AI/RNG stay unchanged. All seven
legacy probes and the three unattached object-world fixtures retain their CRCs.

Idle acquisition now makes both Rangers fire during the force demo; its outcome
assertions track the resulting duel ([ATTACK](ATTACK.md#idle-acquisition-and-return-fire)).
