# USA skirmish parity gaps

The known differences between rsage and the original for USA (FactionAmerica) against
the stock USA AI on stock skirmish maps, Tournament Desert first (milestone 6 in
[PLAN](PLAN.md#milestones)). Each row is one line and a link; the linked feature doc owns
the behavior, its limits and its evidence. Out of scope: other factions and generals,
their units and AI, campaign and Generals Challenge content, and the D32 non-goals
(exact random draw counts, x87 rounding, original CRCs and file formats).

The map combines the boundary statements of every feature doc, the boundary notes the
simulation can record, the original `CommandMap.ini` and `Drawable::drawIconUI`, and a
108,000-frame USA AI against USA AI match (`rsage sim run --notes`) that reaches no
boundary note. So the AI's own game is covered; most gaps below are reached by a human
player's commands or are presentation.

## Gameplay

| Gap | Original | Owner |
|---|---|---|
| Retaliation mode (on by default): when a human's unit is hit, nearby idle friends that can attack chase the attacker | `ActiveBody::attemptDamage`, `aiGuardRetaliate`, `AIGuardRetaliate.cpp` | [ATTACK](ATTACK.md#idle-acquisition-and-return-fire) |
| Computer units' passive mood answering the last damage source | `AIUpdateInterface` mood, `getNextMoodTarget` | [ATTACK](ATTACK.md#idle-acquisition-and-return-fire) |
| Insignificant-building filter in automatic acquisition | `PartitionFilterInsignificantBuildings` | [ATTACK](ATTACK.md#targeting) |
| Attack-move and guard goals are not clipped to the map edge; attack-move shot limits | `AIAttackMoveToState`, `AIGuardMachine` | [ATTACK](ATTACK.md#attack-move) |
| Guard machine lock, sleeping AI command refusal, contained units' guard vision | `AIGuardState::update`, `AIGuard.cpp` | [ATTACK](ATTACK.md#trigger-area-guards) |
| Special abilities (Burton's charges): facing turn, approach LOS/contact tests, detonate without charges, pausing while disabled, a second ability beside the first | `SpecialAbilityUpdate` | [ATTACK](ATTACK.md#special-abilities) |
| Deploying units (Sentry Drone): deploying from guard idle, position attacks, turret recentering before packing | `DeployStyleAIUpdate` | [ATTACK](ATTACK.md#deploying-units) |
| Fire angle sweeps, an unturreted weapon's `PreAttackDelay`, scatter target patterns | `Weapon`, `TurretAI` | [ATTACK](ATTACK.md#weapon-coverage) |
| Scatter (X) | MSG_DO_SCATTER, `AIGroup::groupScatter` | [MOVEMENT](MOVEMENT.md#infantry-group-orders) |
| Formations (Ctrl+F) and formation moves | MSG_CREATE_FORMATION, `friend_moveFormationToPos` | [MOVEMENT](MOVEMENT.md#infantry-group-orders) |
| Recovery of a blocked-and-stuck unit (`patchPath`, blocked `findClosestPath`), noted when reached | `AIUpdateInterface::computePath` | [MOVEMENT](MOVEMENT.md#collisions) |
| AI_PANIC and AI_BUSY states | `AIStates.cpp` | [MOVEMENT](MOVEMENT.md#collisions) |
| Damaged Chinooks ordered to an Airfield for repair | `ChinookAIUpdate::privateGetRepaired` | [PRODUCTION](PRODUCTION.md#repair-docks) |
| Better-parking reassignment, aircraft goal cells (flyers can share a spot), tree collisions for aircraft | `ParkingPlaceBehavior` | [AIRCRAFT](AIRCRAFT.md#not-ported) |
| The minimum-range retreat of an air attack's approach | `Weapon::computeApproachTarget` | [AIRCRAFT](AIRCRAFT.md#air-attacks) |
| Particle Cannon: driving into the shroud, scripted waypoint paths | `ParticleUplinkCannonUpdate` | [AIRCRAFT](AIRCRAFT.md#particle-cannon) |
| Payload flight is kinematic (no physics, banking or dives); parachutes do not sway | `DeliverPayloadAIUpdate`, `ParachuteContain` | [AIRCRAFT](AIRCRAFT.md#payload-delivery) |
| Neutral units are not moved off a new building's footprint | `BuildAssistant::moveObjectsForConstruction` | [CONSTRUCTION](CONSTRUCTION.md#clearing-the-footprint) |
| Trees under new construction are not removed | `W3DTreeBuffer`, `BuildAssistant` | [TERRAIN](TERRAIN.md#trees-and-bushes) |
| Dozer repair ordered while a build task is pending (noted), repair conditions | `DozerAIUpdate` | [CONSTRUCTION](CONSTRUCTION.md#dozer-repair) |
| Radar loss on power brown-out | `RadarUpdate`, `Player::onPowerBrownOutChange` | [PROJECTILE](PROJECTILE.md#base-defenses-patriot-battery) |
| Lobby options: player colors, the superweapon limit | `GameInfo`, `GameSlot` | [OBJECTS](OBJECTS.md#skirmish-start) |
| Victory: script victory, NOUNITS rules, observers, kill order inside a defeated team | `VictoryConditions` | [SCRIPTS](SCRIPTS.md#victory-conditions) |
| Bridge destruction and repair on maps with bridges | `BridgeBehavior` | [TERRAIN](TERRAIN.md#bridges) |
| Saving, loading and replays | `GameState`, `Recorder` | [PLAN](PLAN.md#milestones) |

## Player interface

| Gap | Original | Owner |
|---|---|---|
| The original key map: E select matching, Ctrl+arrows next unit or worker, Ctrl+H hero, H Command Center, Space last radar event, S stop, Shift/Alt+digit add to or view a group, F1-F8 views, keypad camera, F9, F12, Ctrl+B beacons, Ctrl+C cheer | `CommandMap.ini`, `CommandXlat`, `SelectionXlat` | [VIEWER](VIEWER.md#playing) |
| Only the alternate mouse scheme (right click commands); the default left-click scheme is missing | `GlobalData::m_useAlternateMouse` | [VIEWER](VIEWER.md#playing) |
| Waypoint paths of the selection drawn while Alt is held | `W3DWaypointBuffer::drawWaypoints` | [VIEWER](VIEWER.md#playing) |
| Over-unit icons: veterancy chevrons, container pips, battle plan, construction percent and disabled icons | `Drawable::drawIconUI` | [VIEWER](VIEWER.md#stock-interface) |
| Floating cash text at Supply Centers and oil derricks | `SupplyCenterDockUpdate`, `AutoDepositUpdate`, `InGameUI::addFloatingText` | [VIEWER](VIEWER.md#stock-interface) |
| Superweapon countdown timers, InGameUI messages, build-tooltip requirement lines | `InGameUI` | [VIEWER](VIEWER.md#stock-interface) |
| Weapon-radius cursors and the double-click attack-move hint | `InGameUI::setRadiusCursor` | [VIEWER](VIEWER.md#playing) |
| W3D render-object picking (the viewer picks geometry footprints) | `W3DView::pickDrawable` | [VIEWER](VIEWER.md#input-path) |
| Radar: player colors, radar events (attack pings), beacons, contained objects | `Radar`, `W3DRadar` | [VIEWER](VIEWER.md#stock-interface) |
| Special power shortcut slide-in and select-all-of-type | `ControlBar` | [VIEWER](VIEWER.md#stock-interface) |
| The game shell: menus, skirmish lobby, options and pause menu, score screen, diplomacy, chat | `Shell`, `ScoreScreen`, `OptionsMenu` | [VIEWER](VIEWER.md#stock-interface) |

## Presentation

| Gap | Original | Owner |
|---|---|---|
| Suspension client transforms: wheel heights, chassis pitch/roll and bounce, tread overlap bumps; truck cab/trailer bones and landing/powerslide sounds | `Drawable::calcPhysicsXformWheels`/`Treads`, `W3DTruckDraw` | [MODELS](MODELS.md#static-dozer) |
| Full animation-state selection | `W3DModelDraw::setModelState` | [VIEWER](VIEWER.md#playing) |
| SPECIAL_CHEERING, PREORDER, JAMMED, SNOW and DISGUISED model conditions | `AIGroup::groupCheer`, `PreorderCreate`, `MissileAIUpdate`, weather | [MODELS](MODELS.md#run-animation) |
| Animation visibility channels and death-animation callbacks | `W3DModelDraw` | [MODELS](MODELS.md#per-actor-combat-animation) |
| Particle Cannon charge-up states | `ParticleUplinkCannonUpdate` | [AIRCRAFT](AIRCRAFT.md#particle-cannon) |
| Spectre targeting decals, banking and door animation, the gun's rendering | `SpectreGunshipUpdate` | [AIRCRAFT](AIRCRAFT.md#spectre-gunship) |
| Leaflet particles and the disabled (EMP) look | `LeafletDropBehavior` | [AIRCRAFT](AIRCRAFT.md#leaflet-drop) |
| Patriot assistance lasers | `PatriotBinaryDataStream` | [PROJECTILE](PROJECTILE.md#base-defenses-patriot-battery) |
| Stealth opacity transitions and detection FX | `StealthUpdate` | [ATTACK](ATTACK.md#stealth) |
| Particles: heat haze, volume depth layers, LOD skipping, BoneFX, script FX | `ParticleSystem`, `BoneFXUpdate` | [VIEWER](VIEWER.md#particles) |
| Audio: EVA detection, beacon and sabotage lines, radar online/offline, lock-on and cheer sounds, map ambient sounds | `Eva`, `AudioEventRTS` | [VIEWER](VIEWER.md#audio) |
| Scorches left by the Particle Cannon beam | `ParticleUplinkCannonUpdate` | [TERRAIN](TERRAIN.md#scorch-marks) |
| Tree decal shadows | `W3DTreeBuffer` | [TERRAIN](TERRAIN.md#trees-and-bushes) |
| Occluder stencil, alpha and additive decals | `W3DShadow`, `W3DProjectedShadow` | [MODELS](MODELS.md#shadows) |
| Other maps' rendering | `W3DTerrainVisual` | [TERRAIN](TERRAIN.md#remaining-scope) |
