# Current state highlevel overview

Target: Zero Hour 1.04 gameplay that plays the same to a human player (D32),
Rust/Linux first. Milestone 1's foundation and milestone 2's scoped combat
are available; full two-unit gameplay is still incomplete.

| Available capability | Canonical scope and evidence |
|---|---|
| Verified VFS/BIG/INI, RNG/numeric/CRC primitives | [FOUNDATION](FOUNDATION.md) |
| Weapons, attack states and the update scheduler | [COMBAT](COMBAT.md), [ATTACK](ATTACK.md), [SCHEDULER](SCHEDULER.md) |
| All stock INI definitions via generated original tables | [DEFINITIONS](DEFINITIONS.md) |
| Ranger normal-death timing, sinking and corpse removal | [OBJECTS](OBJECTS.md#infantry-death-lifecycle) |
| Object factory for every stock template; module world with condition inputs | [OBJECTS](OBJECTS.md) |
| GameMessages, selections and idle/move/attack/dead AI subset | [OBJECTS](OBJECTS.md), [ATTACK](ATTACK.md) |
| Authoritative positions, partition coverage and original 2D Ranger range queries | [PARTITION](PARTITION.md), [GEOMETRY](GEOMETRY.md) |
| Ground force/friction/translation physics and visible force demo | [PHYSICS](PHYSICS.md) |
| Infantry/wheel turning, reverse, acceleration/braking and airborne Chinook hover controllers | [LOCOMOTOR](LOCOMOTOR.md) |
| Static ground classification, original route search, occupancy and structure obstacles | [PATHFINDING](PATHFINDING.md) |
| Infantry/dozer move orders and attack approach along original routes | [MOVEMENT](MOVEMENT.md), [ATTACK](ATTACK.md) |
| USA dozer → power plant placement, construction, money and power | [CONSTRUCTION](CONSTRUCTION.md) |
| Skirmish start: PlayerTemplate building, units and lobby money at start waypoints | [OBJECTS](OBJECTS.md#skirmish-start) |
| Skirmish AI: stock scripts (engine subset) build the USA base, train supply gatherers, reserve dozers and authored teams that guard perimeter polygons and launch attack sequences; scripted base defenses and upgrade research; attack priority sets, base expansion and garrisons | [SCRIPTS](SCRIPTS.md#skirmish-ai-base-building) |
| Chinook supply gathering: docks, `AI_DOCK`, truck autopilot, deposits | [SUPPLY](SUPPLY.md) |
| Unit production: supply center, barracks and war factory queues, exits, doors, rally points | [PRODUCTION](PRODUCTION.md) |
| Crusader tank gun: turret, Bezier shell flight, shell/object contact, splash damage | [PROJECTILE](PROJECTILE.md) |
| Tomahawk and Missile Defender missiles: turret pitch, pre-attack, MissileAIUpdate, THRUST | [MISSILE](MISSILE.md) |
| Patriot base defense: weapon-set choice, target pitch, power brown-out disabling | [BASE_DEFENSE](BASE_DEFENSE.md) |
| Ambulance healing: AutoHealBehavior pulses, sole-healer rule | [HEALING](HEALING.md) |
| Transports: enter, ride and regenerate, evacuate through exit paths | [TRANSPORT](TRANSPORT.md) |
| Garrisons: occupy buildings, take ownership, fire from garrison points | [GARRISON](GARRISON.md) |
| Helicopters: Airfield helipad production, flight, air attacks with per-slot weapons, shot down in a death spiral (Comanche) | [AIRCRAFT](AIRCRAFT.md) |
| Runway jets: parking spaces, hangar exit, taxi, takeoff and WINGS flight (Raptor) | [AIRCRAFT](AIRCRAFT.md#runway-jets-parking) |
| Target acquisition: `findClosestEnemy`, anti masks, structure filter | [TARGETING](TARGETING.md) |
| Turning to aim: body angle goals before firing | [ATTACK](ATTACK.md#turning-to-aim) |
| Vehicle death effects: slow-death phases, object creation lists, tumbling debris physics | [OCL](OCL.md) |
| Attack-move orders: nested attack-move machine, mood scans, Ctrl-click in the sandbox | [ATTACK_MOVE](ATTACK_MOVE.md) |
| Guard orders: guard machine, inner/outer scans, retaliation, Alt-click in the sandbox; script trigger-area guards | [GUARD](GUARD.md) |
| Skirmish victory: building-based defeat, killPlayer, winner report | [VICTORY](VICTORY.md) |
| Selling structures: sale countdown, refund, removal, Delete key in the sandbox | [SELL](SELL.md) |
| Dozer repair: ordered and bored repair, sole-healer rule, right click in the sandbox | [REPAIR](REPAIR.md) |
| Player upgrades: research queue, completion, MaxHealth/ExperienceScalar modules | [UPGRADES](UPGRADES.md) |
| Veterancy: kill experience, levels, health and weapon bonuses | [VETERANCY](VETERANCY.md) |
| Scripted (non-stock) opponent controller and structure targets | [CONTROLLER](CONTROLLER.md) |
| Stock skirmish scripts decoded, with generated condition/action templates | [SCRIPTS](SCRIPTS.md) |
| Live shared-core scenarios; Ranger combat view; sandbox click commands | [VIEWER](VIEWER.md) |
| Logical ground height/normal/cliff/extent and terrain LOS provider | [GAMEPLAY_TERRAIN](GAMEPLAY_TERRAIN.md) |
| Stock map heights, base tiles, primary blends and camera | [TERRAIN](TERRAIN.md) |
| Stock Ranger animated previews and static USA dozer/power plant with alpha materials | [MODELS](MODELS.md) |

Remaining gameplay dependencies: collision response, grid water,
full targeting/outer AI, module lifecycle/sleep calculation and
broader death/experience callbacks. Full draw-state selection, broader materials,
full death animation selection and map semantics remain open. See [PARITY](PARITY.md) for coverage.

Priority (D22, D32): gameplay breadth before presentation. Terrain/model polish is
parked; definitions, object creation and the command path are available.
Step 5 closed: stock map objects spawn and their structures block routes. Milestone
4's sandbox has click commands with replayable sessions; idle infantry acquire enemies and return fire; infantry group moves are ported. Ranger normal-death removal is ported. USA dozer move/stop is ported. First USA power-plant construction is ported. Resume/cancel/refund and replacement are ported. Chinook flight (hover locomotor, air paths), supply gathering and unit production (supply center, barracks, war factory) are ported. USA base expansion by dozer (barracks, supply center, war factory) is ported. A scripted opponent skirmish is ported. Stock Humvee turret gun attacks and the Crusader's projectile gun are ported. Shell contact with victims and structures is ported. Kill experience and veteran levels are ported. Idle units acquire any attackable enemy (tanks, structures when allowed). Vehicle wrecks blow apart into hulks and debris. Stock AI teams guard their perimeter polygons and launch their first attack wave; the AI fortifies its base and researches upgrades. Attack-move, guard, skirmish victory conditions, selling, dozer repair, player upgrades, Tomahawk missiles, the Patriot battery, Ambulance healing, transports, garrisons and Comanche production, flight, air attacks and helicopter deaths are ported. Next: see NEXT.

Next: [bounded task](NEXT.md). User review: [UAT](UAT.md).
Start with `python3 tools/context.py`; [PARITY](PARITY.md) owns coverage and
[WORKFLOW](WORKFLOW.md) owns build, verification and demo commands.
