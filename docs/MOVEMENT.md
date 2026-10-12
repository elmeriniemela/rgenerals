# Ground move orders

A selected Ranger given an ordinary move GameMessage now follows the original
route through the original AI path: group dispatch, destination adjustment and goal
occupancy, the pathfind queue, `findPath`, path following and arrival back to
AI_IDLE. Evidence is source-derived/synthetic plus local stock-data integration; no
stock executable comparison has run.

## Demo

```bash
python3 tools/demo.py combat --scenario scenarios/ranger-move-route.json --paused
python3 tools/demo.py combat --scenario scenarios/ranger-move-route.json --pathfind-grid --paused
```

On Tournament Desert, Ranger 1 starts at (1010, 649) and is ordered to (1899, 1597)
at 1 second. It settles onto its pathfind cell at start, walks north-east, turns at
the cliff band near (1216, 1134), then heads to the adjusted goal (1890.5, 1580.5)
and returns to idle at tick 1662 (about 55 seconds). Ranger 2 stands near the
destination and never moves; both acquire each other and fight after arrival. With `--pathfind-grid` the route can be compared with
the cliff/water classification. Walking animation is not ported; the Ranger slides
in its idle pose while turning to face its controller heading.

## Ported path

Scenarios opt in with `"movement": true` (requires terrain). The host builds the
ground grid on the world's terrain and a per-template spec from SET_NORMAL legs
locomotors (`CloseEnoughDist`, `Surfaces`, bounding circle radius); CrusherLevel above
zero and CloseEnoughDist3D are rejected. Locomotors are created after objects in
object-ID order (three constructor draws each), as for the diagnostic probes, and
each mover's position is registered in the pathfinder.

- `AIGroup::groupMoveToPosition` for a one-member player group: goal removal,
  `clampWaypointPosition`, `computeIndividualDestination` with group-destination
  `adjustDestination` and `updateGoal`, then `aiMoveToPosition` with
  `setGoalPositionClipped`. The skipped `findGroundPath` result is consumed only by
  column moves of three or more infantry.
- AIMoveToState/AIInternalMoveToState: adjustment/snap and `updateGoal` on enter,
  `requestPath`, waiting, goal update on path arrival, MIN_REPATH_TIME/`isSamePosition`
  repaths, close-enough arrival with the four-cell guard, `friend_endingMove`.
- AIUpdateInterface: the pathfind queue after module updates (5,000-cell budget),
  `doPathfind`/`computePath`, wake rules, the movement-complete goal snap,
  `doLocomotor` POSITION_ON_PATH via `computePointOnPath` with bump-speed rules, and
  `getLocomotorDistanceToGoal`. `setFinalPosition` never enables its slide in 1.04.
- AIIdleState::doInitIdleState moves ground units onto their goal cell on frames 0–1.
- Every position change updates pathfinder position occupancy; destruction removes it.

## Around map structures

```bash
python3 tools/demo.py combat --build --scenario scenarios/ranger-move-map.json --pathfind-grid --paused
```

Tournament Desert with its ObjectsList: Ranger 1 (ID 143) starts at (1220, 1215) west
of two civilian buildings and is ordered at 1 s to (1500, 1250), straight through
them. The goal adjusts to (1480.5, 1280.5); the route detours north around both
buildings (magenta cells), turns down to the goal and arrives at tick 502 (about
17 s). Map objects are simulated but not drawn. The path cells avoid every footprint;
the infantry locomotor cuts one corner cell for three ticks between path nodes
(structure collision response is not ported).

## Attack approach

Attack orders approach out-of-range targets through the same services; see
[ATTACK](ATTACK.md#approach-and-chase-for-ground-movers). Two-unit demo:

```bash
python3 tools/demo.py combat --build --scenario scenarios/ranger-move-attack.json --paused
```

Ranger 1 walks north-east (1 s), stops at 10 s, is ordered at 11 s to attack Ranger 2
out of range, walks to a firing spot near (1240, 950) and fires from about 18 s.
Ranger 2 automatically returns fire without moving and dies at about 29.5 s;
Ranger 1 ends with 25 health.

## Boundaries

Recorded as diagnostics and never approximated: multi-unit/formation/column/gather
moves, aircraft quick paths, `findClosestPath`, `patchPath`,
`moveAllies`, blocked/stuck recovery (collisions are unported, so units never block),
tightenPath's uninitialized position read, damaged locomotor speeds and climbing
model conditions.

## Evidence

Search, occupancy, adjustment and point-on-path methods are covered by the route
oracle ([PATHFINDING](PATHFINDING.md#route-search)). Synthetic sim tests order a unit
across a cliff wall (it routes through the gap, arrives within one unit of its goal
and leaves fixed goal/position occupancy) and into an unreachable zone (boundary,
back to idle), with clone lockstep checksums every tick. `check_combat.py` asserts the
stock route, arrival tick and determinism; `check_viewer.py` compares every prepared
actor position and controller yaw with the CLI each tick.
