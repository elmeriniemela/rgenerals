# Status: capabilities and coverage

Milestones 1, 2, 4, 5, 6, 7a, 8 and 9 of [PLAN](PLAN.md#milestones) are done (4 to 6
for USA; 7a's backlogs and stock AI landmarks, 8's campaigns and Generals' Challenge
opponents in [SCRIPTS](SCRIPTS.md#players-and-teams), 9's saves, replays, LAN games
([NETWORK](NETWORK.md)) and AI suites ([SCRIPTS](SCRIPTS.md#ai-suites))); 3 is folded
into 7c. 7c is active: its [inventory](VIEWER.md#presentation-gaps) starts with
AnimatedParticleSysBoneClientUpdate (32 templates), W3D emitter chunks (3 models),
BeaconClientUpdate, DRAWABLE particles and an image vertical slider.
Next: [NEXT](NEXT.md); checks: [WORKFLOW](WORKFLOW.md).

Evidence: **S** synthetic, **D** source-derived (ported by reading the original source), **L** local game data; none is stock-executable (D32).

Status is **Subset** (part of the original ported; the doc lists the boundaries) unless noted.

| Capabilities | Status | Evidence | Doc |
|---|---|---|---|
| CLI inspection and JSON reports | Done | S, L | [CLI](CLI.md) |
| Profiles, SHA-256 change detection, BIG indexing, VFS precedence (done); INI lines/tokens, RNG streams, CRC/XferCRC, selected x87 conversions; all stock INI definitions via generated original tables | Subset | S, D, L | [DEFINITIONS](DEFINITIONS.md) |
| Object factory for all 2,115 templates (unported modules are reporting stubs); frame loop, GameMessages, selections, outer AI; sleepy-update heap; infantry, vehicle and structure deaths, OCLs and debris; skirmish start from PlayerTemplates | Subset | S, D, L | [OBJECTS](OBJECTS.md) |
| Positions, partition cells and range queries; fog of war and shroud | Subset | D, L | [PARTITION](PARTITION.md) |
| Weapons, armor, damage, range predicates; attack states, turning to aim, idle acquisition, stealth; `findClosestEnemy` and attack priorities; attack-move, guard, trigger-area guards; ground-position attacks and force fire | Subset | S, D, L | [ATTACK](ATTACK.md) |
| Logical ground terrain and LOS; map objects, sides, waypoints, triggers (reader); stock map terrain, water, rivers, skyboxes, trees and scenery; road and landmark bridges with pathfinding layers | Subset | S, D, L | [TERRAIN](TERRAIN.md) |
| Ground classification and original route search | Subset | D, L | [PATHFINDING](PATHFINDING.md) |
| PhysicsBehavior translation, tumbling, bounce; legs, wheels, treads, hover, wings and thrust locomotors | Subset | D | [LOCOMOTOR](LOCOMOTOR.md) |
| Infantry/vehicle move and group orders | Subset | S, D | [MOVEMENT](MOVEMENT.md) |
| Dozer construction, cancel/resume, selling, repair | Subset | S, L | [CONSTRUCTION](CONSTRUCTION.md) |
| Supply gathering (Chinook, China truck, GLA Worker); oil derrick capture and income; unit production, exits, doors, rally points | Subset | S, L | [PRODUCTION](PRODUCTION.md) |
| Crusader shells, contact and splash; Tomahawk and Missile Defender missiles; Patriot base defense, power brown-out | Subset | D | [PROJECTILE](PROJECTILE.md) |
| Transports, garrisons, Ambulance healing | Subset | D | [TRANSPORT](TRANSPORT.md) |
| Helicopters; runway jets (parking, takeoff, sortie, landing, reload, rehoming); OCL special powers and payload delivery; Spectre Gunship | Subset | D, L | [AIRCRAFT](AIRCRAFT.md) |
| Player upgrades and veterancy; Generals' promotions and sciences | Subset | D, L | [UPGRADES](UPGRADES.md) |
| Skirmish scripts, the stock USA AI's whole Tournament Desert game; victory conditions; batch AI suites | Subset | D, L | [SCRIPTS](SCRIPTS.md) |
| Live viewer: playable skirmish input, minimap, fog, audio, music | Preview | S, L | [VIEWER](VIEWER.md) |
| Command bar; game shell (main menu, skirmish lobby, map select, score screen, honors); campaign and Challenge starts | Subset | D, L | [VIEWER](VIEWER.md#game-shell) |
| rsage saves and replays (done) | Done | D, S, L | [VIEWER](VIEWER.md#saves) |
| Lockstep network core between rsage peers (UDP); LAN lobby, direct connect, game options, lockstep games, chat and disconnect screen in the viewer | Subset | S, D, L | [NETWORK](NETWORK.md) |
| W3D models, Ranger materials and animation | Preview | D, L | [MODELS](MODELS.md) |
| Full rendering, combat/death animation selection | Subset | D, L | [MODELS](MODELS.md) |
| Other factions' full rosters and stock AI landmarks | Subset | D, L | [SCRIPTS](SCRIPTS.md#reached-boundaries-of-the-stock-usa-ai) |
