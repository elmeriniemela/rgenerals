# Source index

Original files live under `assets/CnC_Generals_Zero_Hour/GeneralsMD/Code` (a pinned
submodule; [README](README.md) shows how to fetch it). Find a file with
`rg --no-ignore --files assets/CnC_Generals_Zero_Hour | rg <File>`, then read only the
symbols the owning doc names. Rust paths are relative to `crates/rgenerals-`.

| Subsystem | Original files | Rust | Doc |
|---|---|---|---|
| BIG archives, VFS | Win32BIGFileSystem, FileSystem, ArchiveFileSystem, ArchiveFile | assets/big, vfs, install | [DEFINITIONS](DEFINITIONS.md) |
| INI lines and scalars | INI | assets/ini | [DEFINITIONS](DEFINITIONS.md) |
| RNG, CRC, numbers | RandomValue, crc, XferCRC, CRC.h, wwmath.h, GameLogic (`setFPMode`) | compat/random, checksum, numeric | [DEFINITIONS](DEFINITIONS.md) |
| Stock definitions | INI, GameEngine, ThingFactory, ThingTemplate, ModuleFactory, BitFlagsIO.h | assets/data/*, scenario/definitions, templates | [DEFINITIONS](DEFINITIONS.md) |
| Object factory, modules | ThingFactory, Object, ThingTemplate, WeaponSet, UpdateModule.h | scenario/factory, sim/objects | [OBJECTS](OBJECTS.md) |
| Frame loop, messages, AI groups | GameLogicDispatch, AIGroup, AIUpdate, AIStates | sim/objects, objects/group, ai | [OBJECTS](OBJECTS.md) |
| Sleepy-update heap | GameLogic (sleepy update), UpdateModule, AIUpdate | sim/scheduler | [OBJECTS](OBJECTS.md#sleepy-update-scheduler) |
| State machines, attack states | StateMachine, AIStates, AIStateMachine.h | sim/state_machine, attack | [ATTACK](ATTACK.md) |
| Weapons, armor, damage | Weapon, Armor, ActiveBody, Damage, Damage.h | sim/armor, damage_types, weapon_set | [ATTACK](ATTACK.md#weapons-armor-and-damage) |
| Range geometry | PartitionManager (distance), Weapon (range), Geometry | sim/geometry | [ATTACK](ATTACK.md#weapon-range-geometry) |
| Targeting, idle acquisition | AI (`findClosestEnemy`), AIUpdate, AIStates, PartitionManager | objects/targeting, ai | [ATTACK](ATTACK.md#targeting) |
| Ground-position attacks | GameLogicDispatch, AIGroup, AIUpdate, AIStates, WeaponSet, GarrisonContain | sim/ai, objects/attack_position, motion | [ATTACK](ATTACK.md#ground-position-attacks) |
| Attack-move, guard | AIStates, AIGuard, AIGroup, PolygonTrigger | sim/ai/guard, ai | [ATTACK](ATTACK.md#attack-move) |
| Turrets | TurretAI | sim/turret | [PROJECTILE](PROJECTILE.md) |
| Partition, positions, sight | PartitionManager, Geometry, Object, DynamicShroudClearingRangeUpdate | sim/partition, objects/shroud | [PARTITION](PARTITION.md) |
| Logical terrain, LOS | W3DTerrainLogic, BaseHeightMap, WorldHeightMap | sim/terrain, scenario/terrain | [TERRAIN](TERRAIN.md#logical-ground-terrain-provider) |
| Map chunks, heights, tiles and scenery | DataChunk, refdecode, WorldHeightMap, TerrainTex, TileData.h, HeightMap, WaterRenderObjClass, BaseHeightMap, GameLogic, W3DTerrainVisual, W3DPropDraw, W3DPropBuffer, W3DTreeBuffer | assets/map, map/tiles, map/objects, map/polygons, game client/water, prop, tree | [TERRAIN](TERRAIN.md) |
| Pathfinder and routes | AIPathfind, PolygonTrigger, TerrainLogic, Line2D | sim/pathfinding, route, route/group | [PATHFINDING](PATHFINDING.md) |
| Physics | PhysicsUpdate | sim/physics | [LOCOMOTOR](LOCOMOTOR.md#ground-force-and-translation-physics) |
| Locomotors | Locomotor, LocomotorSet.h | sim/locomotor, motion, thrust | [LOCOMOTOR](LOCOMOTOR.md) |
| Move and group orders | AIUpdate, AIStates, AIGroup, AIPathfind, WanderAIUpdate | sim/motion, objects/group, objects | [MOVEMENT](MOVEMENT.md) |
| Dozer construction, sell, repair | DozerAIUpdate, BuildAssistant, ActionManager, Energy, Money, ProductionUpdate | sim/construction, objects/construction, sell | [CONSTRUCTION](CONSTRUCTION.md) |
| Production and exits | ProductionUpdate, DefaultProductionExitUpdate, SupplyCenterProductionExitUpdate, Player | sim/production, objects/production, spawn | [PRODUCTION](PRODUCTION.md) |
| Supply docks and trucks | DockUpdate, Supply*DockUpdate, SupplyTruckAIUpdate, ChinookAIUpdate, AIDock | sim/supply, ai/dock, ai/truck, objects/supply | [PRODUCTION](PRODUCTION.md#usa-supply-gathering) |
| Oil income | AutoDepositUpdate, Player::becomingTeamMember | objects/deposit, objects/ability | [PRODUCTION](PRODUCTION.md#oil-derrick-income) |
| Projectiles | DumbProjectileBehavior, BezierSegment, BezFwdIterator | sim/projectile, bezier, objects/projectile | [PROJECTILE](PROJECTILE.md) |
| Missiles, base defense | MissileAIUpdate, AssistedTargetingUpdate, WeaponSet | sim/missile, objects/missile | [PROJECTILE](PROJECTILE.md#guided-missiles-tomahawk) |
| Contain, healing | OpenContain, TransportContain, GarrisonContain, OverlordContain, ChinookAIUpdate, AutoHealBehavior, AutoFindHealingUpdate | objects/contain, ai/chinook, heal | [TRANSPORT](TRANSPORT.md) |
| Hazard cleanup | CleanupHazardUpdate, CleanupAreaPower, AIBusyState | objects/cleanup, objects/special_power, sim/ai | [TRANSPORT](TRANSPORT.md#hazard-cleanup) |
| Aircraft | JetAIUpdate, ParkingPlaceBehavior, HelicopterSlowDeathUpdate, JetSlowDeathBehavior | sim/ai/jet | [AIRCRAFT](AIRCRAFT.md) |
| Bomb delivery and bunker busting | DeliverPayloadAIUpdate, SmartBombTargetHomingUpdate, BunkerBusterBehavior | objects/payload, objects/contain, objects | [AIRCRAFT](AIRCRAFT.md#payload-delivery) |
| Spectre Gunship | SpectreGunshipDeploymentUpdate, SpectreGunshipUpdate, HelixContain | sim/objects/spectre, motion | [AIRCRAFT](AIRCRAFT.md#spectre-gunship) |
| Death, OCLs, debris | SlowDeathBehavior, StructureCollapseUpdate, StructureToppleUpdate, DieModule, ObjectCreationList, CreateObjectDie | sim/ocl, objects/death, objects/structure_death, ocl, scenario/ocl | [OBJECTS](OBJECTS.md#death-effects-and-objectcreationlists) |
| Drones | SlavedUpdate, AIUpdate, TurretAI | sim/objects/slaved, scenario/factory | [UPGRADES](UPGRADES.md#drones) |
| Upgrades, veterancy | Upgrade, UpgradeModule, MaxHealthUpgrade, ExperienceScalarUpgrade, ExperienceTracker | sim/upgrade, veterancy, objects/upgrade, objects/veterancy | [UPGRADES](UPGRADES.md) |
| Skirmish start, players | PlayerTemplate, Player, GameLogic (`startNewGame`) | sim/players, objects/start, scenario/players | [OBJECTS](OBJECTS.md#skirmish-start) |
| Avalanches | TensileFormationUpdate, ActiveBody (`setDamageState`) | objects/tensile | [OBJECTS](OBJECTS.md#avalanches) |
| Aircraft carriers | FlightDeckBehavior, JetAIUpdate (deck taxi, landing strip), PhysicsBehavior and Locomotor (DECK_HEIGHT_OFFSET) | objects/flight_deck, ai/jet, production | [AIRCRAFT](AIRCRAFT.md#aircraft-carriers) |
| Railed transports | RailedTransportAIUpdate, RailedTransportDockUpdate, RailedTransportContain, DockUpdate, AIGroup (`groupExecuteRailedTransport`), ActionManager (`canDockAt`) | objects/railed, supply, ai/dock, objects/contain | [TRANSPORT](TRANSPORT.md#railed-transports) |
| Checkpoint gates | CheckpointUpdate, EnemyNearUpdate, AI (`findClosestEnemy`, `findClosestAlly`) | objects/checkpoint | [OBJECTS](OBJECTS.md#checkpoints) |
| Scripts and skirmish AI | Scripts, ScriptEngine, ScriptActions, ScriptConditions, AIPlayer, AISkirmishPlayer, Team | sim/scripts, teams, objects/scripts, team_scripts, skirmish_ai | [SCRIPTS](SCRIPTS.md) |
| Scripted camera | ScriptActions, W3DView (`setupWaypointPath`, `moveAlongWaypointPath`, camera modifiers, `buildCameraTransform`, `setHeight`, view filters), W3DDisplay (`enableLetterBox`, `renderLetterBox`), W3DShaderManager (`ScreenBWFilter`), ControlBarCallback (`ShowControlBar`, `HideControlBar`), ProcessAnimateWindow | scenario/scripts, sim/scripts, objects/scripts, game client/script_camera, cinematic, camera, render | [SCRIPTS](SCRIPTS.md#faction-script-calls) |
| Victory | VictoryConditions, Player | objects/victory | [SCRIPTS](SCRIPTS.md#victory-conditions) |
| W3D models, lighting, textures, clips | w3d_file.h, htree, hlod, meshmdlio, mapper, LightEnvironment, dx8wrapper, W3DAssetManager, RTS3DScene, ddsfile, TARGA, hrawanim, hcanim, motchan, quat, W3DModelDraw | assets/w3d, w3d/animation, texture, scenario/templates, game client/model, light, terrain, draw_state | [MODELS](MODELS.md) |
| Control bar interface | ControlBar, ControlBarScheme, ControlBarCommand, ControlBarPopupDescription, W3DControlBar, W3DPushButton, GameWindowManagerScript, Radar, W3DRadar | assets/wnd, assets/map/tiles, scenario/templates, game client/scene, ui_art, radar | [GAME](GAME.md#stock-interface) |
| Cursor resources | Mouse::CursorInfo, Win32Mouse::initCursorResources, CommandXlat | scenario/templates, game client/cursor | [GAME](GAME.md#stock-interface) |
| Client visual effects | FXList, DamageFX, TransitionDamageFX, ParticleSystem, ParticleSystemTemplate, W3DParticleSystemManager, W3DTracerDraw, W3DLaserDraw, W3DView, ParticleUplinkCannonUpdate, HelicopterSlowDeathBehavior, SpectreGunshipUpdate | game client/particles, game client/draw_state/effects, game client/terrain, sim/objects/payload | [GAME](GAME.md#particles) |
| Game client audio | INIAudioEventInfo, AudioEventRTS, GameAudio, GameSounds, MilesAudioManager, FiringTracker, SoundFXNugget, CommandXlat pickAndPlayUnitVoiceResponse, Eva, Radar tryEvent/tryUnderAttackEvent, MiscAudio, PlaceEventTranslator, GadgetPushButton, Drawable ambient sounds, ActiveBody, AIInternalMoveToState, TurretAI, DozerAIUpdate, OpenContain, JetAIUpdate | game client/audio, game client/mixer, game client/sounds, game client/eva | [GAME](GAME.md#audio) |
| Game shell | Shell, GameWindowTransitions, GameWindowTransitionsStyles, MainMenu, SkirmishGameOptionsMenu, SkirmishMapSelectMenu, MapUtil, GameInfo, GameSlot, ScoreScreen, SkirmishBattleHonors, QuitMenu, ScriptActions (`doVictory`) | game client/shell, transition, scene, scenario/lobby | [GAME](GAME.md#game-shell) |
| Lockstep network | Network, ConnectionManager, FrameData, FrameDataManager, NetCommandList, NetworkUtil, GameLogic (`processCommandList`, MSG_LOGIC_CRC), GameLogicDispatch (MSG_SELF_DESTRUCT) | scenario/network, objects/victory | [NETWORK](NETWORK.md) |
| Game client host (no original counterpart) | – | game client/* | [GAME](GAME.md) |
