# Game client

There is one way to look at progress: play a skirmish (`scenarios/skirmish-play*.json`,
D35), or set one up in the original [game shell](#game-shell). The game client renders the
scenario's map and units over the same authoritative `World` that `rgenerals-cli sim run` steps
(D29). Scenarios without a map are headless-only.

## Running the game client

From the repository root (the game data is read from `assets/ZeroHour` and
`assets/Generals`):

```bash
cargo run --release -p rgenerals-game -- scenarios/skirmish-play-usa.json --paused
cargo run --release -p rgenerals-game    # the main menu
# Extracted release package:
./rgenerals scenarios/skirmish-play-usa.json --paused   # beside an assets/ folder
```

`cargo run --release` rebuilds after code changes. A Linux desktop and Vulkan
driver are needed for viewing; automated verification needs neither. Packages:
[README](README.md#build).

The screen shows only the stock in-game interface ([Stock interface](#stock-interface)).
Developer controls without a stock window (pause, step, restart, speed, spectate, the
pathfinder overlay) are keys only; the terminal reports speed changes
and issued commands.

The debug log `game.log`, written beside the session export (default
`artifacts/sessions/game.log`, one per game), records each line with its tick:

- issued and rejected commands
- pause, step, restart and speed changes, and failed session saves
- each unported boundary the world reports (`World::boundaries`), once per note, with
  its object
- AI state changes of the local player's selection
- the save a game was loaded from (`Loaded save`; the session keeps a copy,
  `loaded.sav`)
- developer marks (Ctrl+Shift+M): `MARK n at X Y objects ...` lists the living AI
  objects of any player within 200 of the object or ground under the cursor, then one
  line per object: template, owner, position, bridge layer, facing, health, AI state
  and goal, victim and where it stands, ground target, aiming/firing, turret and path
- victory or defeat

It is presentation only and never enters the world. Synthetic evidence: `log::tests`.

A new game, a load or a restart keeps the previous game's session: its scenario,
`game.log`, `perf.log`, `loaded.sav` and `trace.log` move into a folder beside them
named by the local time (`artifacts/sessions/20261220-124547/`). Kept sessions are
never deleted.

To look into a marked moment after a session, trace it before rebuilding with changed
simulation code. The trace replays the newest session whose log has marks, latest or
kept, headlessly (continuing its `loaded.sav`, if any) and writes `trace.log` beside
it: for each mark, each marked object's line whenever it changes over the 15 s before the mark, and every
shot it fires (aim point, victim and where the victim stands). It reports a marked
object whose replayed line differs from the live one, which means the replay diverged:

```bash
cargo test --profile checked --locked -p rgenerals-game --bin rgenerals-game installed_team_preparation::latest_session_traces_marks -- --exact --nocapture
```

The frame timing log `perf.log` sits beside it (also one per game). A redraw
whose work or gap since the previous redraw reaches 40 ms logs one `slow frame` line:
ticks run, the slowest `World::step`, per-phase milliseconds and object,
particle-system and particle counts. Phases:

- playback: sim, audio, forest, tracks, states, particle models, particle vehicles,
  particle specials, particle hooks, particles (emission and update), history
- host: hear/log, poses, cursor, hud, ghost, instances, geometry, decals, frame, draw;
  inside poses: fog, terrain, static poses, primary poses, ghosts, frozen poses
- inside draw: acquire (swapchain wait, including vsync), upload, encode, submit,
  present, and `gpu time` (the latest completed frame's GPU time from timestamp
  queries, where the device supports them; it overlaps the CPU phases)
- between redraws: events (input handling) and idle (the event loop asleep, waiting
  for the display or the 16 ms fallback timer)

Every 10 s a `summary` line gives frame counts, average work per frame, `other` (wall
time outside work, events and idle, such as blocking in the compositor), averages per
phase and worst values. A presented frame requests the next one at once, so the
display paces redraws. As in GameEngine::update, which runs one logic frame per
rendered frame, a slow machine slows the game: a redraw runs at most twice the
speed's tick rate (two ticks at 1x) and drops the excess, never skipping ticks. Host clocks never enter the world. Synthetic evidence:
`perf::tests`.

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
| Ctrl+digit, digit, Shift+digit, Alt+digit | Assign, select, add to the selection, look at a control group (a second select or add press within 20 frames looks at it; Alt+0 does nothing, as in `SelectionXlat`) |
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
| P or Pause | Game client: pause/resume |
| Period | Game client: pause and advance exactly one simulation tick |
| Ctrl+Shift+M | Game client: mark something odd under the cursor in the debug log (above) |
| Ctrl+Shift+R | Game client: restore initial world, RNG, command cursor and indicators |
| Minus / Plus | Game client: 0.25x, 0.5x, 1x, 2x, 4x or 8x playback |
| Escape, options button | Open/close the quit menu, which pauses the game; Escape first closes diplomacy or the options menu |

A letter matching a visible command button is that button's hotkey first. Escape no
longer cancels an armed command (a right click does, as in the original). Ctrl+B and
Delete (beacons), Ctrl+C (cheer) and Backspace/Enter (chat) do nothing, as in the
original outside network games (`isInMultiplayerGame`). Shift+Ctrl+Alt+T
(TOGGLE_CAMERA_TRACKING_DRAWABLE) makes the camera look at the first selected object
every frame (`GameClient::update`) until nothing is selected; the key only turns it on.

The options menu's Alternate Mouse Setup checkbox (`m_useAlternateMouse`, off by default)
picks the mouse scheme. The default scheme's left click on an object follows
SelectionInfo's `contextCommandForNewSelection`: with your units selected it commands
instead of selecting when the object is an enemy, a friend or civilian with a context
command, your own unit with one (not with Shift), or a garrisonable building for your
infantry. A picked object with nothing specific to do is never a move target
(`evaluateContextCommand`), so it is selected instead. A click a selected Hijacker,
Terrorist or Saboteur could use to hijack, make a car bomb or sabotage
(`ActionManager::canHijackVehicle`, `canConvertObjectToCarBomb`, `canSabotageBuilding`)
sends MSG_ENTER before entering or attacking is considered. The HIJACK_VEHICLE,
CONVERT_TO_CARBOMB and SABOTAGE_BUILDING buttons arm the same test for the next click.
A salvage crate (SELECTABLE but dead, so never selected) is picked while a SALVAGER is
selected; a click on it sends MSG_DO_SALVAGE (`canSelectionSalvage`), which moves as
MSG_DO_MOVETO with the move cursor and the VoiceSalvage response
(`stock_technical_salvages_a_crate`).
An enemy that no selected unit can attack, or a neutral structure, is captured or hacked
when a selected unit could do it now (ready, unshrouded; `canCaptureBuilding`,
`canDisableVehicleViaHacking`, `canStealCashViaHacking`, then
`canDisableBuildingViaHacking`). The click sends that kind's special power from the
first selected unit, so a Black Lotus right-click captures, an upgraded Ranger takes an
oil derrick, and a Hacker disables a building.
An armed command fires on the left
button in both schemes (GUICommandTranslator), and the windows eat the right button except
for the radar.

The quit menu is QuitMenu.wnd, the skirmish `fullQuitMenuLayout`, opening and closing
with its `QuitFull`/`QuitFullBack` transitions (refused while the end-game timer runs);
a replay's is QuitNoSave.wnd (`QuitNoSave`/`QuitNoSaveBack`). Options opens the options
menu, Save/Load the [save menu](#saves) and Return to Game closes the menu; with the
game's input disabled both are disabled. Exit and Restart ask
first in QuitMessageBox.wnd (`GUI:QuitPopupMessage`, `GUI:RestartConfirmation`); Exit
ends the game to the score screen and Restart restarts the match (a replay from its
start). The diplomacy window is Diplomacy.wnd's
in-game page (`PopulateInGameDiplomacyPopup`). It has a row per occupied slot, drawn in
the player's color: the name, the side's DisplayName, the team and the status, green
alive or red defeated. An AI slot is named by its difficulty and has team `Team:AI`.
The human slot shows the lobby's player name (`Player::m_playerDisplayName`), else the
scenario's. Mute buttons stay hidden: the local player and AI players cannot be muted. As
without GameSpy, both page buttons hide. The buddy page is not ported. A campaign
mission or challenge (`RecorderClass::isMultiplayer` false) shows the solo page instead:
ListboxSolo lists the mission briefing history (`UpdateDiplomacyBriefingText`), every
military subtitle and popup message label once in the order the scripts showed them,
word wrapped and colored by `getMessageColor` of the entry's index, scrolled to its end
(AUTOSCROLL) as entries arrive; the wheel, buttons and thumb scroll it back. The history
comes from the script engine's saved UI requests, so a loaded save keeps it.
Source-derived `scene::tests::briefing_history_keeps_each_caption_and_popup_once`.

The quit, diplomacy and options menus draw from their WND data as
`GameWindowManager::drawWindow` does: windows in file order, hidden windows skipping
their children and `SEE_THRU` windows only their own draw. Each window type uses its
default draw. User windows use `W3DGameWinDefaultDraw`: their image, or a one-pixel
border around their fill color. Push buttons use the three-piece
`W3DGadgetPushButtonImageDrawThree` (end caps at their pixel width and a repeated middle)
or the one-image form. Static text uses `W3DGadgetStaticTextDraw` and volume sliders
`W3DGadgetHorizontalSliderImageDraw`. `MOUSETRACK` buttons, check boxes, radio
buttons, combo boxes, sliders, list boxes and entry fields hilite under the cursor (their
inputs set WIN_STATE_HILITED on GWM_MOUSE_ENTERING) and show their pushed images while
the left button is held on them; static text, progress bars and user windows never
hilite. Text colors and drop
borders come from `TEXTCOLOR`. The control bar's money, construction percent, shortcut
counts, promotion captions and build tooltip draw through the same windows; the
tooltip's parent uses `W3DCommandBarHelpPopupDraw` (Helpbox-top and Helpbox-bottom at
their pixel heights, Helpbox-middle repeated and clipped between them). The HUD atlas
repeats each image's edge texels one texel into the packing gap, so scaled, linearly
filtered pieces (the repeated button middles) meet without seams.

Text follows `FontCharsClass` and `Render2DSentenceClass`. A window's font is its
HeaderTemplate's, else its `FONT`, else Language.ini's `DefaultWindowFont`. Mouse
tooltips, construction captions and group numbers use Language.ini's
`TooltipFontName`, `DrawableCaptionFont` and `DrawGroupInfoFont`. Header template,
tooltip and caption sizes grow with the window width (`adjustFontSize`,
`ResolutionFontAdjustment`). Point sizes become pixels at 96 DPI, and characters advance
by whole pixels without kerning. "Generals" is Arial squeezed to an average width of
40% of its height. Glyphs rasterize at the window's pixel size into rows below the HUD
images. The faces load read-only from the system font folders: Arial and Times New
Roman, else Liberation Sans and Serif, else DejaVu. Text does not draw without any of
them. Glyphs are not GDI-hinted, as the original's are.

While Alt is held (waypoint mode), `W3DWaypointBuffer::drawWaypoints` draws each selected
object's goal path still ahead while it follows a path (`friend_getCurrentGoalPathIndex`).
The line starts at the object and passes each waypoint, with an SCMNode at every
waypoint. Without Alt, it draws rally points. Screenshots copy the presented frame,
the way `W3DDisplay::takeScreenShot` reads the front buffer. A surface that cannot be
copied from saves nothing.

While focused, the window confines the visible cursor so holding it against an edge
keeps panning the camera. Alt-Tab releases it; returning to the game client confines it
again. Losing focus also clears held camera keys, drags and modifiers and stops edge
panning. If the desktop cannot confine the cursor, the game client logs the error and
continues. Desktop confinement passed user review (local integration); headless
tests do not exercise the window system.

### Camera controls

Source-derived from `W3DView` and `LookAtTranslator`. The camera keeps a chosen height
above the ground: GameData CameraHeight at the start, ten units lower or higher a wheel
notch or keypad 8/2 frame, within MinCameraHeight and MaxCameraHeight. Each client
frame its zoom eases toward that height above the highest ground around the look-at
point by CameraAdjustSpeed, except while scrolling fast (more than 10 units a frame)
and while scripts move it or the game is paused. Keypad 4/6 turn it by
KeyboardCameraRotateSpeed a frame, a middle drag 0.01 radians a pixel, and a middle
click (under 5 frames, within 5 pixels) or keypad 5 resets angle and zoom. One scroll
runs at a time: arrows, the 3-pixel window edge, or the right button held, whose speed
grows with the cursor's distance from the press (the anchor trailing within half a
screen). Each client frame moves the view Horizontal/VerticalScrollSpeedFactor times
100 times the options' scroll factor screen units (`scrollBy`), within the map's
`calcCameraConstraints` extent. Those units, and the right drag's distance, are square pixels
of the window scaled to the 800x600 canvas's width (`scrollBy`'s integer aspect is 1
there), so each axis scrolls as fast as the original at 800x600 whatever the window's
size or shape. A draw moves it by the fraction of a client frame
since the last one, so a display faster than 30 frames a second scrolls evenly. A
wheel notch stops the scroll. The options' scroll
speed slider (SLIDERDATA 10–145) sets the factor to its position in percent; Defaults
restores KeyboardDefaultScrollSpeedFactor. The scroll cursor turns to the nearest of
its eight directions. The field of view and the edge constraint's exact frustum are
approximations of W3D's. `camera::tests`, `look_at::tests`, `scene::tests`.

## Playing

```bash
cargo run --release -p rgenerals-game -- scenarios/skirmish-play-usa.json
```

You are USA (south) against the stock USA AI on Tournament Desert. The camera starts
as `W3DView::init` sets it from GameData `CameraPitch`, `CameraYaw` and `CameraHeight`:
at angle 0, looking toward +y (north, as on the radar) at your first object, the Command
Center at your start. Game +x stays on the screen's right at that angle (view space is
game x, z, y). The field of view is `W3DView::setWidth`'s 50 degrees horizontally, with the vertical
following the window aspect. The camera follows `W3DView` and `LookAtTranslator`
([Camera controls](#camera-controls)). The command grid
(`ControlBar::getCommandAvailability`, `processCommandUI`) shows the selection's stock
`CommandSet` slots in `ButtonCommand01`-`14` with their `generals.csf` hotkeys
([Stock interface](#stock-interface)). Dozer buttons arm a placement:
a ghost facing the template's `PlacementViewAngle` (`placeBuildAvailable`) follows the cursor in its normal colors when `isLocationLegalToBuild` passes,
and red when placement is illegal. An illegal spot also lays `TBRedBib` faction bibs
(`W3DBibBuffer`: PASS_ALWAYS over the terrain, lit by ambient plus diffuse) under the
ghost (`addFactionBibDrawable`) and under the object in the way (`addFactionBib`): the
footprint grown by `FactoryExtraBibWidth` (plus `SupplyBuildBorder` for a too-near
supply source), its front by `FactoryExitWidth`. Press to anchor,
drag to rotate, release to build, right click to cancel. A refused release shows
`displayCantBuildMessage`'s reason (GUI:CantBuildRestrictedTerrain, NotFlatEnough,
ObjectsInTheWay, TooCloseToSupplies, NoClearPath, Shroud, else CantBuildThere) with the
builder's VoiceNoBuild and NoCanDoSound; an unseen stealthed object in the way fails
as CantBuildThere without a bib (FAIL_STEALTHED_WITHOUT_FEEDBACK). Attack-move, guard and rally
buttons arm the next ground click. An armed guard or targeted special power button
shows its InGameUI radius cursor under the mouse (`setRadiusCursor`): the button's
`RadiusCursorType` names the `*RadiusCursor` `RadiusDecal` (GUARD_AREA for guard
buttons), spanning twice `AIGuardMachine::getStdGuardRange` of the first selected unit
(vision times GuardInnerModifierHuman, with AI mood for AI players) or the power's
`RadiusCursorRadius`, wrapped over the terrain in its `Color` (0 takes the owner's
house color) and throbbing between OpacityMin and OpacityMax every OpacityThrobTime.
While a special power button is armed, the mouse shows the button's `CursorName` over a valid
target and its `InvalidCursorName` elsewhere, or the Target cursor (CROSS) when the button names
none (InGameUI MOUSEMODE_GUI_COMMAND).
An armed FIRE_WEAPON button with a weapon-radius type uses the first selected unit's
weapon in its slot: PrimaryDamageRadius (ATTACK_DAMAGE_AREA), ScatterRadius plus
ScatterTargetScalar (ATTACK_SCATTER_AREA, the Comanche's rocket pods) or
ContinueAttackRange (ATTACK_CONTINUE_AREA, CLEARMINES), without weapon bonuses.
A double-click guard (`triggerDoubleClickAttackMoveGuardHint`) shows the ForceAttackGround
cursor and the GUARD_AREA decal at the clicked point for ten client frames, its opacity a
tenth of the remaining timer. Radar-window positions are not ported. A group shows the commands common per slot (`populateMultiSelect`): InGameUI lists the
most recently selected object first, and that first unsold member gives the portrait and
offers its OK_FOR_MULTI_SELECT buttons. Each later member keeps a slot only if it has the
same button there, and a member without a CommandSet clears every slot. ATTACK_MOVE is the
exception: any member's fills an empty slot, and a member without it keeps it. A slot hides
if any member hides it. It is enabled if any member can use it; otherwise it shows the
last member's state (`updateContextMultiSelect`,
`input::tests::stock_multi_select_keeps_attack_move_from_any_member`).
Hovering a visible object shows its stock mouse-over tooltip; a supply warehouse's adds
its remaining cash. Boundaries: unported commands
stay gray, a rising model stands in
for the construction clip plane inside the stock scaffold, and the fog is multiplied into terrain. Static models follow
[condition models](MODELS.md#condition-models). Fog draws only the local
player's view (`getShroudedStatus`): other players' objects draw and pick while a cell they
touch is clear. Everything outside the partition cells (the map border where nothing
can be built) draws at the shrouded level, fading over the edge cell, as W3DShroud's
one-texel border ring with clamped addressing does; it stays dark with the fog dropped
or no local player, unless DISABLE_BORDER_SHROUD cleared it (`doSetBorderShroud`). Ghost objects (`W3DGhostObject`): an immobile drawn object that fogs keeps
drawing, dimmed and unpickable, as it was when it fogged (position, damage state,
construction height, color and [frozen draw poses](MODELS.md#condition-models)),
and after it is destroyed until its cells clear or shroud; an
enemy structure the player never saw stays hidden in fog, a neutral one shows, a mine never
does. Synthetic evidence: `ghost::tests`.

A move or attack-move order plays GameData `MoveHintName` (SCMoveHint) once at its
destination for 40 frames (`W3DInGameUI::drawMoveHints`; logic ticks stand in for
client frames, and the hint lies flat rather than aligned to the terrain). A selected
producer with a rally point draws `W3DWaypointBuffer`'s rally line from its exit
through the natural rally point, wrapping the footprint's corners when the rally point
lies behind the door, with SCMNode markers at the natural rally point and corners. A
single selected producer also shows `ControlBar::showRallyPoint`'s RallyPointMarker at
the rally point: SCMRally with its SCMRally clip looping (one pose per logic frame),
facing GameData `DownwindAngle` and wearing the local player's house color. The
line is `setDefaultLineStyle`'s SegmentedLineClass: EXLaser.tga tiled once per point
(TILED_TEXTURE_MAP), width 1.5, color (0.25, 0.5, 1.0), additive and drawn over
everything; the segment line's subdivision noise and intersection merging are not
ported.

Units use the scenario templates' W3D models at authoritative positions and full
body orientation, including missile pitch. The current locomotor's appearance also
moves the drawn body once per logic frame (`Drawable::calcPhysicsXform`, `sway`), and
`applyPhysicsXform` raises it by the Z offset and turns it by pitch, roll and yaw,
never while DISABLED_HELD. The locomotor's stiffness, damping, factor and pitch-limit
fields drive a spring/damper in each case:

- HOVER and WINGS (`calcPhysicsXformHoverOrWings`, jets and helicopters): pitch and
  roll from the forward and lateral velocity and acceleration and the climb angle,
  plus the rudder/elevator correction wobble (local integration
  `comanche_body_sways_while_flying`).
- TREADS (`calcPhysicsXformTreads`): the chassis settles to the ground's pitch and roll
  under it and recoils from forward and lateral acceleration within the pitch limits.
  While crushing something (PhysicsBehavior's current overlap, not shrubbery) it
  rises onto it with speed-scaled client-random vibration, infantry and wrecks crushed
  at both ends counting as 0.5 high, then falls back with fake gravity, kicking the pitch
  as it leaves.
- FOUR_WHEELS (`calcPhysicsXformWheels`): the same chassis spring plus a random
  BounceAmount kick above a tenth of top speed; the chassis rises by its tilt against
  the ground, and HasSuspension trucks keep each tire's height offset (clamped at
  MaximumWheelExtension, extended in the air), the smoothed wheel angle and their
  airborne frames for [W3DTruckDraw](MODELS.md#static-dozer).

Source-derived synthetic `sway::tests` cover the springs, crush ride-up and drop,
suspension, steering, airborne extension and bounce; local integration
`humvee_suspension_crusader_chassis_and_state_turret` drives a stock Humvee and
Crusader across Tournament Desert. The xform moves the model only; bone effects keep
the logic transform.

GLA Combat Bikes use the MOTORCYCLE xform. It is the wheel xform for one front and one
rear tire, with these quirks of the original:
- In the air the bike keeps animating and levels toward zero pitch.
- It draws no airborne lift.
- The suspension still runs in the air, overriding the rear wheel's extension.
- The roll clamp can never pass, so a bike never draws a roll.

THRUST locomotors spin by ThrustRoll every frame; only the SCUD Storm's missile sets
it. Pitch and yaw wobble between ThrustMinWobble and ThrustMaxWobble, which no stock
locomotor sets (`sway::tests`).

Further W3DModelDraw modules, the power plants' control rods included, run their
own [condition states](MODELS.md#condition-models). Per-object firing, movement and death
clips follow the [condition state machine](MODELS.md#condition-models); weapon particles are under
[Particles](#particles). The muzzle
mesh appears on shots and health zero tints gray. A drawable disabled by anything but
HELD, SCRIPT_DISABLED or UNMANNED (TINT_STATUS_DISABLED) plays its TintEnvelope to
DARK_GRAY_DISABLED_COLOR over 30 frames and back over 30 once enabled, added to every
light with the selection flash (local integration
`stock_leaflets_attach_and_unpowered_patriot_darkens`; `presentation::tests` cover the
subdual and frenzy tints). Presented templates without a supported
draw module, and loaded templates whose model fails to load, stop preparation with
an error naming the template (and model for load failures). Supply docks and
warehouses draw their W3DSupplyDraw crate pile beside the building, showing
ceil(bones x boxes left / StartingBoxes) of its numbered `SupplyBonePrefix` bones. Map ObjectsList objects with
a model draw too; trees and bushes use W3DTreeDraw ([TERRAIN](TERRAIN.md#trees-and-bushes)).

## Game shell

Without a scenario the game client opens the original shell; with one it starts the game at
once, as `-file` does. Either way a finished or exited game shows the score screen,
then the main menu. The shell runs its windows at 30 frames per second with
WindowTransitions.ini's groups (`GameWindowTransitionsHandler`), over the shell map
(`Shell::showShellMap`). That is GameData `ShellMapName` running as a game behind the
menus, with the map's own sides, teams and scripts, and the camera starting at its
InitialCameraPosition waypoint at the default angle and zoom (`startNewGame`'s
`initHeightForMap` and `setZoomToDefault`: MaxCameraHeight above the ground). It has no HUD, input or cursor of its own, and the
menu windows draw over its frame. Its scripts drive the camera
([SCRIPTS](SCRIPTS.md)). Its sounds, script music, speech and volumes play through
the shell's audio, heard from its camera, so its scripts' music is the menu music.
It starts when a menu other than the score screen or the credits shows
(MainMenuInit). It ends, with its sounds, when a game starts or the credits open. The
score screen, the credits and a shell without a shell map show BlankWindow.wnd
instead. Evidence: local integration
`installed_team_preparation::stock_shell_map_scripts_move_the_camera` and
`stock_shell_map_keeps_the_shell_audio_and_cursors`. Its options, career statistics and last lobby scenario live in `artifacts/`
(`skirmish-options.json`, `skirmish-stats.json`, `skirmish.json`).

- **Movies** (TheVideoPlayer, `BinkVideoPlayer`, Video.ini): a label's Bink file
  comes from Data/English/Movies, else Data/Movies, decoded by `rgenerals_assets::bink`
  (Bink 1 video and DCT audio, ported from FFmpeg's decoder and checked against its
  output: local integration `movies::stock_movies_decode_like_ffmpeg`). Frames show
  on the movie's own clock; its sound plays once at the speech volume
  (`(speech x 0.8 x 100) + 1` percent). Without a scenario the game client first plays
  the intro (`GameClient::update`): EALogoMovie, holding its last frame with
  GUI:EACopyright under it for at least 5 seconds in all and 3 with the copyright
  (`Display::playLogoMovie`), then Sizzle, which Escape skips; then the shell map's
  first load, ShellGameLoadScreen.wnd with TitleScreen and the legal text
  (`GUI:EACopyright`) and no bar, holds three seconds (`firstLoad`) and until the shell
  map has loaded before the menus. The shell map's and games' worlds load on a loader
  thread while the window keeps drawing the title or load screen, so the desktop
  never sees the window hang; meanwhile the loader reports its load steps to the
  bar up to 80 (LOAD_PROGRESS_MAX_ALL_THE_FREAKN_OBJECTS), each at its rough share
  of the load, where the original steps it through its object loop. Models load
  on every core. A map's models share their
  GPU pipelines and textures, so the upload after the load takes about a second. Not
  ported: Bink's alpha plane, RDFT audio and revisions other than `i`. The load
  screens' LoadScreenAmbient loop is silent in Zero Hour (INIZH.big comments out
  its sounds).
- **Main menu** (MainMenu.wnd, `MainMenuInit`/`MainMenuUpdate`): the first run waits
  for a key or a mouse move before fading in; Single Player, Multiplayer and Load/Replay
  slide their sub-menus in and out, Skirmish's hover shows its faction logo, Options
  opens the options menu and Exit asks with QuitMessageBox.wnd. Load and Replay push
  their menus once the drop-down has gone (`MainMenuLoadReplayMenuBackTransition`).
  USA, GLA and China (Campaign.ini's campaigns, `CampaignManager`) show their logos
  on hover and slide in the difficulty menu; Easy, Medium or Hard sets the global
  difficulty and, once the transitions end, starts the campaign's first mission as a
  single player game (the map's own sides, teams and scripts, map.ini over the
  definitions, `artifacts/campaign.json`); Back returns. Network opens the LAN lobby;
  Online draws and slides but is disabled. The factions' Recent Save and Load Game
  buttons stay hidden (ZH only calls `showSelectiveButtons(SHOW_NONE)`).
- **LAN games** (LanLobbyMenu.wnd, LanGameOptionsMenu.wnd, LanMapSelectMenu.wnd over
  `lan::Lan`, [NETWORK](NETWORK.md#lan-lobby)): the lobby lists the players and the
  announced games (the host's name, bracketed and gray once in progress), with chat,
  the player name (Clear restores the default), Host and Join (a game row, or a double
  click). A selected row shows GameInfoWindow.wnd over StaticTextGameInfo: the host,
  the map and each occupied slot in its color with its side icon. Direct Connect opens
  NetworkDirectConnect.wnd (it leaves the lobby): the player name, the local address
  and a typed or listed remote address. Host creates a direct-connect game named
  after the local address; Join asks that address for its game and joins it, putting
  the address first in `remote_ips`. Leaving such a game returns to Direct Connect,
  and Back or Escape to the lobby. The game options and map list are the skirmish lobby's windows over the LAN
  game's slots. Each choice goes to the host; the host's slot boxes kick, open, close
  or set AI slots, human slots may pick Observer, and the accept boxes light per
  player. A client's Start is Accept and is greyed out once pressed; the host's Start
  counts down. The map list's RadioButtonUserMaps lists the user's multiplayer maps
  (UseSystemMapDir in the preferences). A player without a user map is told it will
  transfer, and at the start MapTransferScreen.wnd shows DoAnyMapTransfers: the
  current file, the two-minute timeout and each player's name and progress text
  in its house color, while the host sends the folder's files over the game's own peer into the
  guest's `artifacts/Maps`. The game then keeps that peer; a timeout or a still
  missing map returns to the lobby with GUI:CouldNotTransferMap. Chat lines show `[name] text` in the slot's color and emotes in
  magenta. A started game writes `artifacts/lan.json` and plays through
  `network::Peer` on UDP port 8088, with QuitNoSave.wnd unpaused: Restart reads
  Surrender and surrenders, and Exit self-destructs before leaving. In game, Enter
  opens InGameChat.wnd to everyone (Chat:Observers for an observer) and Backspace to
  allies; Enter sends the line, Escape hides it and keeps the text, Clear empties it.
  A stall past 5 s brings up DisconnectScreen.wnd over the closed chat, quit menu and
  diplomacy: each other player's name, countdown in milliseconds and votes, a vote
  button greyed once pressed, red disconnect chat and departures in the list, and
  Quit Game to leave. A desync draws CRCMismatch.wnd while the game ends. The score
  screen returns to the LAN lobby.
  `artifacts/lan-options.json` holds LANPreferences (name, faction, color, the host's
  map, cash, superweapon limit and the remote addresses) and `ip`, the LAN address (Options.ini's
  IPAddress); empty uses the default route's interface. Evidence: local integration
  `shell::lan::tests::installed_lan_shells_host_join_and_start`,
  `shell::lan::tests::installed_lan_shells_direct_connect`,
  `shell::lan::tests::installed_lan_shells_transfer_a_user_map` and
  `playback::installed_network::two_lan_playbacks_play_in_lockstep_over_udp`.
- **Generals' Challenge** (ChallengeMenu.wnd, ChallengeMenu.cpp, ChallengeMode.ini):
  Challenge slides in the training logo and the difficulty menu (`launchChallengeMenu`);
  a difficulty pushes the challenge menu, which fades in after two frames and plays
  Taunts_GCAnnouncer01 ten frames after its transitions end. Only starting-enabled
  personas show, as their PlayerTemplate's medallion at the image's width (normal,
  hilite, and the select image once picked). Hovering one plays GUILogoMouseOver and
  types its bio (name, rank, branch, strategy) two characters a frame beside its small
  portrait; leaving returns to the picked one's. Picking plays its PreviewSound and
  shows Play, which starts its CHALLENGE_n campaign as a challenge game (see
  [SCRIPTS](SCRIPTS.md)) at the chosen difficulty; Back or Escape fades back to the
  main menu. The score screen shows the mission's `GeneralName` opponent defeated or
  victorious over GeneralsChallengeWinLoss with GUI:ChallengeWinText or
  ChallengeLossText, the persona's remark and WinSound or LossSound, and Continue
  plays the next opponent as the same persona. Picking another general, Play and
  leaving stop the last PreviewSound. ZH's button reveal (`ChallengeButtonsIntro`)
  is commented out, as in the original. Evidence: local integration
  `shell::tests::installed_challenge_picks_a_general_and_plays_the_ladder`.
- **Credits** (CreditsMenu.wnd, `CreditsMenuInit`): pushed once the main drop-down has
  gone. It plays the Credits music over the CreditsScreen image and scrolls
  Credits.ini (`CreditsManager`) up the screen in display pixels: ScrollRate pixels
  every ScrollRateEveryFrames frames, each line entering at the bottom once the last
  has risen its height plus 2 pixels, in its style's Language.ini font (CreditsTitle,
  CreditsMinorTitle, CreditsNormal) and Credits.ini color, faded over the screen's top
  and bottom thirds with a black drop shadow. COLUMN texts pair on the screen's
  thirds; Blank lines are the normal font's height. The list's end or Escape returns
  to the main menu and its shell map. Evidence: source-derived `credits::tests`, local
  integration `credits::tests::stock_credits_ini_parses`.
- **Load** (SaveLoad.wnd, `SaveLoadMenuFullScreenInit`, SLLT_LOAD_ONLY) and **Replay**
  (ReplayMenu.wnd, `ReplayMenuInit`) fade in two frames after entering
  (`SaveLoadMenuFade`, `ReplayMenuFade`) and fade out on Back or Escape. Load loads
  the selected save at once (double click too); [Saves](#saves) has the list. The
  replay list (`PopulateReplayFileListbox`) shows each readable replay's name
  (`GUI:LastReplay` for `00000000`), start time, version and MapCache map name, grey
  when another rgenerals version or content recorded it. Load asks first for such a
  replay (`GUI:OlderReplayVersion`, Ok/Cancel); a double click plays any replay at
  once, as the original's does. Delete and Copy ask (`GUI:AreYouSureDelete`,
  `GUI:AreYouSureCopy`); Copy copies the file to `~/Desktop`. Without a selection they
  answer `GUI:PleaseSelectAFile`.
- **Skirmish lobby** (SkirmishGameOptionsMenu.wnd, `SkirmishGameOptionsMenuInit`):
  the player name, eight slots (Open, Closed, Easy/Medium/Hard AI; `GameSlot::setState`
  resets a slot's choices unless an AI only changes difficulty), each slot's color,
  side (every playable PlayerTemplate, or Random), team and start, which a click on the
  map preview also picks (`handleStartPositionSelection`). Starting cash, the
  superweapon limit and the FPS limit (`reallyDoStart`: past 60 none, at least 15)
  are saved with the slots. Select Map opens SkirmishMapSelectMenu.wnd: MapCache.ini's
  multiplayer maps grouped by player count, the official ones starred, or with
  RadioButtonUserMaps the user's single player then multiplayer maps (the button
  starts on the current map's folder). User maps are each `artifacts/Maps/<name>/`
  folder, served as `user/maps/` from disk; `MapCache::addMap` reads
  their start waypoints, TECH_BUILDING and SUPPLY_SOURCE_ON_PREVIEW objects, extent and
  `mapName` (the game's strings, then the folder's map.str, else the file name),
  read again each time a map list opens or switches (`updateCache`). The preview is
  the map's TGA letterboxed by `findDrawPositions`, with start buttons, tech building
  and supply markers and a skinny border. Start refuses too many players
  (`GUI:TooManyPlayers`) or a missing map (`GUI:CantFindMap`), then writes the lobby
  as a skirmish scenario whose Random choices `lobby::resolve` settles with the seed.
  A scenario the loader cannot prepare (an unported boundary) stays in the lobby with
  `GUI:ErrorStartingGame`.
- **Load screens** (LoadScreen.cpp, `GameLogic::getLoadScreen`): a started game
  first shows its load screen, drawn for a frame before the game loads. A skirmish's
  MultiplayerLoadScreen.wnd has the local general's portrait (the persona's
  BioPortraitLarge, else the side's large logo), `Features` and name, the side's
  `LoadScreenMusic`, a row per occupied slot (name, side and team in the house color;
  no progress bar for AI) and the map preview with each slot's number on its start.
  The image progress bars fill in whole bar pieces (`W3DGadgetProgressBarImageDraw`).
  Random sides, colors and starts outside the local team stay random
  (`getApparent*` with MultiplayerSettings' ShowRandom* on). A campaign mission's
  SinglePlayerLoadScreen.wnd shows the campaign's MissionLoad background and plays the
  mission's IntroMovie over it with its sound (`SinglePlayerLoadScreen::init`), not
  skippable; the percent steps every thirtieth of the movie (`FRAME_FUDGE_ADD`,
  starting at 0 and reaching 23 at the end) and the game starts once the movie's
  last frame shows. A failed start
  returns to the screen it left. A challenge's ChallengeLoadScreen.wnd plays the
  mission's IntroMovie (GeneralsChallengeBackground) with its sound, stepping the bar
  the same way, while `activatePieces` reveals the player's general (the campaign's
  persona) and the mission's opponent by movie frame: titles at 20, the bio texts
  typed a character every other frame from 24, the PortraitMovieLeft/RightName
  movies and the player's NameSound at 35, the reticle at 63 and 74, the versus
  backdrop at 80, VSSmall and Taunts_GCAnnouncer12 at 98 and the opponent's NameSound
  at 140. Window movies (WindowVideoManager, WINDOW_PLAY_MOVIE_SHOW_LAST_FRAME) keep
  their last frame, as does the background, and the opponent's random TauntSound
  plays as the game starts. Without the movie it shows `activatePiecesMinSpec`'s end
  state with the large portraits. A save or replay loaded from the shell draws
  ShellGameLoadScreen.wnd (LoadPageHuge with the bar) first, as does a save loaded
  from the quit menu, which leaves the game for it (`GameLogic::getLoadScreen`);
  a skirmish save (GAME_SKIRMISH) instead shows MultiPlayerLoadScreen over its
  saved lobby. During the load the bar advances by `GameLogic::updateLoadProgress`
  (`LoadScreen::update` redraws mid-load) at the host's load stages: 0 before the
  scenario, 80 once its world exists, 90 after a save's state and 100 before the
  first game frame; SinglePlayerLoadScreen and ChallengeLoadScreen show
  `(progress + 30) / 1.3`, MultiPlayerLoadScreen fills only the local slot's bar.
  Not ported: the finer steps inside the map and object load.
  Evidence: local integration `installed_shell_reaches_a_skirmish_and_scores_it`,
  `installed_campaign_starts_and_continues`,
  `installed_challenge_picks_a_general_and_plays_the_ladder`.
- **Score screen** (ScoreScreen.wnd, skirmish `ScoreScreenInit`): a row per player in
  score order (`std::map` order, with its tie `adder`) with units, buildings and money
  counts, the side's score music, and the career `updateSkirmishBattleHonors`: wins,
  losses and streaks, the apocalypse, battle tank, air wing, blitz and endurance honors,
  shown in the lobby's honor list (`populateSkirmishBattleHonors`). Save Replay is
  enabled after a recorded game, disabled after a loaded save and hidden after a
  replay. It opens PopupReplay.wnd over the disabled score screen: the replay list,
  whose click copies a row's name into the name entry (64 characters, focused, Save
  disabled while empty), Save or Enter copies Last Replay under that name, asking
  `GUI:OverwriteReplay` (Ok/Cancel) over an existing file. Saving Last Replay onto
  itself does nothing. "Replay Saved" then shows for a second and closes the popup. A
  replay or loaded save does not update the honors. After a campaign mission
  (`initSinglePlayer`, `grabSinglePlayerInfo`) it shows the local player, then a
  row per side (USA, China, GLA) totalling the listed players allied with them,
  then per side those that are their enemies (`GUI:USAAllies` ... `GUI:GLAEnemies`,
  in the last such player's color and side icon; PLAYER_EXCLUDE_FROM_SCORE_SCREEN
  leaves a player out), and keeps their skill points
  for the next start; a script VICTORY moves to the next mission (Save & Continue
  starts it, End Campaign after the last hides both buttons), anything else offers
  Retry of the same mission. Save & Continue follows `GameState::missionSave`: a
  mission save of the next mission (`GUI:MissionSave` with the campaign's
  `CampaignNameLabel` and mission number) and StaticTextGameSaveComplete. Winning the
  last mission records SkirmishBattleHonors' campaign completion at the campaign
  difficulty (`USACampaign_%d`, `CHINACampaign_%d`, `GLACampaign_%d`,
  `ChallengeCampaign%d_%d`), which the honor list shows as a bronze, silver or gold
  medal. Zero Hour plays no final victory movie (`ScoreScreen` comments it out and
  ZH's Video.ini drops the campaign victory labels). Evidence: source-derived
  `campaign::tests`, local integration `installed_campaign_starts_and_continues`.
- **Tooltips** (`GameWindowManager::winProcessMouseEvent`, `Mouse::setCursorTooltip`):
  the deepest shown window under the cursor, enabled or not (so the disabled campaign
  buttons have theirs), sets the mouse tooltip, drawn as the in-game one. Its tooltip
  callback gives the text, else its TOOLTIPTEXT. Start buttons say `TOOLTIP:StartPosition`,
  or `TOOLTIP:StartPositionN` with the taking slot's number. The lobby's map preview
  names a tech building or supply dock marker (MapSelectorTooltip). The honors list
  names the hovered honor, or says how to earn one not yet gained (BattleHonorTooltip,
  wrapped half as wide again). The map list names the row's star (mapListTooltipFunc).
  An open side list shows the hovered side's ArmyTooltip at once
  (playerTemplateListBoxTooltip). The options menu's tooltips show in game too. Message
  boxes have none.

Evidence: local integration `shell::tests::installed_shell_tooltips_and_credits` hovers
the stock windows; `shell::tests::installed_shell_reaches_a_skirmish_and_scores_it`
drives the stock shell from the first key to a prepared lobby scenario and a scored
victory; `shell::tests::installed_user_maps_list_and_start` lists copied stock maps as
user maps and starts one; `shell::tests::installed_load_replay_and_save_menus` drives Load, Replay,
Save Replay and the in-game save menu over written files; source-derived
`shell::tests` and `transition::tests` cover the map cache, letterboxing, slot states
and transitions.

List boxes (the save, replay, map and solo lists and the combo boxes' drop-down
lists) scroll as GadgetListBox does: `displayPos` in pixels, the wheel and the 21 by 22
up and down buttons stepping whole rows (`adjustDisplay`), and the slider's fixed
21 by 22 thumb dragged pixel by pixel or paged a fifth of the slider by a track click,
partial rows clipped inside the box. A row click counts from the box's top, not the
text's, as the original does. Source-derived `listbox::tests`.

Not ported: online play and the map transfer bars' house color. Hovering a battle honor list's spacer
row above the streak or wins honor reads its count as honor bits in the original;
rgenerals shows `TOOLTIP:BattleHonors` there.

## Host/core boundary

`rgenerals-scenario` shares mounting, definitions, JSON parsing, initial
world validation and observation between hosts. Playback schedules exact
`World::step` calls; clocks, camera, asset reads and presentation never enter
authoritative state. Stalls slow playback instead of skipping ticks; restart clones
the initial world. Animation advances from observed ticks, independent of redraws.
Map scenarios specify absolute world Z for initial actors. Authors can obtain it
with `rgenerals-cli assets terrain --point X Y`. The game client keeps the authoritative Z instead of silently adjusting a
misplaced actor.

### Saves

`World::save` writes the live world between frames as rgenerals's own JSON (the role
of the original `GameState` snapshot, not its format, D32); the setup catalogs
(templates, retained specs, waypoints and trigger areas, veterancy and AI rules) are
left out, and `World::restore` takes them from a world freshly built from the same
setup, refusing a save from another configuration. A frame's client outputs (effects,
shots, notices) were consumed before the save; the reached boundary notes are
diagnostics and start empty. `skirmish::skirmish_is_deterministic_across_runs_and_saves`
loads a mid-match save into a fresh world and continues to the same checksums and the
same final save; the China against GLA check does the same over 18,000 frames. A replay
is the setup scenario with the world's recorded command list (`World::messages`, where
`queue_message` puts live input). `skirmish::recorded_skirmish_orders_replay_in_a_fresh_world`
queues a human player's orders live into a stock match against the USA AI, writes the
recorded list into the scenario as JSON text, reads it back and runs it in a fresh
world to the same checksum every 500 frames.

The game client keeps saves in `artifacts/Save/` as `findNextSaveFilename` names them (the
lowest free `NNNNNNNN.sav`): three JSON lines, the SaveGameInfo (description, local
date, the map's leaf name; the world dict's `mapName` is not read), the setup scenario
and the world. The quit menu's Save/Load opens PopupSaveLoad.wnd
(`SaveLoadMenuInit`, SLLT_SAVE_AND_LOAD) over the paused game: the list
(`populateSaveGameListbox`) starts with `GUI:NewSaveGame` and holds the saves newest
first, alternately tinted, with their time and date. Load and Delete need a saved game
selected. Save of the new row asks for a description, defaulting to the map's file name
(`setEditDescription`); of a saved row it asks to overwrite it, keeping its description.
Load asks before loading and Delete before deleting; Back or Escape closes the menu. A
save shows `GUI:GameSaveComplete`. A campaign or challenge game's save also keeps
CampaignManager's block (campaign, mission, rank points, difficulty and the challenge
general), so its score screen goes on with the campaign; a mission save
(SAVE_FILE_TYPE_MISSION) holds only that block and its map, and loading it starts the
mission afresh. A load (`doLoadGame`) replaces the game with a
fresh one of the save's setup that restores the world; presentation (particles,
tracks, sway, sounds) starts over from the loaded state, and Restart goes back to the
setup's start. A save that fails to load leaves the main menu with
`GUI:ErrorLoadingGame`.

Every game started from a scenario records Last Replay, `artifacts/Replays/00000000.rep`
(RecorderClass's `startRecording` on MSG_NEW_GAME; a restart records anew and a loaded
save records nothing). It holds two JSON lines: the header (start and last write
times, frames, local start time, rgenerals version and map) and the
session scenario with the recorded messages and the last frame as its tick limit. It
is rewritten with the session (below). A single player or skirmish game also records
its view location once a frame when it changed (LookAtTranslator's
MSG_SET_REPLAY_CAMERA with SaveCameraInReplays; the logic ignores it). A replay plays
that scenario (`playbackFile`): the game client's own commands are dropped
(`cullBadCommands`), the local player is ReplayObserver (startNewGame in GAME_REPLAY:
the map revealed, the radar forced on, the observer bar) with the camera starting at
the recorded player's spot, and the recorded last frame ends the game to the score
screen (`stopPlayback`). With UseCameraInReplays the observer bar's looked-at player's
recorded camera moves the view once no camera movement runs, and its selected group is
the shown selection (GameLogicDispatch); the recorded mouse cursor is not kept. Both
camera options keep their Options.ini defaults (on): their check boxes are hidden.
A replay starts with GUI:FastForwardInstructions; F (TOGGLE_FAST_FORWARD_REPLAY) toggles
`m_TiVOFastMode` with GUI:FF_ON/FF_OFF: no frame limit, and a redraw only every 30th
frame (`W3DDisplay::draw`'s `getFrame() % 30 == 1`).
Local integration: `observer::tests::stock_replay_watches_as_the_replay_observer`. The original flushes every command frame; this file is
at most ten seconds of game time behind until the game ends. Synthetic evidence:
`playback::tests::saves_and_replays_continue_the_same_game`,
`persist::tests::saves_take_the_lowest_free_number_and_list_newest_first`.

## Input path

Each input becomes an original GameMessage queued with `World::queue_message` on the
current frame (D26). Picking follows `W3DView::pickDrawable` and
`RTS3DScene::castRay`: the visible selectable or structure object whose drawn render
objects the camera ray hits first, else the logical terrain. Each render object (the
condition model, its scaffold variant, further W3DModelDraw modules) passes the quick
bounding-sphere test, then `HLodClass::Cast_Ray` tests the top LOD two-sided. A mesh
collides in its current pose unless it is hidden, hidden by its animation or blended
(`Is_Alpha`, as for headlights and muzzle flashes). A skin collides with its
undeformed bone-space vertices at its own transform, so infantry are picked through
their PICKBOX. An oriented box turns with its bone; an aligned one follows the world
axes. Nearer objects, such as a tall building in front, take the click. An object
rgenerals draws without a loaded model keeps a geometry footprint: a box turned by its
angle (else a circle of the major radius), raised to its height, each extent at least
8 units. Not ported: camera-aligned and oriented meshes (ALIGNED, ORIENTED) and the
collision types themselves (the selectable and structure filters stand in for
PICK_TYPE). `stock_picking_hits_drawn_geometry` (local integration) checks a Ranger's
box and a Crusader's hull and barrel. The local player
owns the first non-map object. The game client keeps the session scenario (default
`artifacts/sessions/session.json`, `--export` overrides) as the latest session only:
it rewrites the file at start, every 10 s of game time, after a restart and on exit,
with the messages so far and the tick reached as its tick limit. It drops the
source's review and expectations; replay it with
`target/release/rgenerals-cli sim run artifacts/sessions/session.json`, or through the frame
path with [Frame cost](#frame-cost).

Model animation and condition states: [MODELS](MODELS.md#condition-models).

## Stock interface

The HUD draws only stock windows on the 800x600 creation-resolution canvas
(`CREATIONRESOLUTION`), stretched to the window (1920x1200 at start) as the original
scales layouts to the display; picking shares it.
Rectangles come from the installed `ControlBar.wnd`, `GeneralsExpPoints.wnd`,
`ControlBarPopupDescription.wnd` and each PlayerTemplate's `SpecialPowerShortcutWinName`
(`rgenerals_assets::wnd`); the local side's
`ControlBarScheme` (largest `ScreenCreationRes`) supplies the frame `ImagePart`s by
layer (5-3 behind the windows, 2-0 in front), button images, border and clock colors,
and moves the options, idle worker, beacon, communicator, money, power, general,
minimize and under-attack windows to its corners (`ControlBarScheme::init`). The
minimize button (ButtonLarge, `toggleControlBarStage`) lowers ControlBarParent to 90% of
the screen height with all its windows, scheme images and the radar
(`setLowControlBarConfig`, the up-arrow images) and raises it back. The tactical
view (`W3DView::setHeight`) keeps the display's top `(Int)(height * 0.8)` rows above a
shown default-stage bar and the whole display while the bar is lowered or hidden (and
behind the shell); the horizontal field of view stays 50 degrees, so the vertical one
follows the view's aspect, and picking, projection, `calcCameraConstraints` and
`scrollBy` use the view's height.
Each game starts with `ShowControlBar(FALSE)`: ControlBarParent slides up from a
screen width below rest (ProcessAnimateWindowSlideFromBottom, 40 pixels a client frame,
slowing by 0.67 within 80), and the shortcut bar slides in again. F9
(`ToggleControlBar(TRUE)`) hides or shows it at once, switching to the default stage.
`camera::tests::tactical_view_height_keeps_the_top_rows` checks the view.

| Window | Shows | Source |
|---|---|---|
| LeftHUD | Radar (below), only with a radar or while forced on; a click on the image looks there, and without the radar the window eats it | `W3DLeftHUDDraw`, `LeftHUDInput` |
| CommandWindow | Command buttons: ButtonImage; restricted grayscale, done/in production 0x90 dimmed, recharging in color; type border color; `Cameo_hilited` on hover | `W3DGadgetPushButtonImageDrawOne`, `setCommandBarBorder` |
| UnderConstructionWindow | Cancel button and `CONTROLBAR:UnderConstructionDesc` | `populateUnderConstruction` |
| OCLTimerWindow | A sole finished, unsold OCLUpdate structure (not a garrison without a CommandSet): the sell button (rally point on an AUTO_RALLYPOINT tech building, none on another tech building) and `CONTROLBAR:OCLTimerDesc` minutes and seconds to the next creation over the progress bar, both changed only when the whole seconds do | `evaluateContextUI`, `populateOCLTimer`, `updateContextOCLTimer`, `W3DGadgetProgressBarDraw` |
| RightHUD | Scheme logo without a portrait; one object's `SelectPortrait`, veterancy chevron and `UpgradeCameo` icons (gray until owned) | `setPortraitByObject` |
| ProductionQueueWindow | While producing: queue ButtonImages, the first with the remaining build clock; empty slots the scheme's queue image | `populateBuildQueue`, `drawRemainingRectClock` |
| MoneyDisplay, PowerWindow | `GUI:ControlBarMoneyDisplay`; log-scale power bar and consumption slider, both of the observer bar's looked-at player (nothing while it looks at none) | `InGameUI::update`, `W3DPowerDraw` |
| ObserverPlayerListWindow, ObserverPlayerInfoWindow | The observer bar of an inactive local player (an observer slot, or killed while others play on), whatever the selection, with the Observer scheme, no beacon or idle worker button and ButtonGeneral disabled. The list's ButtonPlayer0..7 show each non-observer `player%d`'s EnabledImage (its name as tooltip) beside `CONTROLBAR:ObsPlayerLabel` in its color; the team comes from the slot of the row's button index, as the original's. A click looks at that player: its name in color, FlagWaterMark, the shown portrait window and its units (SCORE non-structures), buildings (one per SCORE, SCORE_CREATE or SCORE_DESTROY kind of a structure), units killed and lost, refreshed every 15 logic frames; ButtonCancel returns to the list. The RightHUD shows the first selected object's portrait. The looked-at player's money, power and `shouldPlayLocally` sounds stand in for the local player's (the shroud stays the local player's) | `ControlBarObserver.cpp`, `setControlBarSchemeByPlayer`, `ControlBar::update`, `AudioManager::shouldPlayLocally` |
| ButtonIdleWorker | Enabled when a living local dozer is in AI_IDLE without a construction task; selects the next idle worker and centers the camera, cycling from the sole selected worker | `InGameUI` idle worker selection |
| GeneralsExp, ButtonGeneral | Rank progress bar; the general button toggles the promotions window. While purchase points wait unspent since the last rank or point change (and the window has not opened), the button shows its highlight over the second half of each logic second. A change that does not lower the points plays the ControlBarArrow transition: the scheme's GenArrow drops toward the button over 16 frames and fades over 6 | `W3DCommandBarGenExpDraw`, `ControlBar::getStarImage`, `onPlayerSciencePurchasePointsChanged`, `ControlBarArrowTransition` |
| GeneralsExpPoints | PowerPurchaseImage, rank title, points, experience, rank 1/3/8 science buttons, captions. Each button's state follows its first science (a script-disabled science greys it out, a hidden one hides it), and it hides without that science's root prerequisites (`playerHasRootPrereqsForScience`, roots from the sciences parsed before it). A hovered button's tooltip shows the first science it lacks (else its last) by its Science `DisplayName`, `Description` and `TOOLTIP:ScienceCost` | `populatePurchaseScience`, `populateBuildTooltipLayout`, `ScienceStore::getNameAndDescription` |
| GenPowersShortcutBar | While the player owns a ShortcutPower module: `SpecialPowerShortcutCommandSet`'s first `SpecialPowerShortcutButtonCount` buttons whose upgrade, source object and RequiredScience the player has, filling ButtonCommand1 upward on their SATraySmall trays; the most ready source fires it (a disabled one last), recharging ones show the inverse clock and more than one ready source its count; the image and text come from the purchase button of the last owned science in its `Science` list. The bar slides in from a screen width to the right (`animateSpecialPowerShortcut`, ProcessAnimateWindowSlideFromRight: 40 pixels a client frame, slowing by 0.67 within 80 of rest) when it becomes valid or the control bar is shown again, and slides out once no shortcut power is left; `scene::tests::shortcut_bar_slides_in_and_out` checks the steps. The USA set has no SELECT_ALL_UNITS_OF_TYPE button | `populateSpecialPowerShortcut`, `updateSpecialPowerShortcut`, `findMostReadyShortcutSpecialPowerOfType` |
| ControlBarPopupDescription | Hovered button's name, `TOOLTIP:Cost` and DescriptLabel, growing upward to at least 102 pixels. It shows at once: the buttons' TOOLTIPDELAY is at most 100 ms, and `showBuildTooltipLayout`'s slide animation is compiled off (`useAnimation`). It does not show while a military subtitle is up (`disableTooltipsUntil` its lifetime, `ingame::tests::military_subtitle_disables_tooltips_for_its_duration`) or once the game is ending (`isGameEnding`). With a selection and a description, `canMakeUnit` refusals add the TOOLTIP no-money, queue-full, parking-full or maxed line; an upgrade not in production adds queue full or no money. Unit and structure buttons add `CONTROLBAR:Requirements` naming each missing prerequisite (an `Object` OR chain by its last two names, a missing science as the General's Promotion); upgrade buttons show PurchasedLabel or ConflictingLabel instead of their description, without cost | `populateBuildTooltipLayout` |
| Mouse tooltip | Hovered visible object's DisplayName plus `TOOLTIP:SupplyWarehouse`, and a playable owner's name on a second line in a skirmish. It appears after the cursor stands still for TooltipDelayTime (800 ms), wrapped at TooltipWidth (20%) of the display width, on half the owner's house color. Neutrals and enemies see a disguise's name, owner and color, as they see its model and house color. Its text sweeps out over TooltipFillTime (250 ms) under a 15-pixel TooltipHighlightColor band | `InGameUI` mouse-over, `Mouse::createStreamMessages`, `Mouse::drawTooltip` |

`MappedImage` rectangles (`Image::parseImageCoords`; localized sheets precede common art,
DDS replacement precedence per directory; ROTATED_90_CLOCKWISE pages turned upright) are
shelf-packed tallest first into one bounded atlas uploaded once; overflow rejects
explicitly. Selected and moused-over objects draw `Drawable::drawHealthBar`: a 3-pixel
box 10 above the geometry (a mob nexus's 20 higher, over its members' mean position),
twice the summed radii wide (20–150 each, divided by zoom), outlined at half colour,
green to red with the DAMAGED/REALLY_DAMAGED tint, blue to cyan while under
construction or disabled. Every drawn, living object healed in the last three
seconds (`ActiveBody::attemptHealing`'s `m_lastHealingTimestamp`; not in the first three
seconds of play, damaged objects only, never NO_HEAL_ICON or sold ones) draws
`Drawable::drawHealing`: the StructureHeal or VehicleHeal wrench (else DefaultHeal's cross)
`Animation` at its own size, centered at three quarters of the health box and standing
on it, stepping per `AnimationDelay` in its `AnimationMode`; the random start frame is
the object ID. The local player's selected or moused-over units then draw
`Drawable::drawAmmo`: one `SCPAmmoFull`/`SCPAmmoEmpty` pip per clip round of their
first ShowsAmmoPips weapon, left-aligned with the health box and one pixel apart, at
GameData's AmmoPipWorldOffset and AmmoPipScreenOffset; a returning aircraft's pips refill
as JetOrHeliReloadAmmoState reloads. Weapon::getRemainingAmmo reports zero throughout
clip reload, including the Comanche's missile reload; the internal refilled clip
does not appear early. Local integration: `comanche_ammo_pips_follow_the_missile_clip`.
`ui_art::tests` and the `dozer_repair_shows_the_wrench`
and `raptor_sortie` gameplay tests cover them. Selected units in a control group draw its
`Drawable::drawUIText` numeral above the bar's left end (DrawGroupInfo: -20% of the bar
width, -10 pixels, white with a black drop shadow); assigning a group moves members out
of their old one (`processCreateTeamGameMessage`). Models recolor their `HOUSECOLOR`
meshes (`Recolor_Asset`, `Recolor_Vertex_Material`) with each lobby slot's resolved
multiplayer color. A map's players (every campaign and challenge side, and a
skirmish's civilians) take their own color as `Player::initFromDict` sets it: the side's
playerColor, else the PlayerTemplate's PreferredColor (USA blue, China red, GLA green,
civilians white), the neutral player white
(`stock::mission_players_take_their_side_or_template_colors`). On a night map models
wear the night color instead (getNightIndicatorColor): the side's playerNightColor,
else its color, and for a lobby slot its MultiplayerColor's RGBNightColor
(`stock::a_lobby_slot_takes_its_colors_night_color`); tooltips keep the day color.
Synthetic scenarios without map sides use stock `ColorBlue` locally and `ColorRed`
for other players. `ZHCA`/`ZHCD` textures are recolored ([MODELS](MODELS.md)) for
every color this game's players wear, the stock multiplayer colors plus map sides'
own and night colors. A newly selected drawable
flashes once (`Drawable::onSelected`'s flashAsSelected): white saturated by
SelectionFlashSaturationFactor, decaying over four frames
(`presentation::tests::stock_selection_flashes_white_once`). Selecting an Overlord or
Helix also flashes the portable structure it carries
(`clientVisibleContainedFlashAsSelected`,
`presentation::tests::stock_selected_overlord_flashes_its_bunker`); other contains
flash nothing, and the garrison hint flashes nothing because MSG_ENTER's first
argument is the empty team. With GameData's SelectionFlashHouseColor (No in stock
data) the flash takes the owner's house color instead of white.
The end-of-game scripts' windows draw over the game: Victorious.wnd, Defeat.wnd,
LocalDefeat.wnd (the local player lost while others play on) or ObserverQuit.wnd
([SCRIPTS](SCRIPTS.md#victory-conditions)); while one shows, input is off
(`doDisableInput`), and when the end-game timer sends MSG_CLEAR_GAME_DATA the game ends
to the score screen. SPEECH_PLAY dialog events play as the local player's speech.

The radar follows `W3DRadar`. Its 128x128 terrain image is built once per map
(`buildTerrainTexture`). Each texel averages the 3x3 neighbouring samples of the source
tile's one-pixel mip (`TileData::doMip`), darkened toward the map's lowest Z by
`interpolateColorForHeight` (called with the terrain average as hi and the map maximum as
mid). Water texels use `RadarWaterColor` darkened by depth. The image keeps the map aspect
inside LeftHUD's one-pixel frame, with black bars and gray separators
(`findDrawPositions`). Over it draw, in order:

- 2x2 object blips. Only templates whose `RadarPriority` is STRUCTURE, UNIT or
  LOCAL_UNIT_ONLY show; other players' objects draw first, then the local player's, each
  ascending by priority. Fogged objects, other players' LOCAL_UNIT_ONLY objects and
  undetected enemy stealthers are skipped; other stealthers twinkle.
- The shroud overlay: black, alpha 255 shrouded and 127 fogged (`setShroudLevel`).
- `HeroReticle` on the local player's heroes.
- Radar events (`drawSingleGenericEvent`): a triangle in the event's
  `radarColorLookupTable` colors. It shrinks from half the image width to six radar cells
  over 1.5 seconds while turning once, then fades over the last half of its four
  seconds, clipped to the image. Each event plays `RadarEvent` the first time it draws.
- The view box: the screen corners at the terrain average Z, yellow top and darker bottom
  edges, clipped to LeftHUD.

Clicks follow `localPixelToRadar`. Radar boundaries:

- Blips take the owner's house color, or for neutrals and enemies a disguise's player's;
  map players stay gray.
- `Radar::forceOn` shows the radar without a radar building after the local player's
  defeat, for an observer, and after RADAR_FORCE_ENABLE until RADAR_REVERT_TO_NORMAL.
  RADAR_DISABLE hides the radar unless it is forced, and RADAR_ENABLE shows it
  again (`Radar::hide`). REFRESH_RADAR and a border switch rebuild the terrain image
  using the logic's current water. A working bridge (its object not rubble; road
  bridges always) is painted in its Roads.ini RadarColor at the deck's average
  corner height, white for landmark bridges whose object names no Roads.ini bridge
  (`radar::tests::stock_working_bridge_takes_its_radar_color`); a bridge turning to
  or from rubble queues a refresh three seconds later (`queueTerrainRefresh`).
  Beacon pulses draw as `drawSingleBeaconEvent` ([NETWORK](NETWORK.md)). Radar
  events come from the sound triggers' call sites ([Audio](#audio)),
  including StealthDetectorUpdate's STEALTH_DISCOVERED and STEALTH_NEUTRALIZED and
  BattlePlanUpdate's unpacking BATTLE_PLAN event in its player's color and that color
  less three quarters (`createPlayerEvent`). An exhausted Overcharge adds an
  information event for its owner.
- Contained objects never show; every USA container encloses its riders, whose hidden
  drawables also keep them off the original's radar (`isTemporarilyHidden`).
- The terrain image is built once, so later terrain changes do not reach it.

MappedImage names follow `ImageCollection`'s case-insensitive lookup, including the
Chem Suit command and upgrade portrait. The cursor loads `MouseCursor.Texture` from
`data/cursors/*.ani`, as `Win32Mouse::initCursorResources` does. Native cursor frames
retain the stock CUR palette, transparency, hotspot and ANI frame sequence/rates;
client time advances them during pause. Selection, context commands and armed
commands choose a cursor through the same command evaluation used for clicks.
Hovering clear ground shows GenericInvalid instead of Move when no selected unit could
path there. The test is `isQuickPathAvailable`'s `clientSafeQuickDoesPathExistForUI`,
plus a cliff-locomotor unit over a cliff cell. Fogged or shrouded ground always shows
Move (`movement::move_hint_refuses_cliffs_to_ground_units`).
Edge scrolling selects the matching clockwise directional resource. The original
W3D/DX8 cursor modes remain unported.
Local integration decodes the installed cursor bank and Chem Suit image headlessly;
checks cover ANI bounds, transparency, hotspots, timing and cursor context selection.

`InGameUI::message` keeps six lines at MessagePosition in MessageFont, newest on top,
alternating MessageColor1 and MessageColor2. After MessageDelayMS each fades by a
growing step per frame, and a faded line leaves its slot empty until the next message
rotates them. The ported messages are:
- the radar's under-attack lines (harvester, unit, structure, generic) and infiltration;
- upgrade complete, construction complete for your dozers and repair complete for
  any player's dozer (the original quirk);
- rally point set or no path, bookmark set, and a player's defeat (with
  GUIMessageReceived);
- placement refusals for no money (with the InsufficientFunds EVA), a full queue, full
  parking or a maxed unit; these keep the placement armed.

Superweapon timers (`InGameUI::addSuperweapon`) register when a structure with a
PublicTimer power completes, hidden for good if its RequiredScience is missing then.
They list by player index and power at SuperweaponCountdownPosition as the power's
`GUI:` name and `m:ss`, a SharedSyncedTimer power once. A ready timer switches to the
ready font and flashes between the flash color and its player's color every
SuperweaponCountdownFlashDuration; lines past 82% of the view height become "...".
Floating text (`addFloatingText`) rises from Supply Center drop-offs
(`SupplyCenterDockUpdate`), oil derrick deposits and capture bonuses (`AutoDepositUpdate`)
as `GUI:AddCash` in the player color. It shows only on clear cells and not for an
undetected stealthed enemy center, rising and vanishing at the InGameUI FloatingText
rates. World animations (`addWorldAnimation`, a crate's ExecuteAnimation) draw their
Anim2D frame centered on a point rising ZRise a second, scaled by the zoom, only on
clear cells, and fade over the last second before they expire.

The scripts' InGameUI calls ([SCRIPTS](SCRIPTS.md)) are source-derived:
- **Military subtitle** (`militarySubtitle`): the caption's text types out from
  MilitaryCaptionPosition (800x600 pixels) in MilitaryCaptionColor, the first line in
  the title font and the rest in the caption font (Courier New, from Language.ini).
  The first letter of a line waits MilitaryCaptionDelayMS, each next one
  MilitaryCaptionSpeed frames more with MilitarySubtitlesTyping, and at most four
  lines show. A block as tall as its line blinks every ten frames after the last
  letter. Once its duration is over, the caption fades by a tenth of the frames since
  each frame. A new caption replaces the old one.
- **Named timers** (`addNamedTimer`): from frame 1 they stack upward from
  NamedTimerCountdownPosition in counter-name order. They are right-aligned there
  when it is right of the center. A countdown shows its counter's frames as `m:ss`
  after its text label, and a counter shows its value. At 0:00 a countdown takes the
  ready font and flashes between NamedTimerCountdownNormalColor and the flash color
  every NamedTimerCountdownFlashDuration, and it goes back to the normal font after
  0:00. The display switch hides them all.
- **Popup message** (`popupMessage`): InGamePopupMessage.wnd sits at the popup's
  corner in percent of the screen and its width (at least 50 pixels). The message
  wraps at the width less 14 pixels in PopupMessageColor, with Ok at the bottom right
  (`InGamePopupMessageInit`). A pausing popup stops the logic frames at once and is
  modal. Ok, or releasing Enter or Escape, closes it and resumes the game.

Synthetic evidence: `ingame::tests`, `scene::tests::popup_message_lays_out_around_its_text`.

The mouse-over tooltip's color (`InGameUI` MSG_MOUSEOVER_DRAWABLE_HINT) is a disguise's
player color, a garrisonable container's apparent controller's color, else the object's
indicator color: a script's custom color, else its owner's, the night color on a night
map. The observer bar looking at nobody keeps MoneyDisplay's last text.

Boundaries: glyphs are unhinted rather than GDI's hinted ones and there is no window
animation ([Game shell](#game-shell) for the menus, [Detail options](#detail-options)
for the video panel's).
`Drawable::drawIconUI` draws,
in its order, the health bar, the construction percent of every visible site, the
healing icon, the Enthusiastic cross (Subliminal once SUBLIMINAL) of a unit in a
propaganda tower's range below its box (`drawEnthusiastic`: full, three-quarter or half
size for structures and huge vehicles, vehicles and the rest), the Disabled lightning (hacked, paralyzed, EMP, subdued or underpowered),
the local player's ammo and container pips (`getContainerPipsToShow`: green for
infantry, blue for other riders) under the selected or moused-over health bar, and
the veterancy chevron (SCVeter1-3) of every visible ranked object, last. Battle plan
icons are disabled for multiplayer in the original too. `Drawable::drawBombed` draws the
CarBomb clock (half the box wide) on the local player's car bombs, and over
every visible charge with a target (StickyBombUpdate) on the charge's own health box. A
remote charge shows the blinking BombRemote light. A timed one adds the BombTimed clock
over it, starting at the whole seconds left (at most its last frame) and stepping once a
second. Both are 65% of the box wide, sized from the clock's frame, 5 pixels below the
box's middle. Evidence: the `charge` expectation of
`abilities::burton_timed_charge_counts_down_over_its_target` and `ui_art::tests`.
Script emoticons are drawn ([SCRIPTS](SCRIPTS.md)), and so are network-game beacons'
captions ([NETWORK](NETWORK.md)). A container's EXIT_CONTAINER buttons and
the portrait show each rider's rank chevron (`calculateVeterancyOverlayForObject`).

Supply labels read the warehouse's remaining boxes times `ValuePerSupplyBox`; only
visible live warehouses report them, so fogged buildings cannot reveal harvesting.
Source-derived/local integration evidence: `wnd::tests`, `scene::tests`, `radar::tests` and
the installed game client preparation, which checks WND hit regions, the radar image, center
look and stock radar priorities, scheme and portrait art, border types,
descriptions and supply cash, and that HUD preparation leaves the authoritative checksum
unchanged.

### Detail options

Source-derived from `OptionsMenu` and `GameLODManager`. The video panel's
ComboBoxDetail drops High, Medium, Low and Custom; outside a game the level starts at
High (`findStaticLODLevel` on hardware past every benchmark). A preset level applies
GameLOD.ini's StaticGameLOD values (`applyStaticLODLevel`), with no texture reduction
and trees on, as on hardware that passes High. Choosing Custom shows
WinAdvancedDisplayOptions over the menu with GlobalData's current values in its check
boxes, LowResSlider (0-2, two less the reduction) and ParticleCapSlider (100-5000).
ButtonAdvanceAccept hides it, and ButtonAdvanceBack also puts the detail back to the
saved level. The menu's Accept saves Custom's values as its preset
(`refreshCustomStaticLODLevel`, tree sway following the extra animations) along with
BuildingOcclusion. Defaults outside a game picks High and its values and centers gamma.
In a game the detail and resolution combo boxes are disabled. The resolution box
lists the window's size as its only mode, and the anti-aliasing box lists
`GUI:AntiAliasing0`-`2`.

The game client draws by these settings: MaxParticleCount caps new particles, the shadow
volumes, shadow decals (DoShadow trees included), cloud and light map stages and tree
sway turn off with theirs, and BuildingOcclusion turns the behind-building markers
off. A new MaxTankTrackEdges, MaxTankTrackOpaqueEdges or MaxTankTrackFadeDelay clears
the laid tank tracks and sets their length, opaque part and fade
(`TerrainTracksRenderObjClassSystem::setDetail`). With extra animations off
(`m_useDrawModuleLOD`), a building's draw modules whose MinLODRequired is above the
static level (the stock MEDIUM build-up scaffolds and animated parts) are not drawn at
Low; the original decides this when a drawable is made, the game client each frame. Smooth
water edges switch the standing water between the shoreline's soft destination-alpha
blend and the plain alpha blend. Particle systems with a `SMUD` texture (the Microwave Tank's
MicrowaveEmitter and GPSMicrowaveScambler) are the heat effects' screen smudges and
never draw as quads; with heat effects on, each visible particle becomes a
camera-facing square that resamples the scene drawn so far (W3DSmudgeManager::render):
four triangles about its center, clear at the corners and the particle's opacity at
the center, tinted 0xffeedd, the center's sample point jittered each frame by a random
offset (its x part on both axes, as the original does, zeroed per axis when a corner
leaves the view). While smudges show, the scene renders to a texture first
(ScreenDefaultFilter), deciding from the current frame rather than the last
(`particles::tests::volume_particles_draw_six_layers_toward_the_camera`). The next shell map game takes props and the
level's fluff ([OBJECTS](OBJECTS.md)): with props off its trees and shrubs are
skipped, and at High, or at Custom with shadow volumes, its removable fluff is made as
logic objects; a skirmish, being multiplayer, keeps trees and client fluff. Gamma
changes nothing in a window, as in the original (`W3DDisplay::setGamma` returns when
windowed, and the game client always is). Anti-aliasing is only saved, as in the
original (nothing reads `m_antiAliasBoxValue`), and saveOptions never reads the
unlock-FPS box, so accepting keeps the FPS limit. Saved only, with no effect in the
game client: dynamic LOD (the game client always draws at the VERY_HIGH dynamic level that
turning it off forces) and texture reduction (`WW3D::Set_Texture_Reduction`; the
game client loads each texture once and never reloads it). Synthetic
evidence: `scene::tests::video_panel_picks_the_detail_and_advanced_options`,
`display::tests`, `tracks::tests::detail_sets_track_lengths_and_fade` and
`particles::tests::volume_particles_draw_six_layers_toward_the_camera`; local
integration: the stock presets load
(`installed_team_preparation::quit_menu_diplomacy_and_waypoint_paths`) and the power
plant's scaffold needs MEDIUM
(`installed_team_preparation::control_rods_extend_after_the_upgrade`), and the shell
map's props (`installed_team_preparation::shell_map_props_follow_the_detail_level`).

## Audio

The game client plays the stock sounds, speech and music through the default output device
(`rodio`; without a device it prints `audio disabled` and stays silent). Sound is
presentation only: it observes finished logic frames, the script engine's music state and
accepted commands, and never feeds back into the world. `mixer` stands in for the Miles
device (one voice per 2-D sample, 3-D sample or stream, each a queue of clips at a pitch
and a left/right volume); `audio` ports the manager's decisions; `sounds` holds the call
sites.

| Step | Original source | Rust |
|---|---|---|
| Definitions | `INI::parseAudioEventDefinition`, `parseMusicTrackDefinition`, `parseDialogDefinition` over copies of DefaultSoundEffect, DefaultMusicTrack and DefaultDialog; AudioSettings with OptionPreferences' default volumes and Relative2DVolume | `audio::Bank`, `Settings` |
| Copies | `AudioEventRTS::generateFilename` (RANDOM avoids the last pick, otherwise in turn; the pick is kept on the template's event), `generatePlayInfo` (pitch, volume shift, loop count, Attack/Decay), `adjustForLocalization` | `Audio::add` |
| Who hears | `AudioManager::shouldPlayLocally` with player relationships; MinSampleVolume | `Audio::plays_locally` |
| Admission | `SoundManager::canPlayNow`: MaxRange and SHROUDED culls (not GLOBAL or CRITICAL), `violatesVoice`, `doesViolateLimit` with the INTERRUPT kill handle, SampleCount2D/3D, `isPlayingLowerPriority` | `Audio::can_play_now` |
| Playing | `MilesAudioManager::processRequestList` (Delay), `playAudioEvent`, `killLowestPrioritySoundImmediately`, `processPlayingList` (3-D volume, dead owners stop, MinSampleVolume cull), `notifyOfAudioCompletion` (loops, Attack/Sound/Decay, music streams loop), `stopAudioEvent` (a stopped loop finishes its clip and decay), `processFadingList` over TimeToFadeAudio | `Audio::update` |
| 3-D volume | The microphone between the look-at point and the camera (MicrophoneDesiredHeightAboveTerrain, MicrophoneMaxPercentageBetweenGroundAndCamera); the zoom volume (ZoomMin/MaxDistance, ZoomSoundVolumePercentageAmount); MinRange / distance rolloff, silent at MaxRange, GlobalMin/MaxRange for GLOBAL; pan from the listener's facing | `Audio::listen`, `Audio::gains` |
| Muffling | `MilesAudioManager::initFilters3D`: LowPassCutoff on an off-screen 3-D sample at start, retained across its queued clips | `Audio::off_screen`, `Mixer::set_low_pass` |
| Options | `OptionsMenu` SFX, voice, music and scroll speed sliders, the video panel ([Detail options](#detail-options)) and the Alternate Mouse, Retaliation and double-click guard checkboxes (`W3DGadgetCheckBoxImageDraw`); Accept applies Relative2DVolume to SFX and saves local preferences, Back/Escape cancels, Defaults restores AudioSettings and the `setDefaults` checkboxes (off, on, off); Enter accepts | `scene::options`, `App::action`, `Audio::set_preferences` |
| Music | ScriptActions `doMusicTrackChange`: stop the track (fading when asked), stream the new one from MusicFolder | `Audio::music` |
| Triggers | `FiringTracker::shotFired` FireSound with FireSoundLoopTime; `SoundFXNugget` of every played FXList (doFXObj gives the object's player); ProductionUpdate VoiceCreated and the first object's VoiceCreate; `pickAndPlayUnitVoiceResponse`: the selected objects in order, each able to set or raise the response until a definite one. That covers VoiceSelect, VoiceMove (VoiceMoveUpgraded for workers with the Worker Shoes, and quiet for units already moving in waypoint mode), VoiceGuard, VoiceSupply, VoiceUnload, VoiceRepair, VoiceBuildResponse, VoiceCombatDrop and VoiceHackInternet. Enter answers by target: VoiceGetHealed (HEAL_PAD), VoiceGarrison or VoiceEnterHostile (structures), else VoiceEnterHostile or VoiceEnter. Attacks say VoiceAttack (VoiceAttackAir at a flying target). They are raised by the weapon's damage type to VoiceSubdue or VoiceClearBuilding, VoiceDisarm, and (weapon buttons only) VoiceSnipePilot or VoiceMelee. A location weapon button says VoiceFlameLocation, VoicePoisonLocation or VoiceFireRocketPods. A ground force-attack says only VoiceBombard. The mode voices answer SWITCH_WEAPON, and a special power the source module's InitiateSound. A car bomb adds MiscAudio's TerroristInCar voices (`sounds::tests::stock_ranger_voice_responses_follow_the_command`). Not ported: VoiceCrush (no force-move mode) | `sounds::Triggers`, `App::voice` |
| Logic notices | The sim records each frame's `Notice`s at the original call sites (production exits, `attemptDamage`/`onDie`, ActiveBody's damage-state change and fear roll, finished research, `onStructureConstructionComplete` with its dozer, `aboutToDoSpecialPower`, MSG_SET_RALLY_POINT, OpenContain's add and remove); the client decides from its local player | `World::notices`, `Triggers::notice` |
| Unit sounds | ActiveBody SoundOnDamaged/SoundOnReallyDamaged and the 25% VoiceFear roll (from the logic random stream); DozerAIUpdate's VoiceTaskComplete and construction radar event for the local dozer; OpenContain SoundEnter/SoundExit/SoundFalling and the contain module's EnterSound/ExitSound once a frame, silent while a transport creates its payload; AIInternalMoveToState SoundMoveStart, else SoundMoveLoop until onExit (the Damaged variants when worse than DAMAGED; a NoSound start plays no loop); TurretAI's TurretMoveLoop while a turn or pitch step falls short of its goal (FiresWhileTurning keeps it for three frames after a shot); JetTakeoffOrLandingState's AircraftWheelScreech once a landing reaches the ground; W3DTruckDraw's TruckLandingSound and TruckPowerslideSound ([MODELS](MODELS.md#static-dozer)) | `Triggers::notice`, `Triggers::units`, `Triggers::truck`, `World::sounding` |
| Module sounds | `BattlePlanUpdate::setStatus` stops the old plan loop and starts pack/unpack, announces on unpack and idles under Search and Destroy (pack is gated by the unpack field, as in the original); `ParticleUplinkCannonUpdate::setLogicalStatus` power-up/unpack/fire loops and the orbital laser's GroundAnnihilationSoundLoop at the moving beam, stopped on decay/death; `HelicopterSlowDeathBehavior` SoundDeathLoop and `JetSlowDeathBehavior` DeathLoopSound from falling to ground impact; `ParachuteContain` ParachuteOpenSound on the rider when the chute opens | `Notice::Sound`, `Notice::Loop`, `Triggers::notice`, `Owner::Beam` |
| Other logic sounds | SupplyTruck/Chinook/WorkerAIUpdate SuppliesDepletedVoice on the last box unless another warehouse is nearby; JetAIUpdate VoiceLowFuel while circling a dead airfield and Afterburner; EjectPilotDie VoiceEject/SoundEject; DeployStyleAIUpdate Deploy/Undeploy; CrushDie's alarm with its sound percent; FlammableUpdate's BurningSoundName loop | `World::sound`, `World::sound_loop`, `ai::Effects` |
| Ambient | Drawable `startAmbientSound` at creation and on each damage-state change (that ignores the enabled flag, as the original does): the state's SoundAmbient field, else the pristine one for DAMAGED/REALLY_DAMAGED; GLOBAL or CRITICAL sounds always start, others within MaxRange of the microphone. `Drawable::update` restarts a stopped looping-forever sound; JetAIUpdate's engines (`enableAmbientSound`) follow takeoff, landing, height, movement and path waits for jets not produced at a helipad, starting on | `Triggers::start_ambient`, `Triggers::units` |
| EVA | `Eva::update`/`processPlayingMessages` over Eva.ini: checks start from `setShouldPlay` (LowPower from the player's power), the highest priority plays a random sound of the local side when no EVA speech plays, TimeBetweenChecksMS rest, ExpirationTimeMS expiry, nothing before frame 2. Requests: UnitLost/BuildingLost (not self-inflicted), BaseUnderAttack, GeneralLevelUp, UpgradeComplete (without a ResearchSound), InsufficientFunds at placement, superweapon detected, launched and ready (public timers) as own, ally or enemy | `eva::Eva` |
| Radar | `Radar::tryEvent` over the last 64 events, with the original's unparenthesized distance (any recent same-type event counts as close, so one under-attack event per ten seconds); `tryUnderAttackEvent`'s sounds for actual damage from another player to a local object with a visible RadarPriority (units other than harvesters use the structure sound, as the original does); a created event also starts `ControlBar::triggerRadarAttackGlow`: WinUAttack shows the scheme's UAttackButtonHightlited image, flipping with UAttackButtonEnable every 15 client frames for 150 (`sounds::tests::radar_attack_glow_flashes_for_five_seconds`) | `sounds::Radar`, `Triggers::under_attack` |
| Feedback | RallyPointSet/UnableToSetRallyPoint; ResearchSound and the upgrade's UnitSpecificSound; InitiateSound and InitiateAtLocationSound; MiscAudio money deposit/withdraw, UnitPromoted, Building/Vehicle Disabled/Reenabled for power, EMP, subdual and hacking | `Triggers::notice`, `Triggers::observe` |
| Interface | GadgetPushButton GUICommandBarClick for command, queue and promotion buttons, GUIClick for the generals button, GUIClickDisabled for a disabled one; the CommandButton's UnitSpecificSound; a refused placement's VoiceNoBuild and NoCanDoSound, which keeps placement mode and drops the anchor | `App::action`, `App::left_release` |

The Options button opens the audio, scroll speed and video controls from
OptionsMenu.wnd ([Detail options](#detail-options)); its network panel, keyboard
options button and version label are not ported and stay hidden, as the stock layout
hides its language filter, replay camera and anchor check boxes (their preferences
keep the defaults: filter, record and follow the camera, see
[NETWORK](NETWORK.md#frames-and-commands) and [Saves](#saves)). Accepted volumes persist in `artifacts/audio-options.json`,
the checkboxes in `artifacts/mouse-options.json` and the display options in
`artifacts/display-options.json`; the installed game's preferences stay read-only.

Stock Raptor data leaves DeathLoopSound commented out, so it has no extra falling loop.

Approximations: LowPassCutoff uses a software one-pole filter in place of Miles'
occlusion curve; the 3-D provider's rolloff and pan are a stereo model of Miles' 3-D
sample; `processPlayingList` runs once per rendered frame; random choices use a
client-local generator, not the audio random stream; streams ignore PitchShift as Miles
does. Money, rank, veterancy,
disabled state and superweapon timers are read once per rendered frame, so a deposit and
a withdrawal in the same frame sound as their net change; promotions ignore stealth;
a stealthed enemy's first detection gives the detecting local player
`Radar::tryEvent(STEALTH_DISCOVERED)`, then StealthDiscoveredSound,
`MESSAGE:StealthDiscovered` and the unit's EnemyDetectionEvaEvent; the revealed local
player gets a STEALTH_NEUTRALIZED event (tryEvent for mines and traps only),
StealthNeutralizedSound, `MESSAGE:StealthNeutralized` and the OwnDetectionEvaEvent
(`sounds::tests::stealth_detection_and_battle_plans_reach_the_radar`). Move, turret,
ambient and jet engine state is likewise read once per rendered frame (a move that
starts and ends between two frames plays its start but no loop), and a copied event
picks its sound afresh rather than continuing the template's rotation.

The local player's radar edges (`Player::addRadar`, `removeRadar`, `disableRadar`,
`enableRadar`) play RadarNotifyOnlineSound or RadarNotifyOfflineSound after frame 0
until defeat, read once per rendered frame.

Crate pickups play their collide module's MiscAudio event on the picker (CrateMoney,
CrateHeal; [AIRCRAFT](AIRCRAFT.md#supply-drop-zone-and-crates)). A map object's
`objectSoundAmbient*` properties (`updateObjValuesFromMapProperties`) replace its ambient
sound in every state but RUBBLE. An empty name silences it. A named or customized sound
becomes the drawable's own DynamicAudioEventInfo with its loop, loop count, volume,
ranges and priority, under a per-drawable name. Without objectSoundAmbientEnabled,
only a sound that loops forever starts (`sounds::tests::map_objects_customize_their_ambient_sounds`,
local integration `sounds::tests::stock_map_ambient_customization_is_prepared`; client
props such as Manic Aggression's gates are not objects and keep none). ENABLE_OBJECT_SOUND
and DISABLE_OBJECT_SOUND (`doEnableObjectSound`) set the named object's script flag
(`enableAmbientSoundFromScript`): enabling starts its ambient sound, disabling stops it,
and Drawable::update restarts only enabled loops
(`sounds::tests::scripts_toggle_object_ambient_sounds`).

A tunnel network's rider leaves with the unload sounds of the tunnel it exits
(`TunnelContain::onRemoving`, `sounds::tests::stock_tunnel_unload_sounds_at_the_exit_tunnel`).

Map objects' objectSoundAmbientMinVolume is parsed but, like every MinVolume, never
read by the original. Not ported: JetAIUpdate's LockonTickSound (no stock jet sets
Lockon fields); Roads.ini bridge
transition sounds (only immortal road bridges name them); cave unload sounds
(no stock template has a CaveContain). TimeBetweenDrawableSounds is parsed but unused by the original.

Evidence is source-derived at the call sites above, with synthetic `audio::tests`
(limits, priorities, rolloff, loops, volume gains and off-screen filter admission),
`mixer::tests`, `eva::tests` (priority, waiting, expiry, rest, low power),
`sounds::tests::under_attack_sounds_follow_the_radar_events`,
`sounds::tests::ambient_contain_and_damage_sounds`,
`sounds::tests::module_loops_resolve_stop_and_reset`,
`scene::tests::audio_options_hit_controls_and_clamp_dragging` and
`playback::tests::ticks_collect_shot_sounds`; local integration
`sounds::tests::stock_sounds_resolve_and_play`, which resolves the Crusader's voices and
gun, the USA unit and module sound fields, Eva.ini's USA messages, MiscAudio, the Particle
Cannon's timer and the stock options controls, plays a
selection voice for its owner only and streams Game_USA_01 without a device; stock-data gameplay
`skirmish::skirmish_music_scripts_follow_the_usa_playlist` for the scripted playlist and
`combat::crusader_move_and_turret_sounds` for the move and turret sound state.
Stock-data gameplay also checks tick-anchored module sound transitions in
`base::strategy_center_plan`, `aircraft::particle_cannon`,
`aircraft::veteran_comanche_pilot_parachutes_down` and `aircraft::raptor_shot_down`.
Headless evidence does not assess the listening experience.

## Particles

Weapons start the stock client particle systems: a missile trails its
`ProjectileExhaust` (MissileExhaust's contrail streak and lens flare for the Patriot),
and a projectile's `ProjectileDetonationFX` and every shot's `FireFX` (muzzle flashes
and tracers, instant weapons included) play their `ParticleSystem` nuggets. So do the
FX lists of dying objects (SlowDeathBehavior phases, InstantDeathBehavior, FXListDie)
and of objects whose damage state worsens (TransitionDamageFX smoke, fire and
explosions), and each draw module's current condition state keeps its
`ParticleSysBone` systems running (steam vents, sparks, smolder). Particles are
presentation only; they step once per logic frame after
the world and never feed back into it.

| Step | Original source | Rust |
|---|---|---|
| Templates | `ParticleSystemTemplate::m_fieldParseTable` in field order (the emission velocity and volume unions keep the last write); `parseRandomKeyframe`, `parseRGBColorKeyframe`; ColorScale / 255 | `particles::Template` |
| FX lists | `ParticleSystemFXNugget`: Name, Count, Offset, Radius, Height, InitialDelay, RotateX/Y/Z, OrientToObject, AttachToObject, CreateAtGroundHeight, Ricochet and UseCallersRadius; `FXListAtBonePos` fans out over current bones; `FXList::doFXPos` skips cells not clear to the local player | `Particles::fx_context` |
| Systems | `ParticleSystem::update`: initial delay, wind motion, attached-object transform with inter-frame emission adjustment, control particle, bursts, slave particles (`mergeRelatedParticleSystems` with SlavePosOffset), PerParticleAttachedSystem, gravity, system lifetime, destroy-after-particles | `Particles::update_system` |
| Particles | `Particle::update` (drift, damping, wind, up-towards-emitter, size, alpha keys except ADDITIVE, color keys with ColorScale, the green clamp quirk) and `isInvisible`; `computeParticleVelocity`/`Position` including the hollow BOX fall-through into LINE | `Particle::update`, `Emitter::info` |
| Limits | `createParticle` against the High StaticGameLOD MaxParticleCount (3000): past it the oldest lower-priority particles are removed and nothing is created; VeryHigh DynamicGameLOD skips nothing | `Particles::make_room` |
| Hooks | `MissileAIUpdate::doIgnitionState` IgnitionFX and exhaust (per launcher veterancy), `tossExhaust` when the fuel runs out; `NeutronMissileUpdate::doLaunch`'s exhaust from the fired temp weapon as the warhead arms; `fireWeaponTemplate` FireFX for each of the World's per-step `shots` via `handleWeaponFireFX` at the fired barrel's current `WeaponFireFXBone`, sampled with animation, main turret controls and recoil, else `doFXPos` at the target for `isContactWeapon` or at the shooter, and its detonation FX at the projectile; the World's per-step `detonations`; death modules' `doFXObj`/`doFXPos` from the World's per-step `effects` | `Particles::hooks` |
| Damage | `ActiveBody::doDamageFX` selects the current armor set's DamageFX by damage type, attacker veterancy and actual amount, throttled per victim/type; `TransitionDamageFX::onBodyDamageStateChange` for the World's per-step `transitions` (recorded by attemptDamage/attemptHealing with the object's transform, so construction's `internalChangeHealth` plays nothing and an object removed that frame still plays its FX lists): the old state's systems are destroyed; a worse state plays its FXList slots with DamageFXTypes/DamageParticleTypes filtering at `getLocalEffectPos` (current bone, numbered RandomBone up to 32, else Loc) converted to world space, and attaches its PSys slots there, in module and slot order | `particles::hits`, `Particles::damage_transitions` |
| Body | `ActiveBody::updateBodyParticleSystems` on each body damage state or AFLAME change outside construction, on construction completion and when StructureToppleUpdate/StructureCollapseUpdate finish: the old body systems die and GameData's AutoFire/AutoSmoke Small/Medium/Large systems (Max each) attach at random distinct `<Prefix>01..16` bones of the current sampled pose (`createParticleSystems` picking the n-th unused bone); while aflame each grows a size, smoke becomes small fire, counts double and the AutoAflame systems join. The bones are the current animated pose rather than the pristine ones | `Particles::body_particles` |
| Bones | `W3DModelDrawModuleData::parseConditionState` inherits ParticleSysBone; the same primary and auxiliary bindings as visible models select condition/transition states, sample their current animation and main turret/recoil controls, and replace attached systems on state changes; `ParticlesAttachedToAnimatedBones` resamples attachments each logic frame | `particles::models` |
| Aircraft | `HelicopterSlowDeathBehavior::beginSlowDeath` AttachParticle at AttachParticleBone/Loc; `SpectreGunshipUpdate` emits GattlingStrafeFXParticleSystem when advancing its gunner target | `particles::hits`, logic notices |
| Particle Cannon | `ParticleUplinkCannonUpdate` charging/ready/firing/postfire node flares, connector lasers, source/orbital beam growth and decay, launch/ground FX and scorch cadence; `W3DLaserDraw` nested beam widths/colors, texture aspect, tiling and scroll | `particles::special`, published logical cannon state |
| Lasers | `Weapon::createLaser` for every `LaserName` weapon shot (slot weapons, weapons fired by name, PointDefenseLaserUpdate's own weapon): the laser from the shooter's current `LaserBoneName` client bone (its position without one) to the victim's position, raised 10 unless a projectile or airborne target, else the shot's destination; `AssistedTargetingUpdate::makeFeedbackLaser`'s LaserToTarget stream from the helper to where the victim was. `LaserUpdate` keeps the start on its living parent, starts MuzzleParticleSystem and TargetParticleSystem at the ends when the parent is not fogged, and the drawable lives for its LifetimeUpdate or DeletionUpdate lifetime; hidden while the start is fogged. `W3DLaserDraw` Segments of a cosine ArcHeight arc that skims 2 above the ground (local integration `stock_patriot_assistance_draws_the_data_stream`, `stock_laser_crusader_shot_draws_its_beam`). Not ported: the punch-through of a tracked target, unreachable from these callers | `particles::special`, `Shot`/`TempShot` victims, the logic's assist notice |
| Tracers and shake | FXList Tracer probability, weapon-speed fallback, length and decay (`W3DTracerDraw`); ViewShake distance falloff, intensity cap quirk and oscillating decay (`W3DView::shake`) | `particles::traces`, `Camera` |
| Drawing | `W3DParticleSystemManager::doParticles`: PointGroupClass QUADS (full width = size, uint8 angle; flat when IsGroundAligned) and StreakLineClass through the particles (u across the width); additive, alpha, alpha-test and multiplicative sprite shaders, depth tested without writes | `particles::geometry`, `particles::Gpu` |

GarrisonHitKillFX is published by the projectile only when it kills occupants.
The Ranger flashbang's FXListAtBonePos plays FX_FlashBangBuilding at each FIREPOINT;
LightPulse RadiusAsPercentOfObjectSize uses the building's bounding circle.
Enemy undetected stealth suppresses FireFX unless the weapon opts in, the source
is disguised or it is a mine, following `WeaponTemplate::fireWeaponTemplate`.

Approximations: presentation advances at logic-frame boundaries; random choices use
a client-local generator. Tracers and lasers are camera-facing ribbons; streaks
lack the StreakRenderer's intersection merging. Beam heights use the source's
500-unit vertical segments. Missing model bones fall back to the object's origin.
A VOLUME_PARTICLE system (the Microwave Tank's MicrowaveLenzflare) draws
PointGroupClass::RenderVolumeParticle's six unattenuated copies, each a further
first-particle size × 0.1 / 6 toward the camera
(`particles::tests::volume_particles_draw_six_layers_toward_the_camera`).

Not reached: DRAWABLE and SMUDGE Type particles (only CarCrushGlassDebris is DRAWABLE,
and nothing names it; the stock heat haze comes from `SMUD` textures), the FPS-driven DynamicGameLOD below VeryHigh (the game client stays at VeryHigh,
whose MinParticlePriority WEAPON_EXPLOSION skips nothing), script FX (no stock
skirmish script creates any) and crate FX (Crate.ini comments out every ExecuteFX).
`BoneFXUpdate` with `BoneFXDamage` plays, for the current body damage state, its
FXList and PSys slots at pristine bones of that state's condition model. A missing bone
plays at the origin, as `bone:NULL` does. Each slot plays after its random delay, and
again after a new one unless OnlyOnce. FX lists play at the bone's world position.
Particle systems attach to the object, and a damage state change destroys them
(`changeBodyDamageState`), as does the end of a topple or collapse (`stopAllBoneFX`).
DamageFXTypes and DamageParticleTypes filter by the last damage type, an explosion
when there is none. The Dragon Tank's flames and the toxin and cleanup streams draw
their trails this way, and the Mogadishu towers their rubble smoke
(`particles::tests::stock_bone_fx_trails_attach_to_dragon_tank_flames`). No stock
BoneFXUpdate has an OCL slot, so the module runs on client randomness, and the
scenario loader refuses OCL slots. Systems of a hidden drawable are not stopped.
`W3DProjectileStreamDraw` draws each stream as additive SegmentedLineClass ribbons
in its Texture and Width:
- The ribbons pass through the stream's projectiles. A gap or a vanished projectile
  starts a new line, and a one-point run is dropped.
- MaxSegments keeps only the newest points.
- TILED_TEXTURE_MAP lays TileFactor tiles per segment. Each line's V offset
  scrolls at ScrollRate per second from when it was made.
- A line under fog is not drawn but keeps scrolling.

Evidence: `particles::streams::tests` and
`particles::tests::stock_toxin_stream_lines_and_quad_cannon_draw`.

`W3DRopeDraw` draws the Combat Drop's GenericRope drawables:
- Each rope hangs from its RopeStart bone in ceil(length / RopeWobbleLen) segments.
  Each segment has a random wobble axis and sways by sin(phase) × RopeWobbleAmplitude.
- Each segment is an opaque line at half RopeWidth plus a half-opacity line at full
  width, in RopeColor.
- It grows with the drop. When the drop ends, it falls under gravity from a kick of
  30 × gravity, up to RopeDropSpeed, and goes after five seconds.

Evidence: `particles::ropes::tests`. The lines are camera-facing ribbons, not
Line3DClass boxes. W3DTracerDraw is the FXList Tracer above.

`W3DDebrisDraw` draws a debris object's model. A CreateDebris nugget with
AnimationSets gives each piece one random set (riders thrown off bikes and
Technicals, terrorists):
- INITIAL plays once, then FLYING loops.
- After more than three frames, once the piece is not above the terrain, FINAL plays
  once together with FXFinal. A FINAL of `STOP` holds FLYING's clip instead.
- A missing clip keeps the previous one and plays no FX. An empty INITIAL waits for
  the landing.

Each animated model gets one binding with a synthetic state per set and phase
(`draw_state::debris`). Evidence:
`installed_team_preparation::stock_technical_gunner_debris_plays_its_animation_set`.
Weapons fired by name also play their FireFX as PRIMARY, at a fire bone or the firing
object. These are FireWeaponUpdate's poison and radiation fields, death and damage
weapons, and the FireWeapon nugget. Each weapon skips its FireFX until SuspendFXDelay
after the Weapon was made (`m_suspendFXFrame`). A module's own weapon is made with
its object, and other weapons are made as they fire. The nuke's radiation field is
the only stock weapon with SuspendFXDelay, so its cloud appears after ten seconds.
Like every FX, these clouds do not play under the shroud
(`particles::tests::stock_field_weapons_play_fire_fx_after_suspend_delay`).
Textures missing from the install draw nothing. Headless tests do not assess the
rendered appearance.

Evidence is source-derived and local integration. The synthetic tracer test checks
travel, length and additive fading. `stock_patriot_and_crusader_fire_explode_damage_and_kill`
uses live model bindings for sampled muzzle positions and visible barrel recoil,
missile exhaust/detonation, damage smoke and death effects.
`stock_flashbang_effect_reaches_garrison_bones` clears a held bunker and checks its
bone-distributed FX using the last client pose when the garrison clears.
`stock_cannon_charges_connects_fires_and_decays` checks the
full stock charge/fire cycle, sampled attachment locations, beam geometry and
scorching through teardown on Tournament Desert. Existing stock-data gameplay tests
cover the corresponding authoritative cannon, flashbang and aircraft lifecycles.

### W3D emitters

A W3DModelDraw state whose Model file holds a W3D_CHUNK_EMITTER prototype draws WW3D's
own particle emitter instead of a mesh. The stock user is WaterSpray (model EXHydrant),
which OCL_FireHydrantExplode leaves for five seconds where a fire hydrant is crushed.
`ParticleEmitterDefClass::Load_W3D` reads the version-2 header, info, InfoV2 and
property chunks and the rotation, frame and extra-info chunks, including the color-key
fix-up of `Read_Props`. Per (object, draw module):
- `ParticleEmitterClass` starts on the scene's first visibility check
  (`Update_On_Visibilty`). The buffer joins the scene the frame after and then emits each
  frame: a burst of BurstSize every `1000 / EmissionRate` ms of the 33 ms W3D frame
  (`Create_New_Particles`, with its runaway-loop clamp), MaxEmissions counting down
  to completion. Each particle starts in the CreationVolume (solid box, sphere, hollow
  sphere or cylinder) with Velocity, VelRandom, OutwardVel and VelInherit, slerped and
  lerped between the last and current transforms and timestamped by the remainder.
- `ParticleBufferClass` moves them ballistically in milliseconds
  (`Get_New_Particles`, `Kill_Old_Particles`, `Update_Non_New_Particles`) and kills
  them at Lifetime, up to its `BurstSize · EmissionRate · (Lifetime + 1)` slots.
- Color, opacity, size and frame follow `Reset_*`'s keyframes (keys at or past the
  lifetime clipped, the last delta toward the first clipped key) plus per-slot random
  tables of up to 32 entries; rotation integrates its rate keys with RotationRandom and
  OrientationRandom (`Update_Visual_Particle_State`).
- A drawable hidden from the local player (fog, a closed container) stops emitting;
  when the object is gone, the airborne particles finish their flight
  (`Emitter_Is_Dead`).

They draw as `PointGroupClass` camera-facing quads or triangles with the frame-grid
UVs, in the shader the blend functions name (opaque alpha-tested, additive,
multiplicative or alpha). Evidence: source-derived `particles::w3d::tests` and local
integration `particles::w3d::stock::stock_water_spray_emits_while_it_lives` and
`w3d::emitter::tests::stock_hydrant_emitter_decodes` (rgenerals-assets). Not ported:
camera culling stopping an off-screen emitter, the predictive particle LOD, and the
line and line-group render modes and blur times (no stock emitter uses them); the
random tables use the game client's generator. EXDrtExp01 and EXLeafFall load the same way,
but no INI names them.

## Weather

`W3DSnowManager` draws a map's falling snow or rain. Weather.ini's `Weather` block
leaves it off; the map.ini override turns it on for twelve stock maps, including
md_usa03, md_chi05, gc_chinaboss (snow) and Winding River and gc_lasergeneral (rain).
An emitter grid of `1 / SnowBoxDensity` spacing spans a SnowBoxDimensions box around the
camera. Each emitter's flake falls SnowVelocity a second from a ceiling half a box above
the camera, starting from a 64x64 table of random heights. Its height wraps within the
box, and it sways by SnowAmplitude sines of its height. Time advances 33 ms each logic
frame, so the weather holds while the game is paused. The flakes draw after the
particle systems as alpha-blended camera-facing squares in SnowTexture. Point sprites
are SnowPointSize times the view's pixel height over their distance, clamped to
SnowMinPointSize..SnowMaxPointSize pixels; with SnowPointSprites off they are
SnowQuadSize quads swayed in view space. The original culls emitter sub-boxes against
the frustum and the terrain's visible box; the game client culls each flake. Evidence:
source-derived `snow::tests::flakes_fall_from_the_ceiling_and_wrap_in_the_box` and
local integration `snow::tests::stock_map_ini_turns_on_the_weather`.

## Presentation gaps

Milestone 7c's inventory, the local-integration test `inventory::presentation_gaps`,
lists what stock content reaches without a port, most reached first: Draw and
ClientUpdate modules by the object templates using them, FXList nuggets by FX lists,
particle system features by particle systems, top-level W3D chunk kinds by model files
and WND gadget types by layouts. The ported sets are the dispatch code's own names:
`templates::MODEL_DRAWS` and each port's `DRAW`/`UPDATE` constants, the FXList nugget
tokens `particles::Library::load` reads, `particles::Template::unported`,
`w3d::READ_CHUNKS` and `scene::gadget_draw`. W3DDefaultDraw counts as ported: retail
builds draw nothing with it (its model is LOAD_TEST_ASSETS only). Coverage inside a
ported entry (fields, condition states, window names) is not inventoried. Content play
cannot reach is left out: particle systems no definition names (CarCrushGlassDebris,
the one DRAWABLE system) and the WOL online layouts, whose services are deferred
([PLAN](PLAN.md#milestones)); WOLCustomLobby's VERTSLIDER IMAGE gadget is undrawn.
The list is empty.

## Frame cost

Evaluate game client performance headlessly, in the release build the user plays. This stock
AI-versus-AI skirmish runs the live CPU frame path and its GPU write decisions,
printing per-phase milliseconds, write volume and the slowest frame's top phases
every 30 s of game time, and failing when the deterministic write budget is
exceeded:

```bash
cargo test --release --locked -p rgenerals-game --bin rgenerals-game installed_team_preparation::skirmish_frames_stay_within_the_write_budget -- --exact --nocapture
```

For the GPU side, the same skirmish is drawn through `Renderer::draw` into an
offscreen 1920x1200 texture (no window; agents may run it), waiting for the GPU after
every frame. It prints the CPU phases plus encode, upload, submit (which includes
wgpu's `CommandEncoder::finish`) and gpu (the wait):

```bash
cargo test --release --locked -p rgenerals-game --bin rgenerals-game installed_team_preparation::skirmish_frames_render_offscreen -- --exact --nocapture
```

To reproduce a game client session, replay the session the game client keeps (the latest
session, to the tick it reached; [Input path](#input-path)) through the same
frame path and offscreen draw, comparing its phases with that session's `perf.log`:

```bash
cargo test --release --locked -p rgenerals-game --bin rgenerals-game installed_team_preparation::latest_session_frames_render_offscreen -- --exact --nocapture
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
RUSTFLAGS="-C force-frame-pointers=yes" cargo test --profile profiling --locked -p rgenerals-game --bin rgenerals-game --no-run --message-format=json | jq -r 'select(.executable) | .executable'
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
