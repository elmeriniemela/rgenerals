# Ground move orders

Selected Rangers and a single USA dozer given ordinary move GameMessages now follow the original
route through the original AI path: group dispatch, destination adjustment and goal
occupancy, the pathfind queue, `findPath`, path following and arrival back to
AI_IDLE. Evidence is source-derived/synthetic plus local stock-data integration; no
stock executable comparison has run.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/ranger-group-move.json --paused  # G: pathfinder overlay
```

On Tournament Desert, Ranger 1 starts at (1010, 649) and is ordered to (1899, 1597)
at 1 second. It settles onto its pathfind cell at start, walks north-east, turns at
the cliff band near (1216, 1134), then heads to the adjusted goal (1890.5, 1580.5)
and returns to idle at tick 1662 (about 55 seconds). Ranger 2 stands near the
destination and never moves; both acquire each other and fight after arrival. With the G overlay the route can be compared with
the cliff/water classification. The Ranger plays its run clip while moving, at a
rate matched to its speed ([MODELS](MODELS.md#run-animation)).

## Ported path

Every terrain scenario moves ([OBJECTS](OBJECTS.md#one-world)). The host builds the
ground grid on the world's terrain and a per-template spec from SET_NORMAL ground
locomotors (`CloseEnoughDist`, `Surfaces`, `GroupMovementPriority`, bounding circle
radius). CrusherLevel > 0 supplies the original pathfinder crusher flag; crushing
collisions remain unported. CloseEnoughDist3D is rejected. Locomotors are created after objects in
object-ID order (three constructor draws each), as for the diagnostic probes, and
each mover's position is registered in the pathfinder.

- `AIGroup::groupMoveToPosition` for player infantry: goal removal, group search,
  columns or nearest-first individual destinations, click-to-gather, waypoint/goal
  clipping, destination adjustment and occupancy. Group search also runs for one
  member when its thresholds permit; column placement needs MinInfantryForGroup.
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
cargo run --release -p rsage-viewer -- scenarios/ranger-move-map.json --paused  # G: pathfinder overlay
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
cargo run --release -p rsage-viewer -- scenarios/ranger-move-attack.json --paused
```

Ranger 1 walks north-east (1 s), stops at 10 s, is ordered at 11 s to attack Ranger 2
out of range, walks to a firing spot near (1240, 950) and fires from about 18 s.
Ranger 2 automatically returns fire without moving and dies at about 29.5 s;
Ranger 1 ends with 25 health.

## Boundaries

Recorded as diagnostics and never approximated: waypoint-append (off-map) moves,
aircraft paths, `patchPath`,
`moveAllies`, blocked/stuck recovery (collisions are unported, so units never block),
source undefined reads described below, damaged locomotor speeds and climbing
model conditions.

## Evidence

Search, occupancy, adjustment and point-on-path methods are covered by the route
oracle ([PATHFINDING](PATHFINDING.md#route-search)). Synthetic sim tests order a unit
across a cliff wall (it routes through the gap, arrives within one unit of its goal
and leaves fixed goal/position occupancy) and into an unreachable zone (boundary,
back to idle), with clone lockstep checksums every tick. The scenario expectations
assert the stock route and arrival; the viewer's installed test compares every
prepared actor position and controller yaw with the world each tick.

## Infantry group orders

```bash
cargo run --release -p rsage-viewer -- scenarios/ranger-group-move.json --paused
```

Three Rangers gather at 1 s, then march from 10 s around the Tournament Desert cliff
band in columns and finish near (1900, 1600) at about 68 s. Left-click selects one;
Shift-left-click adds another; right-click ground orders the selection. A click
inside the scaled group rectangle gathers the members. X stops and P saves a
replayable session. Collision response remains unported.

AIData supplies MinInfantryForGroup, MinDistanceForGroup and DistanceRequiresGroup;
GameData supplies GroupMoveClickToGatherFactor. The ground search uses diameter six
and its original narrowing costs/optimization. Column placement retains the three/
five-column threshold, priority balancing, stagger, corner waypoints and map clamps.
The iterator prepends insertions and merges stably: equal-distance ties reverse
member order. Gather intentionally uses the scaled rectangle's width for both cell
area dimensions. Commands run before the second pass updates position occupancy.

AIFollowPathState retains its retry counter across commands, waypoint skipping and
path-extra-distance behavior. AIMoveAndTightenState queues requestApproachPath and
findClosestPath with multiplier 0.2, reserving the returned endpoint. Ground closest
search covers blocked=false/moveAllies=false; computePath also falls back to it (cost
factor 0) when findPath fails with no path, moving the requested destination to the
closest reachable cell. Collisions and stuck recovery remain outside this subset.

The original findGroundPath reads an uninitialized neighbor cost when the goal is
the first viable neighbor; otherwise it reuses the preceding neighbor's cost. The
Rust port and instrumented oracle reject/count the undefined read and preserve the
defined reuse. tightenPath's separate uninitialized position read remains a counted
boundary. Agreement covers the defined/instrumented source subset, not executable
compatibility.

Evidence: 84 extracted whole-method C++ column cases compare command order, packed
columns and every waypoint bit (flat synthetic terrain, no-op goal adjustment).
The route oracle additionally covers ground/closest searches and closest searches
with occupied goals/structures. Synthetic world scenarios march three infantry
through a cliff gap and gather into distinct occupied cells, with clone checksums
every tick. Stock-data integration covers the three-Ranger demo, CLI/viewer shared
state and presentation preparation, and saved group-input replay. No stock
executable has been used as an oracle.

## USA dozer orders

```bash
cargo run --release -p rsage-viewer -- scenarios/dozer-move-map.json --paused
```

Dozer 143 backs west at 1 s, drives east around map structures at 5 s, stops at
12 s and resumes at 15 s. G shows structure footprints. The original single-vehicle
individual fallback applies below MinVehiclesForGroup (stock 4); multiple vehicles
and mixed groups remain explicit boundaries. FOUR_WHEELS uses live pathfinder
projection checks and PhysicsBehavior ([LOCOMOTOR](LOCOMOTOR.md#usa-dozer-wheels)).
DozerAIUpdate calls base AI first and remains scheduled every frame. Its idle timer
resets on commands/nonidle base states; bored repair/mine searches after BoredTime
are explicit boundaries. Construction, economy, repair and mine tasks remain open.

Stock-data tests assert reverse, obstacle detour, stop holding, arrival, original
limits and per-frame subclass wake timing. Headless viewer preparation compares
positions, yaw and checksums with a separately stepped world at every tick, including
restart. The static stock model needs no idle/movement clip; suspension and track
animation remain unported ([MODELS](MODELS.md#static-dozer)).
