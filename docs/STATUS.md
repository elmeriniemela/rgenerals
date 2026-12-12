# Status: capabilities and coverage

Milestones 1, 2, 4, 5 and 6 of [PLAN](PLAN.md#milestones) are done (4 to 6 for USA);
3 is folded into 7c. 7a's backlogs are empty; its AI landmarks, milestone 8 and
milestone 9's lockstep network core (active) remain, in the D22 order.
Next: [NEXT](NEXT.md); checks: [WORKFLOW](WORKFLOW.md).

Evidence: **S** synthetic, **D** source-derived (ported by reading the original source), **L** local game data; none is stock-executable (D32).

| Capability | Status | Evidence | Doc |
|---|---|---|---|
| CLI inspection and JSON reports | Done | S, L | [CLI](CLI.md) |
| Profiles, SHA-256 change detection, BIG indexing, VFS precedence | Done | S, L | [DEFINITIONS](DEFINITIONS.md#compatibility-foundation-evidence) |
| INI lines/tokens, RNG streams, CRC/XferCRC, selected x87 conversions | Subset | D | [DEFINITIONS](DEFINITIONS.md#compatibility-foundation-evidence) |
| All stock INI definitions via generated original tables | Subset | D, L | [DEFINITIONS](DEFINITIONS.md) |
| Object factory for all 2,115 templates; ported modules, others stubs that report when reached | Subset | S, L | [OBJECTS](OBJECTS.md#object-factory) |
| Frame loop, GameMessages, selections, outer AI subset | Subset | D, S | [OBJECTS](OBJECTS.md) |
| Sleepy-update heap | Subset | D | [OBJECTS](OBJECTS.md#sleepy-update-scheduler) |
| Positions and partition cells, range queries | Subset | D, L | [PARTITION](PARTITION.md) |
| Weapons, armor, damage types, range predicates | Subset | D, L | [ATTACK](ATTACK.md#weapons-armor-and-damage) |
| Attack states, turning to aim, idle acquisition, [stealth](ATTACK.md#stealth) | Subset | D, S | [ATTACK](ATTACK.md) |
| Target acquisition (`findClosestEnemy`, attack priorities) | Subset | D | [ATTACK](ATTACK.md#targeting) |
| Attack-move and guard orders, trigger-area guards | Subset | D | [ATTACK](ATTACK.md#attack-move) |
| Ground-position attacks and player force fire | Subset | D, L | [ATTACK](ATTACK.md#ground-position-attacks) |
| Logical ground terrain, LOS | Subset | D, L | [TERRAIN](TERRAIN.md#logical-ground-terrain-provider) |
| Ground classification and original route search | Subset | D, L | [PATHFINDING](PATHFINDING.md) |
| PhysicsBehavior translation, tumbling, bounce | Subset | D | [LOCOMOTOR](LOCOMOTOR.md#ground-force-and-translation-physics) |
| Legs, wheels, treads, hover, wings and thrust locomotors | Subset | D | [LOCOMOTOR](LOCOMOTOR.md) |
| Infantry/vehicle move and group orders | Subset | D, S | [MOVEMENT](MOVEMENT.md) |
| Dozer construction, cancel/resume, selling, repair | Subset | S, L | [CONSTRUCTION](CONSTRUCTION.md) |
| Supply gathering (Chinook, China truck, GLA Worker) | Subset | S, L | [PRODUCTION](PRODUCTION.md#usa-supply-gathering) |
| Oil derrick capture bonuses and periodic income | Subset | L | [PRODUCTION](PRODUCTION.md#oil-derrick-income) |
| Unit production, exits, doors, rally points | Subset | S, L | [PRODUCTION](PRODUCTION.md) |
| Infantry death lifecycle | Subset | D | [OBJECTS](OBJECTS.md#infantry-death-lifecycle) |
| Vehicle/structure death effects and debris | Subset | D | [OBJECTS](OBJECTS.md#death-effects-and-objectcreationlists) |
| Crusader shells, contact and splash | Subset | D | [PROJECTILE](PROJECTILE.md) |
| Tomahawk and Missile Defender missiles | Subset | D | [PROJECTILE](PROJECTILE.md#guided-missiles-tomahawk) |
| Patriot base defense, power brown-out | Subset | D | [PROJECTILE](PROJECTILE.md#base-defenses-patriot-battery) |
| Transports, garrisons, Ambulance healing | Subset | D | [TRANSPORT](TRANSPORT.md) |
| Helicopters (Comanche) | Subset | D | [AIRCRAFT](AIRCRAFT.md) |
| Runway jets: parking, takeoff, sortie, landing, reload, rehoming | Subset | D | [AIRCRAFT](AIRCRAFT.md#runway-jets-parking) |
| Player upgrades and veterancy | Subset | D | [UPGRADES](UPGRADES.md) |
| Skirmish start from PlayerTemplates | Subset | L | [OBJECTS](OBJECTS.md#skirmish-start) |
| Map objects, sides, waypoints, triggers | Reader | S, L | [TERRAIN](TERRAIN.md#map-world-chunks) |
| Skirmish scripts; the stock USA AI's whole Tournament Desert game | Subset | D, L | [SCRIPTS](SCRIPTS.md) |
| Skirmish victory conditions | Subset | D | [SCRIPTS](SCRIPTS.md#victory-conditions) |
| Fog of war and shroud | Subset | D, L | [PARTITION](PARTITION.md#shroud-and-fog) |
| Command bar | Subset | D, L | [VIEWER](VIEWER.md#playing) |
| Generals' promotions and sciences | Subset | D, L | [UPGRADES](UPGRADES.md#generals-promotions) |
| Special powers: OCL powers and payload delivery | Subset | D, L | [AIRCRAFT](AIRCRAFT.md#payload-delivery) |
| Spectre Gunship: deployment, orbit, cannons and retargeting | Subset | D, L | [AIRCRAFT](AIRCRAFT.md#spectre-gunship) |
| Live viewer: playable skirmish input, minimap, fog, audio and music | Preview | S, L | [VIEWER](VIEWER.md) |
| Game shell: main menu, skirmish lobby, map select, score screen and honors | Subset | D, L | [VIEWER](VIEWER.md#game-shell) |
| Stock map terrain, standing water, rivers, skyboxes, trees and map scenery | Subset | D, S, L | [TERRAIN](TERRAIN.md) |
| Road and landmark bridges: meshes and pathfinding layers | Subset | D, S, L | [TERRAIN](TERRAIN.md#bridges) |
| W3D models, Ranger materials and animation | Preview | D, L | [MODELS](MODELS.md) |
| Full rendering, combat/death animation selection | Subset | D, L | [MODELS](MODELS.md) |
| Other factions' full rosters and AI | Subset | D, L | [PLAN](PLAN.md) |
| Campaign missions from the shell; Generals Challenge | Campaign and Challenge start subsets | D, L | [VIEWER](VIEWER.md#game-shell) |
| rsage saves and replays; LAN/direct IP | Saves and replays done; LAN/direct IP not started | D, S, L | [VIEWER](VIEWER.md#saves) |
