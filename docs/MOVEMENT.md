# Ground move orders

Move GameMessages follow the original AI path: group dispatch, destination adjustment
and goal occupancy, the pathfind queue, `findPath`, path following and arrival back to
AI_IDLE ([PATHFINDING](PATHFINDING.md#route-search), [LOCOMOTOR](LOCOMOTOR.md)).
Every terrain world moves ([OBJECTS](OBJECTS.md#one-world)); per-template specs come
from SET_NORMAL ground locomotors (CloseEnoughDist, Surfaces, GroupMovementPriority,
CrusherLevel). Attack approach uses the same services
([ATTACK](ATTACK.md#approach-and-chase-for-ground-movers)). Evidence: synthetic sim
tests (cliff gap, unreachable zone, lockstep clones) and the stock-data `movement::`
tests (local).

## Infantry group orders

Groups gather, then march in columns; a click inside the scaled group rectangle
gathers the members. Vehicle groups below MinVehiclesForGroup (stock 4) move
individually. Dozers back out, route around map structures, stop and resume.

## Moving allies out of the way

A new or blocked path runs `moveAllies`: idle allies under the mover's footprint take
`getMoveAwayFromPath` as a temporary AI_MOVE_OUT_OF_THE_WAY for up to ten seconds and
pass the request on two levels deep. The original runs this inside path computation;
here it runs after the mover's callback chain, in the same frame.

## Collisions

`processContactList` runs every touching pair that is not NO_COLLIDE: each object's
collide modules in behavior order (physics, SquishCollide, ToppleUpdate, transport
entry, the `CrateCollide` family), so crates, pilots, hijackers and saboteurs act only
on a real 3D contact.

## Burning infantry wander

`WanderAIUpdate` moves idle burning infantry by random 5–50 offsets, keeping the
original directional bias.

## Civilian repulsors

`CAN_BE_REPULSED` civilians flee repulsors and armed enemies in vision range along
`findSafePath` with SET_PANIC, then wander in place (SET_WANDER) until a repulsor
returns.

## Boundaries

- An AI with an empty locomotor set fails move orders, as `computePath` finds no
  path; only a world without movement services records the "locomotor/pathfinder not
  ported" boundary.
- Source undefined reads, damaged locomotor speeds and climbing model conditions are
  recorded as diagnostics and never approximated.
