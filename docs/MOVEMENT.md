# Ground move orders

Selected Rangers and a single USA dozer given ordinary move GameMessages follow the original
route through the original AI path: group dispatch, destination adjustment and goal
occupancy, the pathfind queue, `findPath`, path following and arrival back to
AI_IDLE. Evidence is source-derived/synthetic plus local stock-data integration; no
stock executable comparison has run.

## Stock routes

On Tournament Desert, Rangers ordered from (1010, 649) to (1899, 1597) settle onto
their pathfind cells, walk north-east, turn at the cliff band near (1216, 1134) and stop
near the adjusted goal (`movement::ranger_group_move`). With the game client's G overlay a
route can be compared with the cliff/water classification. A Ranger plays its run clip while moving, at a
rate matched to its speed ([MODELS](MODELS.md#run-animation)).

## Ported path

Every terrain scenario moves ([OBJECTS](OBJECTS.md#one-world)). The host builds the
ground grid on the world's terrain and a per-template spec from SET_NORMAL ground
locomotors (`CloseEnoughDist`, `Surfaces`, `GroupMovementPriority`, bounding circle
radius). CrusherLevel > 0 supplies the original pathfinder crusher flag; crushing
collisions are described [below](#collisions). CloseEnoughDist3D uses the direct
3D center distance to the last path node. Locomotors are created after objects in
object-ID order (three constructor draws each), and
each mover's position is registered in the pathfinder.

- `AIGroup::groupMoveToPosition` for player infantry: goal removal, group search,
  columns or nearest-first individual destinations, click-to-gather, waypoint/goal
  clipping, destination adjustment and occupancy. Group search also runs for one
  member when its thresholds permit; column placement needs MinInfantryForGroup.
  Held riders are excluded from the centroid, group path and move orders, including
  the Avenger's attached laser turret (`combat::avenger_turret_shoots_down_aircraft`).
  A held Chinook in a combat drop still receives orders for its deferred-command path.
  A selected structure without an AI stays in the group (`AIGroup::add`) but neither
  counts nor moves; a motionless member with an AI counts in the center and bounds
  only (`movement::a_selected_structure_does_not_stop_a_group_move`).
- AIMoveToState/AIInternalMoveToState: adjustment/snap and `updateGoal` on enter,
  `requestPath`, waiting, goal update on path arrival, MIN_REPATH_TIME/`isSamePosition`
  repaths, close-enough arrival with the four-cell guard, `friend_endingMove`.
- AIUpdateInterface: the pathfind queue after module updates (5,000-cell budget),
  `doPathfind`/`computePath`, wake rules, the movement-complete goal snap,
  `doLocomotor` POSITION_ON_PATH via `computePointOnPath` with bump-speed rules, and
  `getLocomotorDistanceToGoal`, which uses the direct (aircraft) distance while a
  multi-point path's extra distance exceeds PATHFIND_CLOSE_ENOUGH; AIFollowPathState
  never clears that distance on its last leg, so an exit path's rally leg is judged
  the same way (evidence `movement::humvee_turns_at_the_war_factory_exit_point`).
  `setFinalPosition` never enables its slide in 1.04.
- `privateMoveToPosition` from AI while non-idle runs AI_MOVE_TO as a temporary
  state for up to 20 seconds, preserving the underlying state; player/script moves
  use the ordinary state change. This serves the [drone](UPGRADES.md#drones) controller.
- AIIdleState::doInitIdleState moves ground units onto their goal cell on frames 0–1.
- Every position change updates pathfinder position occupancy; destruction removes it.

## Around map structures

Tournament Desert with its ObjectsList: Ranger 1 (ID 143) starts at (1220, 1215) west
of two civilian buildings and is ordered at 1 s to (1500, 1250), straight through
them. The goal adjusts to (1480.5, 1280.5); the route detours north around both
buildings, turns down to the goal and arrives (`movement::ranger_move_map`). The path cells avoid every footprint;
the infantry locomotor cuts one corner cell for three ticks between path nodes
(a unit that touches a structure only ignores it: the structure has no AI).

## Attack approach

Attack orders approach out-of-range targets through the same services; see
[ATTACK](ATTACK.md#approach-and-chase-for-ground-movers). In
`combat::ranger_move_attack`, Ranger 1 walks north-east (1 s), stops at 10 s, is ordered at 11 s to attack Ranger 2
out of range, walks to a firing spot near (1240, 950) and fires from about 18 s.
Ranger 2 automatically returns fire without moving and dies at about 29.5 s;
Ranger 1 ends with 25 health.

## Boundaries

An AI with an empty locomotor set (`Locomotor = SET_NORMAL None`, as on bombs) fails a
move, attack-move or waypoint order, because `computePath` finds no path. Only a world
without movement services records the "locomotor/pathfinder not ported" boundary.

A waypoint path whose goal lies off the map (outside the maximum pathfind extent)
lets the locomotor leave the map and appends the goal to the path once it comes
back (`AIFollowWaypointPathState::computeGoal`, `Path::appendNode`).

Recorded as diagnostics and never approximated: source undefined reads described below, damaged locomotor speeds and climbing
model conditions.

## Moving allies out of the way

A new path (computePath) or a blocked attack path runs `moveAllies` unless the mover is
NO_COLLIDE: dozers and harvesters always, others only when the path is blocked by an
ally. Each ally whose position cell lies under the mover's footprint on a path node
(the first node excepted; infantry ignores infantry and pushes vehicles only off a
blocked path) that is not moving, attacking, busy or using an ability gets
`aiMoveAwayFromUnit`. It takes `getMoveAwayFromPath`, an A* from the unit's own layer
(a bridge deck included, changing layers at bridge ends) to the nearest cell whose
box clears both this unit's path and the previous one's (it always moves at least a
cell; if no path is found it retries pathing through units, which stays set), and
runs it as the temporary AI_MOVE_OUT_OF_THE_WAY for up to ten seconds. The main
state machine keeps its state (an idle unit still reports AI_IDLE) and resumes after
it. The moved unit then tells its own allies to move, two levels deep. A unit already
moving out of the way of the same unit ignores the request. The original calls run
inside the mover's path computation; here they run once its callback chain ends, in
the same frame. An installed test drives a dozer through a wall of Humvees.

## Collisions

`processContactList` runs every touching pair (the partition's `collidesWith`) that is
not NO_COLLIDE or OBJECT_STATUS_NO_COLLISIONS (spent projectiles, rubble structures,
unopened or empty parachutes and their riders): each object's collide modules run in
behavior order (PhysicsBehavior, SquishCollide, ToppleUpdate, transport entry, the
`CrateCollide` family), the second only if neither object was destroyed, then mobile
survivors recheck next frame. A crate (or a Pilot, Hijacker, Terrorist or Saboteur, whose
collide modules are crates) therefore executes only on a real 3D geometry contact
inside the map, and a pilot entering his own transport touches it first: his
`VeterancyCrateCollide` promotes it and he is destroyed before `OpenContain::onCollide`
could take him aboard (`combat::pilot_promotes_a_humvee_instead_of_riding_it`).

`PhysicsBehavior::onCollide` hands projectiles to their projectile code and otherwise
ignores containers and riders, two parachuting objects, ignored obstacles and objects
with neither physics nor IMMOBILE. A crusher passing the front, back or center crush
point of a crushable object (CrusherLevel above its CrushableLevel) crushes it with
HUGE damage; a crushable object is never pushed by its crusher. An object with an AI
asks `processCollision` (skipped when dead or parachuting against an immobile object);
it applies the push only to a dead infantryman lying under a squisher. Otherwise the
overlap (at most 5) pushes the object away from the other's center, or an immobile
object stops it with `StructureStiffness` times its momentum; a non-AI object above
`DefaultStructureRubbleHeight` falling onto a lower structure is destroyed (a vehicle
fires `VehicleCrashesIntoBuildingWeapon` first). Debris pushes itself apart this way.

`processCollision` acts only between two AIs doing ground movement and not while
ignoring collisions (two seconds after a stuck repath or a repeated move-away request,
one second after leaving a transport or garrison) or pathing through units. A moving
unit is blocked by a unit ahead within 45 degrees of its heading (34 against a
stationary one) unless it is close to its goal, can crush or squish the other, is
reversing, or both are infantry (`INFANTRY_MOVES_THROUGH_INFANTRY` is defined). Blocked, it slows to the
other's speed away from it; a vehicle asks blocking infantry to move away; otherwise it
is blocked and stuck against a stationary blocker, and of two units blocking each other
the one with lower path priority (infantry before vehicles, the one behind, then the
higher ID) moves away. Two idle units within half a cell are each ordered to the
closest free spot. A blocked-and-stuck unit's repath (`computePath`) first patches its
old path: `Pathfinder::patchPath` searches up to 2000 cells around the unit for a cell
of the old path, considering other units only within two cells, and splices the rest
of the old path on. Failing that, it asks `findClosestPath` with blocked line tests, and
when that fails it drops the path and retries in 30 frames. A plain move starts by
clearing the stuck flag (`friend_startingMove`), so only attack approaches, tightening
and queued paths patch. A unit in AI_BUSY (packing or unpacking a special ability) is
not asked to move aside, does not spread out when idle, and counts as an object in the
way of a construction site. Infantry in AI_PANIC bounce off the units blocking them
instead of waiting. Evidence: `movement::stacked_units_spread_out` (idle case), the synthetic
`stuck_mover_patches_around_a_parked_ally_onto_its_old_path`.

## Evidence

Search, occupancy, adjustment and point-on-path methods follow the source
([PATHFINDING](PATHFINDING.md#route-search)). Synthetic sim tests order a unit
across a cliff wall (it routes through the gap, arrives within one unit of its goal
and leaves fixed goal/position occupancy) and into an unreachable zone (boundary,
back to idle), with clone lockstep checksums every tick. The gameplay tests
assert the stock route and arrival.

## Infantry group orders

Three Rangers gather at 1 s, then march from 10 s around the Tournament Desert cliff
band in columns and finish near (1900, 1600) at about 68 s. Left-click selects one;
Shift-left-click adds another; right-click ground orders the selection. A click
inside the scaled group rectangle gathers the members. X stops; the game client
keeps a replayable session.

AIData supplies MinInfantryForGroup, MinDistanceForGroup and DistanceRequiresGroup;
GameData supplies GroupMoveClickToGatherAreaFactor (0.5: only a click in the middle half of the members' box gathers them, `movement::group_gathers_only_on_a_click_near_its_middle`). The ground search uses diameter six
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
closest reachable cell. computeAttackPath uses it (multiplier 0.2, toward the
adjusted current position) when the attack path ends out of range within three cells
of the unit, to unstack it; the stock USA skirmish reaches this once in 54,000 frames
and no focused test isolates it. Collisions are under [Collisions](#collisions).

Waypoint mode (Alt held, MSG_ADD_WAYPOINT) runs groupMoveToPosition with addWaypoint:
no formation, column paths or gather, then each member's individual destination goes to
privateFollowPathAppend. A unit already following a path while effectively moving
(moving or waiting for a path) appends the point unless it repeats the last one;
another moving unit follows its current goal and then the point; an idle one follows a
one-point path. The goal clamp margin is four cells plus a helicopter's major radius or
ten cells for fixed-wing aircraft, and an airborne jet never gathers. Parked jets and
packing Hackers hold the order like a move. `movement::ranger_follows_queued_waypoints`
walks a Ranger around three queued corners.

Scatter (X, MSG_DO_SCATTER, `AIGroup::groupScatter`) skips held, IMMOBILE and AI-less
members, drops their pathfinder goals and, farthest from the group center first, moves
each four bounding circle radii straight away from the center. The center is the mean
of the non-held members with an AI, and it shifts 0.01 left before each member, so a
unit standing on it still has a direction. Destinations then adjust like any move.
`movement::rangers_scatter_from_their_center` checks this.

Formations (Ctrl+F, MSG_CREATE_FORMATION, `groupCreateFormation`) give every member with
an AI a new formation ID and its offset from the group center. The press breaks the
formation instead when the first counted member already has an ID and at least two
count, or when a lone member has one. groupMoveToPosition treats the group as a
formation when its first member has an ID, at least two members count and no member is
a helicopter or airborne jet. A formation skips columns and gather and runs
`friend_moveFormationToPos`, which computes the group's ground path. Each non-held
member follows that path's optimized nodes, shifted by its offset, from the first node
more than six cells from the start to the last node more than six cells from the end,
then walks to its offset spot at the path's end. Without such a stretch it moves
straight to that spot, and with no ground path it moves to the goal plus its offset. A
unit moved on its own leaves its formation. `movement::rangers_move_in_formation` keeps
three Rangers' shape on an open-ground move, then breaks the formation so the next move
marches in columns.

The original findGroundPath reuses the preceding neighbor's cost for the goal
neighbor; when the goal is the first viable neighbor, the never-set variable holds the
last cost computed for the previous parent cell (as compiled), which the port carries
across parents (0 before any).

Evidence: the infantry columns follow AIGroup's whole methods. Synthetic world scenarios march three infantry
through a cliff gap and gather into distinct occupied cells, with clone checksums
every tick. No stock
executable has been used as an oracle.

## Burning infantry wander

`WanderAIUpdate` runs before the base AI each frame. When idle it chooses a nearby
destination by adding independent random offsets from 5 to 50 to both horizontal
coordinates, then issues an internal move order. The positive offsets preserve the
original directional bias. Source-derived and local integration evidence:
`movement::flaming_infantry_wanders` checks that stock `FlamingInfantry` starts and
continues moving before its timed death.

## Civilian repulsors

AIData.ini enables repulsors, so every `CAN_BE_REPULSED` civilian gets an
`ObjectRepulsorHelper`. When damage hits one, it turns REPULSOR for two seconds,
and the helper clears the flag. Each idle check (and every 10-17 frames while it
wanders in place), `AI::findClosestRepulsor` searches the civilian's vision range. A
REPULSOR object counts, and so does a living enemy that can attack (a structure
only if it can attack, never INERT). Stealthed undetected objects do not count.
On finding one, the civilian enters AI_MOVE_AWAY_FROM_REPULSORS:
- It takes SET_PANIC and requests `Pathfinder::findSafePath` away from this
  repulsor and the previous one.
- The safe path ends at the nearest reachable cell farther than vision range plus
  RepulsedDistance. Past 2000 searched cells it takes the farthest cell yet, and
  with the space exhausted it takes the last one.
- It never repaths. Then AI_WANDER_IN_PLACE takes SET_WANDER and walks to random
  cell offsets within the locomotor's WanderAboutPointRadius of where it stopped.
  It keeps doing so until a repulsor shows up again. The panic and wander sets
  stay chosen afterwards, as in the original.

TEAM_WANDER's AI_WANDER (AIWanderState) walks a waypoint path as an individual at
full speed. At each waypoint it takes a random link and redraws a random offset of
up to WanderWidthFactor cells. Like AI_WANDER_IN_PLACE, it fails over to
AI_MOVE_AWAY_FROM_REPULSORS when a repulsor comes in range. TEAM_PANIC's AI_PANIC
(AIPanicState) follows the path the same way under SET_PANIC, but keeps its offset
when the locomotor does not wander and moves on only after a successful move.
AI_PANIC and AI_MOVE_AWAY_FROM_REPULSORS set the PANICKING model condition while
they run. NAMED_SET_REPULSOR and TEAM_SET_REPULSOR set the flag from scripts. Source-derived and local integration evidence:
`movement::civilians_run_from_repulsors` on El Scorcho.

## USA dozer orders

Dozer 143 backs west at 1 s, drives east around map structures at 5 s, stops at
12 s and resumes at 15 s (`movement::dozer_move_map`). G shows structure footprints. Vehicle groups below
MinVehiclesForGroup (stock 4) move individually; larger ones form the columns above.
FOUR_WHEELS uses live pathfinder
projection checks and PhysicsBehavior ([LOCOMOTOR](LOCOMOTOR.md#usa-dozer-wheels)).
DozerAIUpdate calls base AI first and remains scheduled every frame. Its idle timer
resets on commands/nonidle base states; the bored repair and mine searches and the
dozer's tasks are in [CONSTRUCTION](CONSTRUCTION.md).

The static stock model needs no idle/movement clip; its tires, suspension and chassis
motion are client presentation ([MODELS](MODELS.md#static-dozer)).
