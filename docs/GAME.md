# Game client

Play a skirmish (`scenarios/skirmish-play*.json`, D35), or set one up in the original
[game shell](#game-shell). The game client renders the scenario's map and units over
the same authoritative `World` that `rgenerals-cli sim run` steps (D29); clocks,
camera, assets and presentation never enter the world. Evidence: synthetic client
tests and installed preparation tests that build every frame's draw without a window
(local).

## Running the game client

From the repository root (the game data is read from `assets/ZeroHour` and
`assets/Generals`):

```bash
cargo run --release -p rgenerals-game -- scenarios/skirmish-play-usa.json --paused
cargo run --release -p rgenerals-game    # the main menu
# Extracted release package:
./rgenerals scenarios/skirmish-play-usa.json --paused   # beside an assets/ folder
```

`--mod <folder or .big>` mounts a mod over the game data, as the original's `-mod`
does: every BIG file under the folder (a later name overrides an earlier one) and the
folder's loose files such as its movies, all ahead of the installation's own loose
files (a tweaked `Data/INI/GameData.ini` applies only without a mod). A mod plays only as far as this port's rules
reach; unported features are refused or reported like stock ones:

```bash
cargo run --release -p rgenerals-game -- --mod assets/Mods/ShockWave
```

Your own INI edits go in `assets/Overrides/Data/INI/` (any file names). They load
after the game's and the mod's definitions, so a block there changes only the fields
it names, with or without a mod; the original has no such folder. Saves, replays and
network games need the same overrides. For a higher camera:

```ini
GameData
  MaxCameraHeight = 600.0
End
```

A Linux desktop and Vulkan driver are needed for viewing; automated verification
needs neither. Packages: [README](README.md#build-and-play).

Each game keeps a session in `artifacts/sessions/` (earlier ones move into a folder
named by the local time and are never deleted): the scenario with its commands,
`game.log` (the `--mod` folder on its first line, commands, speed changes, reached
boundaries, AI state changes, developer marks with Ctrl+Shift+M, victory, and why a
save failed to load), `perf.log` (slow frames and 10-second summaries per phase) and
`loaded.sav`. `client.log` beside them holds this run's terminal messages with their
times (data and model warnings, failed starts and loads, network and save errors, a
crash's panic); the next run replaces it. To look into a marked moment, trace it
headlessly before changing simulation code; it writes `trace.log` beside the session:

```bash
cargo test --profile checked --locked -p rgenerals-game --bin rgenerals installed_team_preparation::latest_session_traces_marks -- --exact --nocapture
```

A redraw runs at most twice the speed's tick rate and never skips ticks, so a slow
machine slows the game, as in GameEngine::update.

| Control | Action |
|---|---|
| Left click on an object | Select your unit or structure (Shift adds, or deselects an already selected one: MSG_REMOVE_FROM_SELECTED_GROUP; double click, without Ctrl, on a unit takes it and its equivalents on screen, across the map with Alt, keeping the old selection with Shift); with a selection, the context command instead when the object has one (below) |
| Left click on the ground | Default scheme: the selection's context command; alternate scheme: deselect |
| Left drag | Box-select your units |
| Ctrl plus click on the ground | Force fire at that ground position ([ATTACK](ATTACK.md#ground-position-attacks)); the left button in the default scheme, the right in the alternate one |
| Ctrl plus click on an object | Force attack it, friend or foe ([ATTACK](ATTACK.md#ground-position-attacks)) |
| Right click | Cancel an armed command or placement; else deselect (default scheme) or the context command (alternate scheme) |
| Context command | Attack an enemy; move; rally point for a selected producer; Dozer on your structure resumes or repairs; truck on supplies docks; unit on a transport or building enters; a Spectre redirects its fire within the original attack area ([AIRCRAFT](AIRCRAFT.md#spectre-gunship)) |
| Alt plus a move | Waypoint mode: the move instead adds a waypoint to each unit's path (MSG_ADD_WAYPOINT, the Waypoint cursor; only units not already moving answer) |
| Double click on the ground | With the double-click option, guard there (MSG_DO_GUARD_POSITION, GUARDMODE_NORMAL); the left button in the default scheme, the right in the alternate one |
| Command buttons or their letter | The selected object's stock command set (below) |
| Production queue button | Cancel that entry |
| General button (top right of the bar) | Open/close the generals' promotions |
| Ctrl+digit, digit, Shift+digit, Alt+digit | Assign, select, add to the selection, look at a control group (a second select or add press within 20 frames looks at it; Alt+0 does nothing, as in `SelectionXlat`); the groups are the Player's hotkey squads, sent as MSG_CREATE_TEAMn, MSG_SELECT_TEAMn and MSG_ADD_TEAMn and kept in saves |
| E | Add the selection's equivalent types (`isEquivalentTo`: reskins and build variations, so every Technical chassis; any car bomb with a car bomb) on screen, else across the map, saying GUI:SelectedAcrossScreen, SelectedAcrossMap or NothingSelected (`selectUnitsMatchingCurrentSelection`) |
| Q / W | Select all units / all aircraft on screen, else across the map (no dozers, harvesters or IGNORES_SELECT_ALL) |
| Ctrl+Right/Left, Ctrl+Up/Down | Select and look at the next/previous unit or worker |
| Ctrl+H, H | Select your hero, look at your Command Center (else your most expensive structure) |
| S | Stop the selection |
| X | Scatter the selection ([MOVEMENT](MOVEMENT.md#infantry-group-orders)) |
| Ctrl+F | Make the selection a formation, or break the formation up ([MOVEMENT](MOVEMENT.md#infantry-group-orders)) |
| Alt held | Draw the selection's queued waypoint paths instead of rally points |
| Space | Look at the last radar event (no radar needed) |
| Tab, communicator button | Open/close the diplomacy window |
| F12 | Save a screenshot as the first free `artifacts/sshotNNN.bmp`, in a game or the shell |
| F1-F8, Ctrl+F1-F8 | Recall, save a camera bookmark |
| F9 | Hide/show the control bar and power shortcuts |
| Radar click | With nothing selected, or the default scheme's right / alternate scheme's left button: look there. Otherwise fire an armed position power there, attack-move with Attack Move armed, else move (`LeftHUDInput`) |
| Mouse at the window edge, arrows, right drag | Scroll at the options' scroll speed (`LookAtTranslator`) |
| Keypad 4/6, 8/2, 5; middle drag / click; wheel | Rotate, zoom, reset the camera angle and zoom; rotate / reset; zoom |
| Ctrl+Shift+F | Game client: spectate, dropping the fog (no gameplay effect) |
| Ctrl+Shift+G | Game client: toggle the pathfinder classification overlay (green ground, red cliff, blue water, amber pinched, magenta structures; polygon water only, no routes) |
| Pause | Game client: pause/resume |
| Period | Game client: pause and advance exactly one simulation tick |
| Ctrl+Shift+M | Game client: mark something odd under the cursor in the debug log (above) |
| Ctrl+Shift+R | Game client: restore initial world, RNG, command cursor and indicators |
| Minus / Plus | Game client: 0.25x, 0.5x, 1x, 2x, 4x or 8x playback |
| Escape, options button | Open/close the quit menu, which pauses the game, its sounds and music, also during cinematics; Escape first closes diplomacy or the options menu |

Every binding above except the game client's comes from the stock CommandMaps
(`MetaEventTranslator`): Ctrl, Alt and Shift become the force-attack, waypoint and
prefer-selection modes, and a key fires on its press or release as the map says. A
letter matching a visible command button presses it on release (`HotKeyTranslator`). A
press moved past Mouse DragTolerance starts a box select; a right click must also be
released within DragToleranceMS with the camera moved no more than DragTolerance3D. The options
menu's Alternate Mouse Setup picks the mouse scheme; the default scheme's left click
follows `contextCommandForNewSelection`. Beacons, cheer and chat keys work only in
network games, as in the original.

### Camera controls

`W3DView` and `LookAtTranslator`: the camera keeps a chosen height above the ground
(CameraHeight, wheel and keypad zoom within Min/MaxCameraHeight, easing by
CameraAdjustSpeed), rotates by KeyboardCameraRotateSpeed, and scrolls at the options'
speed in 800x600 canvas units within `calcCameraConstraints`.

## Playing

You are USA (south) against the stock USA AI on Tournament Desert; the other playable
skirmishes are China, GLA and Green Pastures. The camera starts as `W3DView::init`
sets it. The quit menu (QuitMenu.wnd), diplomacy (Diplomacy.wnd, the solo briefing
page in missions) and the options menu follow the stock layouts.

## Game shell

Without a scenario the game client opens the original shell over the shell map: main
menu, skirmish lobby, map select, campaign and Challenge starts, LAN lobby
([NETWORK](NETWORK.md#lan-lobby)), load screens, score screen and battle honors, with
WindowTransitions.ini's groups.

## Host/core boundary

`rgenerals-scenario` shares mounting, definitions, JSON parsing, validation and
observation between hosts. Playback schedules exact `World::step` calls; restart clones
the initial world.

### Saves

`World::save` writes the live world as rgenerals's own JSON (D32); `World::restore`
takes the setup catalogs from a fresh world built from the same setup. A replay is the
setup scenario with the recorded command list. The game client keeps saves in
`artifacts/Save/` (`NNNNNNNN.sav`) through PopupSaveLoad.wnd; campaign saves keep
CampaignManager's block. Every save keeps CHUNK_TacticalView's camera angle and
look-at point (`View::xfer`), CHUNK_GhostObject's ghosts, each draw's model,
placement and hidden meshes, re-created in its bind pose (`W3DGhostObject::xfer`), and
the tree buffer's toppled, sinking and removed trees (`W3DTreeBuffer::xfer`) and
CHUNK_Radar's events (Space still looks at the last one) and each drawable's animation
progress outside transitions (`W3DModelDraw::xfer`'s fraction of the last frame),
color tint, flash count, stealth look, opacities and chassis motion (`Drawable::xfer`'s
`m_locoInfo`), SwayClientUpdate's sway, and each
beacon's smoke, radar pulse timer and hiding (BeaconClientUpdate), and the War School
advice's drag-select, control group and double-click counts (`AcademyStats::xfer`). The scripts' earlier speech,
sounds, captions, flashes and camera moves are not played again, and script-hidden
superweapon timers stay hidden. Loading announces nothing:
veterans, disabled structures and ready superweapons count as already seen
(`m_evaReadyPlayed`). CHUNK_ParticleSystem's running systems and particles carry
on with the effects that own them (damage, body, bone and vehicle systems, missile
exhausts, ropes, tracers and beams); W3D emitter render objects, dynamic lights and
scorch marks start fresh.

## Input path

Each input becomes an original GameMessage queued on the current frame (D26). Picking
follows `W3DView::pickDrawable` and `RTS3DScene::castRay` over the drawn render
objects, else the logical terrain. During a replay, ReplayControl.wnd's invisible
(SEE_THRU) push buttons still take left presses with a GUIClick.

## Stock interface

The HUD draws only stock windows on the 800x600 canvas: the control bar, command and
production buttons, radar, power bar, generals' promotions, observer bar, special power
shortcuts, messages, EVA, tooltips, chat and the in-game popups, as the original's
window draw callbacks do.

### Detail options

`OptionsMenu` and `GameLODManager`: the video panel's resolution, detail presets and
custom options set what the client draws.

## Audio

Stock sounds, speech, EVA and music through the default output device: AudioEvent
definitions, random picks, who hears (`shouldPlayLocally`), volumes and 3D attenuation,
FX list sound nuggets, unit voices (VoiceRapidFire, stealth on/off, the dozer's
UnderConstruction loop, riders' SoundFallingFromPlane) and script music.

## Particles

Stock client particle systems from FX lists, weapons, death modules, ParticleSysBone,
TransitionDamageFX, lasers, streams and ropes, as `ParticleSystemManager` does.

### W3D emitters

W3D_CHUNK_EMITTER prototypes in model files draw as WW3D's emitters.

## Weather

`W3DSnowManager` draws a map's falling snow or rain from Weather.ini.

## Presentation gaps

`inventory::presentation_gaps` lists Draw and ClientUpdate modules, FXList nuggets,
particle features, W3D chunk kinds and WND gadgets that stock content reaches without a
port; the list is empty. Coverage inside a ported entry is not inventoried.

## Not ported

- Diplomacy's buddy page (online only).
- Online play.
- Camera-aligned and oriented meshes, in drawing and picking: the loader rejects
  their geometry type, and the local stock material inventory rejects no model for it.
- The options menu's online network options (online IP, firewall refresh, port
  override, HTTP proxy, send delay).
- JetAIUpdate's LockonTickSound (no stock jet sets it); force-move mode and its
  VoiceCrush (stock CommandMap comments the binding out).
- Camera culling of off-screen emitters (draw cost only; W3DDisplay::draw comments
  out the predictive LOD optimizer).

## Frame cost

Evaluate game client performance headlessly, in the release build the user plays. This stock
AI-versus-AI skirmish runs the live CPU frame path and its GPU write decisions,
printing per-phase milliseconds, write volume and the slowest frame's top phases
every 30 s of game time, and failing when the deterministic write budget is
exceeded:

```bash
cargo test --release --locked -p rgenerals-game --bin rgenerals installed_team_preparation::skirmish_frames_stay_within_the_write_budget -- --exact --nocapture
```

For the GPU side, the same skirmish is drawn through `Renderer::draw` into an
offscreen 1920x1200 texture (no window; agents may run it), waiting for the GPU after
every frame. It prints the CPU phases plus encode, upload, submit (which includes
wgpu's `CommandEncoder::finish`) and gpu (the wait):

```bash
cargo test --release --locked -p rgenerals-game --bin rgenerals installed_team_preparation::skirmish_frames_render_offscreen -- --exact --nocapture
```

To reproduce a game client session, replay the session the game client keeps (the latest
session, to the tick it reached; [Input path](#input-path)) through the same
frame path and offscreen draw, comparing its phases with that session's `perf.log`:

```bash
cargo test --release --locked -p rgenerals-game --bin rgenerals installed_team_preparation::latest_session_frames_render_offscreen -- --exact --nocapture
```

The simulation alone (no game client) has its own step-cost test: two hard stock AIs
fight for ten game minutes while the host times each `World::step`, printing every
game minute the objects, the average and slowest step and the most pathfind cells
one frame searched:

```bash
cargo test --release --locked -p rgenerals-scenario --test installed skirmish::hard_ais_step_cost -- --exact --nocapture
```

To find what a phase spends its time on, sample one of these tests built with debug
symbols and frame pointers (the `profiling` profile; frame-pointer stacks stay
complete through libc and the GPU driver, unlike DWARF unwinding). Build, print the
test binary, then record it from the crate directory (installed tests find
`assets/` from there):

```bash
RUSTFLAGS="-C force-frame-pointers=yes" cargo test --profile profiling --locked -p rgenerals-game --bin rgenerals --no-run --message-format=json | jq -r 'select(.executable) | .executable'
cd crates/rgenerals-game && samply record --save-only -o ../../target/profile.json.gz <binary> installed_team_preparation::latest_session_frames_render_offscreen --exact --nocapture
samply load target/profile.json.gz
```

`samply load` opens the call tree and flame graph in the browser. samply needs
`kernel.perf_event_paranoid` at 1 or lower (`sudo sysctl kernel.perf_event_paranoid=1`
until reboot). Without it or a browser,
`perf record -e cpu-clock:u -F 199 --call-graph fp --user-callchains -o ../../target/perf.data <binary> ...`
and `perf report -i target/perf.data --no-children --no-inline --stdio` give the
same in text (`--no-inline` keeps symbolization fast). For the simulation, use
`-p rgenerals-scenario --test installed` and the step-cost test from
`crates/rgenerals-scenario`. For allocations, run the binary under `heaptrack`.

`World::step` has no host clocks (simulation stays clock-free); sample it this way.
Timings vary by machine and are not asserted. The fixed camera and empty HUD
differ from play, and swapchain acquire/present stay unmeasured. The user's
`perf.log` confirms those.
