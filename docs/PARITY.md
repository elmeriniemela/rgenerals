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
| Particle Cannon: driving into the shroud, scripted waypoint paths | `ParticleUplinkCannonUpdate` | [AIRCRAFT](AIRCRAFT.md#particle-cannon) |
| Victory: NOUNITS rules, observers, kill order inside a defeated team | `VictoryConditions` | [SCRIPTS](SCRIPTS.md#victory-conditions) |
| Bridge destruction and repair on maps with bridges | `BridgeBehavior` | [TERRAIN](TERRAIN.md#bridges) |
| Save/Load and replay menus (saves and session replays exist headlessly) | `SaveLoad.wnd`, `Recorder` | [VIEWER](VIEWER.md#saves) |

## Player interface

| Gap | Original | Owner |
|---|---|---|
| Camera tracking key (Shift+Ctrl+Alt+T) | `CommandMap.ini`, `LookAtXlat` | [VIEWER](VIEWER.md#playing) |
| Over-unit icons: script emoticons and captions | `Drawable::drawEmoticon`, `drawCaption` | [VIEWER](VIEWER.md#stock-interface) |
| The double-click guard hint | `InGameUI::setRadiusCursor` | [VIEWER](VIEWER.md#playing) |
| W3D render-object picking (the viewer picks geometry footprints) | `W3DView::pickDrawable` | [VIEWER](VIEWER.md#input-path) |
| Radar: beacon pulses, contained objects, information, stealth and script radar events | `Radar`, `W3DRadar` | [VIEWER](VIEWER.md#stock-interface) |
| Special power shortcut slide-in and select-all-of-type | `ControlBar` | [VIEWER](VIEWER.md#stock-interface) |
| The game shell: the shell map, War School advice, tooltips, chat, user maps | `Shell`, `MainMenu`, `SkirmishGameOptionsMenu` | [VIEWER](VIEWER.md#game-shell) |

## Presentation

| Gap | Original | Owner |
|---|---|---|
| Particle Cannon charge-up states | `ParticleUplinkCannonUpdate` | [AIRCRAFT](AIRCRAFT.md#particle-cannon) |
| Spectre targeting decals, banking and door animation, the gun's rendering | `SpectreGunshipUpdate` | [AIRCRAFT](AIRCRAFT.md#spectre-gunship) |
| Leaflet particles and the disabled (EMP) look | `LeafletDropBehavior` | [AIRCRAFT](AIRCRAFT.md#leaflet-drop) |
| Patriot assistance lasers | `PatriotBinaryDataStream` | [PROJECTILE](PROJECTILE.md#base-defenses-patriot-battery) |
| Stealth opacity transitions and detection FX | `StealthUpdate` | [ATTACK](ATTACK.md#stealth) |
| Particles: heat haze, volume depth layers, LOD skipping, BoneFX, script FX | `ParticleSystem`, `BoneFXUpdate` | [VIEWER](VIEWER.md#particles) |
| Audio: EVA detection, beacon and sabotage lines, lock-on and cheer sounds, map ambient sounds | `Eva`, `AudioEventRTS` | [VIEWER](VIEWER.md#audio) |
| Scorches left by the Particle Cannon beam | `ParticleUplinkCannonUpdate` | [TERRAIN](TERRAIN.md#scorch-marks) |
| Tree decal shadows | `W3DTreeBuffer` | [TERRAIN](TERRAIN.md#trees-and-bushes) |
| Occluder stencil, alpha and additive decals | `W3DShadow`, `W3DProjectedShadow` | [MODELS](MODELS.md#shadows) |
| Other maps' rendering | `W3DTerrainVisual` | [TERRAIN](TERRAIN.md#remaining-scope) |
