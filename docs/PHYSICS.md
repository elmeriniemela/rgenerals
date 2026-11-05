# Ground force and translation physics

Terrain-backed object worlds now run the original PhysicsBehavior force,
friction, gravity, translation and sleep path. This is synthetic/source-derived plus local integration evidence, not
stock-executable verification or completed move-command gameplay.

## Demo

Every unit's movement goes through this path; watch any moving scenario, for example
`cargo run --release -p rsage-viewer -- scenarios/ranger-group-move.json --paused`.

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

Physics updates use the existing sleepy heap. `SLEEP_NONE`
means the next frame unless the module is already due. At rest, the original exact
zero/ground/motive predicates permit sleep forever. Partition coverage updates
follow module updates. Physics consumes no RNG draws; destruction removes its
state.

World integration supplies ordinary ground flags; [locomotors](LOCOMOTOR.md) set
braking/stick/friction options. Tumbling rotation (yaw/pitch/roll rates with damping), ground bounce, extra friction and
kill-when-resting follow the original update ([OCL](OCL.md); 24 extracted-C++ cases).
Containment, object collision response, freefall/stun state, deck/layer handling, fall-damage application and
landing callbacks remain open. The core calculates source falling-damage amounts
but reports the unported application boundary. No overlap is treated as a collision.
The module remains a stub in worlds without logical terrain.

## Shared state and evidence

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
python3 tools/reference/physics.py --check
RSAGE_PROFILE=artifacts/stock.json bash tools/check.sh -p rsage-sim -p rsage-scenario
```
